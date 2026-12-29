//! Comandi delle parole mie (SPEC §4.12): risposte, proposte, «Forse» e passata. Le foto si nominano per impronta del file,
//! così una risposta data in Cerca e una data nella passata sono la stessa cosa (D166).
use crate::cerca::{con_miniature, Foto};
use crate::{cache, con_db, modelli, Stato};
use nucleo::cerca::Trovata;
use nucleo::gusto::{ordina, ParolaMia, Passata, Risposta, SI_MINIMI};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager};

fn parola_valida(p: &str) -> Result<String, String> {
    let p = p.trim();
    // la virgola separa le parole nel campo di Cerca: una parola che la contiene non si ritroverebbe
    if p.is_empty() || p.contains(['|', ',']) { Err(format!("parola non valida: «{p}»")) } else { Ok(p.to_string()) }
}

async fn a_parte<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    // fuori dal thread della finestra
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

// `async`: fuori dal thread della finestra, che se no si ferma ad aspettare una ricerca lunga sul database
#[tauri::command(async)]
pub fn parole_mie(app: AppHandle) -> Result<Vec<ParolaMia>, String> {
    con_db(&app, |db| db.parole_mie())
}

#[tauri::command(async)]
pub fn passate(app: AppHandle, luogo: String) -> Result<Vec<Passata>, String> {
    con_db(&app, |db| db.passate(&luogo))
}

#[tauri::command(async)]
pub fn risposte(app: AppHandle, parola: String) -> Result<BTreeMap<String, Risposta>, String> {
    con_db(&app, |db| db.risposte_di(&parola))
}

#[tauri::command(async)]
pub fn risposte_foto(app: AppHandle, impronta: String) -> Result<Vec<(String, Risposta)>, String> {
    con_db(&app, |db| db.risposte_della_foto(&impronta))
}

/// Sì, no, dubbio o risposta tolta (`None`) su una o più foto, salvati subito: chiudere la finestra a metà parola non perde niente.
#[tauri::command(async)]
pub fn rispondi(app: AppHandle, parola: String, risposte: Vec<(String, Option<Risposta>)>) -> Result<(), String> {
    let parola = parola_valida(&parola)?;
    con_db(&app, |db| db.rispondi(&parola, &risposte))
}

#[tauri::command(async)]
pub fn assegna_gruppo(app: AppHandle, parola: String, gruppo: String) -> Result<(), String> {
    let parola = parola_valida(&parola)?;
    con_db(&app, |db| db.assegna_gruppo(&parola, &gruppo))
}

/// Chiude una parola della passata: aggiunge la sua riga al registro (le risposte sono già salvate da `rispondi`).
#[tauri::command(async)]
pub fn chiudi_parola(app: AppHandle, passata: Passata) -> Result<(), String> {
    let parola = parola_valida(&passata.parola)?;
    con_db(&app, |db| db.chiudi_passata(&Passata { parola, ..passata }))
}

/// Porta in memoria le impronte SigLIP delle foto. Quelle già in cache si leggono; le altre le fa il modello solo se c'è
/// `avanti`, che riceve (fatte, totale) prima di ognuna e dice se continuare. Restituisce quante foto restano senza.
// shortcut: in memoria circa 3 KB a foto (240 MB a 80.000), e una foto mai analizzata si ricontrolla ogni volta;
// se pesa, metterle nel database accanto all'impronta del file.
fn vettori(app: &AppHandle, foto: &[(String, PathBuf)], avanti: Option<&dyn Fn(usize, usize) -> bool>) -> Result<usize, String> {
    let (c, stato) = (cache(app), app.state::<Stato>());
    let (impronte, percorsi): (Vec<&String>, Vec<PathBuf>) = {
        let gia = stato.impronte.lock().map_err(|e| e.to_string())?;
        foto.iter().filter(|(i, _)| !gia.contains_key(i)).map(|(i, p)| (i, p.clone())).unzip()
    };
    let lette = nucleo::siglip::tutte_dalla_cache(&percorsi, &c);
    let mut da_fare: BTreeMap<&str, Vec<&PathBuf>> = BTreeMap::new(); // una foto può stare in più posti
    {
        let mut pronte = stato.impronte.lock().map_err(|e| e.to_string())?;
        pronte.extend(impronte.iter().zip(lette).filter_map(|(i, v)| Some((i.to_string(), v?))));
        for (i, p) in impronte.iter().zip(&percorsi).filter(|(i, _)| !pronte.contains_key(**i)) {
            da_fare.entry(i).or_default().push(p);
        }
    }
    let Some(avanti) = avanti.filter(|_| !da_fare.is_empty()) else { return Ok(da_fare.len()) };
    let (tot, mut fatte) = (da_fare.len(), 0);
    for (n, (i, dove)) in da_fare.into_iter().enumerate() {
        if !avanti(n, tot) {
            break;
        }
        // il modello si prende una foto alla volta: chi ne chiede poche non aspetta la fine di una passata intera
        let mut s = stato.siglip.lock().map_err(|e| e.to_string())?;
        if s.is_none() {
            let m = modelli::cartella(app)?;
            if !nucleo::modelli::presente(&nucleo::modelli::VISTA, &m) {
                return Err("modello non presente, si scarica dall'Inizio, in «Modelli di riconoscimento»".into());
            }
            *s = Some(nucleo::siglip::Siglip::solo_vista(&m)?);
        }
        if let Some(v) = dove.iter().find_map(|p| nucleo::siglip::impronta(s.as_mut().unwrap(), p, &c).ok()) {
            stato.impronte.lock().map_err(|e| e.to_string())?.insert(i.to_string(), v);
            fatte += 1;
        }
    }
    Ok(tot - fatte)
}

/// Prepara le foto della passata per le proposte; avvisa la finestra con l'evento «impronte». Una richiesta nuova ferma quella di prima.
#[tauri::command]
pub async fn impronte(app: AppHandle, foto: Vec<(String, PathBuf)>) -> Result<usize, String> {
    let giri = |app: &AppHandle| app.state::<Stato>().giro.clone();
    let giro = giri(&app).fetch_add(1, Ordering::SeqCst) + 1;
    a_parte(move || {
        let giri = giri(&app);
        vettori(&app, &foto, Some(&|n, tot| {
            app.emit("impronte", (n, tot)).ok();
            giri.load(Ordering::SeqCst) == giro
        }))
    })
    .await
}

/// Gli esempi di una parola in tutto l'archivio, con le impronte SigLIP pronte. Il dubbio non insegna (D126).
struct Esempi {
    risposte: BTreeMap<String, Risposta>,
    si: Vec<String>,
    no: Vec<String>,
    /// Ogni foto nota, coi suoi percorsi.
    note: Vec<(String, PathBuf)>,
}

fn esempi(app: &AppHandle, parola: &str) -> Result<Esempi, String> {
    let (risposte, note) = con_db(app, |db| Ok((db.risposte_di(parola)?, db.foto_note()?)))?;
    let con = |r: Risposta| risposte.iter().filter(|(_, x)| **x == r).map(|(i, _)| i.clone()).collect::<Vec<_>>();
    let (si, no) = (con(Risposta::Si), con(Risposta::No));
    if si.len() >= SI_MINIMI {
        let servono: HashSet<&String> = si.iter().chain(&no).collect();
        let foto: Vec<(String, PathBuf)> = note.iter().filter(|(i, _)| servono.contains(i)).cloned().collect();
        let esito = vettori(app, &foto, Some(&|_, _| true));
        let stato = app.state::<Stato>();
        let pronti = stato.impronte.lock().map_err(|e| e.to_string())?;
        // senza modello si va avanti con gli esempi già pronti, se bastano
        if si.iter().filter(|i| pronti.contains_key(*i)).count() < SI_MINIMI {
            esito?;
            return Err("le foto col sì non si riescono a leggere".into());
        }
    }
    Ok(Esempi { risposte, si, no, note })
}

/// Le candidate senza risposta, dalla più vicina agli esempi; vuoto sotto i 3 sì.
fn in_ordine(app: &AppHandle, e: &Esempi, candidate: Vec<String>) -> Result<Vec<String>, String> {
    let stato = app.state::<Stato>();
    let imp = stato.impronte.lock().map_err(|e| e.to_string())?;
    let vettori = |v: &[String]| -> Vec<&[f32]> { v.iter().filter_map(|i| imp.get(i)).map(Vec::as_slice).collect() };
    let c: Vec<String> = candidate.into_iter().filter(|i| !e.risposte.contains_key(i) && imp.contains_key(i)).collect();
    Ok(ordina(&vettori(&c), &vettori(&e.si), &vettori(&e.no)).into_iter().map(|(i, _)| c[i].clone()).collect())
}

/// Le proposte della passata: le prime `quante` fra le foto date.
#[tauri::command]
pub async fn proposte(app: AppHandle, parola: String, candidate: Vec<String>, quante: usize) -> Result<Vec<String>, String> {
    a_parte(move || {
        let mut v = in_ordine(&app, &esempi(&app, &parola)?, candidate)?;
        v.truncate(quante);
        Ok(v)
    })
    .await
}

fn trovate<'a>(app: &AppHandle, note: &[(String, PathBuf)], impronte: impl Iterator<Item = &'a String>, quante: usize) -> Vec<Foto> {
    let mut dove: HashMap<&String, Vec<&PathBuf>> = HashMap::new();
    for (i, p) in note {
        dove.entry(i).or_default().push(p);
    }
    // di ogni foto il primo percorso che c'è: archivio o copia di sicurezza (D49)
    let t: Vec<Trovata> = impronte
        .filter_map(|i| Some(Trovata { impronta: i.clone(), percorso: Some(dove.get(i)?.iter().find(|p| p.exists())?.display().to_string()) }))
        .take(quante)
        .collect();
    con_miniature(app, t)
}

/// «Forse»: fra le foto di tutto l'archivio senza risposta, le più vicine agli esempi della parola (D115).
/// `escluse`: quelle già mostrate sopra. Solo quelle già analizzate: calcolare qui l'impronta di tutto l'archivio bloccherebbe la ricerca per ore.
#[tauri::command]
pub async fn forse(app: AppHandle, parola: String, quante: usize, escluse: HashSet<String>) -> Result<Vec<Foto>, String> {
    a_parte(move || {
        let e = esempi(&app, &parola)?;
        if e.si.len() < SI_MINIMI {
            return Ok(vec![]);
        }
        vettori(&app, &e.note, None)?;
        let uniche: HashSet<String> = e.note.iter().map(|(i, _)| i).filter(|i| !escluse.contains(*i)).cloned().collect();
        let v = in_ordine(&app, &e, uniche.into_iter().collect())?;
        Ok(trovate(&app, &e.note, v.iter(), quante))
    })
    .await
}

/// Perché una proposta (D171): i sì della parola a cui questa foto somiglia di più.
#[tauri::command]
pub async fn simili(app: AppHandle, parola: String, impronta: String) -> Result<Vec<Foto>, String> {
    a_parte(move || {
        let e = esempi(&app, &parola)?;
        let vicini = {
            let stato = app.state::<Stato>();
            let imp = stato.impronte.lock().map_err(|e| e.to_string())?;
            let Some(foto) = imp.get(&impronta) else { return Ok(vec![]) };
            let mut v: Vec<(&String, f32)> = e.si.iter().filter(|i| **i != impronta).filter_map(|i| Some((i, nucleo::siglip::coseno(foto, imp.get(i)?)))).collect();
            v.sort_by(|a, b| b.1.total_cmp(&a.1));
            v.into_iter().map(|(i, _)| i).collect::<Vec<_>>()
        };
        Ok(trovate(&app, &e.note, vicini.into_iter(), 3))
    })
    .await
}

/// La foto grande di «Una alla volta»: il suo nome in cache, servito da `mini://`.
#[tauri::command]
pub async fn grande(app: AppHandle, percorso: PathBuf) -> Result<String, String> {
    let c = cache(&app);
    a_parte(move || Ok(nucleo::miniature::grande(&percorso, &c)?.file_name().unwrap().to_string_lossy().into_owned())).await
}
