// Tappa 0 più la passata delle parole mie (SPEC §4.12): apre una cartella di foto, mostra la griglia di miniature
// fatte in Rust e permette di segnare le foto parola per parola; da 3 sì propone le foto simili.
// Uso per le misure: archivista-tappa0 --cartella <dir> --misura  (apre, scorre, stampa i numeri ed esce)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod aggiorna;
mod analisi;
mod cerca;
mod importa;
mod modelli;
use nucleo::db::{chiave, Db};
use nucleo::gusto::{Passata, Registro, Risposta};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{Emitter, Manager};

#[derive(Default)]
struct Stato {
    siglip: Mutex<Option<nucleo::siglip::Siglip>>,
    impronte: Mutex<HashMap<String, Vec<f32>>>,
    db: Mutex<Option<Db>>, // si apre al primo uso
    scrittura: Mutex<()>, // preso mentre si scrivono i sidecar: l'aggiornamento non riavvia a metà
}

#[derive(serde::Serialize)]
struct Foto {
    percorso: String,
    mini: String, // nome in cache, servito dal protocollo mini://
}

#[derive(serde::Serialize)]
struct Esito {
    foto: Vec<Foto>,
    errori: Vec<String>,
    millisecondi: u128,
}

#[derive(serde::Serialize, Clone)]
struct Avvio {
    cartella: Option<String>,
    misura: bool,
}

const DATABASE: &str = "archivista.db";

fn cache(app: &tauri::AppHandle) -> PathBuf {
    app.path().app_cache_dir().unwrap_or_else(|_| std::env::temp_dir()).join("miniature")
}

fn con_db<T>(app: &tauri::AppHandle, f: impl FnOnce(&mut Db) -> Result<T, String>) -> Result<T, String> {
    let stato = app.state::<Stato>();
    let mut db = stato.db.lock().map_err(|e| e.to_string())?;
    if db.is_none() {
        *db = Some(Db::apri(&app.path().app_data_dir().map_err(|e| e.to_string())?.join(DATABASE))?);
    }
    f(db.as_mut().unwrap())
}

#[tauri::command]
async fn apri(app: tauri::AppHandle, cartella: String) -> Result<Esito, String> {
    let c = cache(&app);
    // lavoro pesante fuori dal thread della finestra
    tauri::async_runtime::spawn_blocking(move || {
        let t = std::time::Instant::now();
        // scritta come nel database, così i percorsi delle foto coincidono con quelli dei giudizi
        let cartella = chiave(Path::new(&cartella))?;
        let percorsi = nucleo::foto_in(Path::new(&cartella)).map_err(|e| format!("{cartella}: {e}"))?;
        let (mut foto, mut errori) = (vec![], vec![]);
        for (p, r) in percorsi.iter().zip(nucleo::miniature::tutte(&percorsi, &c)) {
            match r {
                Ok(m) => foto.push(Foto { percorso: p.to_string_lossy().into_owned(), mini: m.file_name().unwrap().to_string_lossy().into_owned() }),
                Err(e) => errori.push(e),
            }
        }
        // ogni foto si registra: così i suoi giudizi si ritrovano anche se è stata spostata
        let registrate: Vec<PathBuf> = foto.iter().map(|f| PathBuf::from(&f.percorso)).collect();
        errori.extend(con_db(&app, |db| Ok(db.registra_tutte(&registrate)))?);
        Ok(Esito { foto, errori, millisecondi: t.elapsed().as_millis() })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Il nome in cache della miniatura di ogni foto; `None` se il file non si apre.
#[tauri::command]
async fn miniature(app: tauri::AppHandle, foto: Vec<PathBuf>) -> Result<Vec<Option<String>>, String> {
    let c = cache(&app);
    tauri::async_runtime::spawn_blocking(move || {
        nucleo::miniature::tutte(&foto, &c).into_iter().map(|m| Some(m.ok()?.file_name()?.to_string_lossy().into_owned())).collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Calcola (o legge dalla cache) le impronte SigLIP delle foto; avvisa la finestra a ogni foto con l'evento «impronte».
#[tauri::command]
async fn impronte(app: tauri::AppHandle, foto: Vec<String>) -> Result<Vec<String>, String> {
    let c = cache(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let stato = app.state::<Stato>();
        let mut s = stato.siglip.lock().map_err(|e| e.to_string())?;
        if s.is_none() {
            let c = modelli::cartella(&app)?;
            if !nucleo::modelli::presente(&nucleo::modelli::VISTA, &c) {
                return Err("modello non presente, si scarica dall'Inizio, in «Modelli di riconoscimento»".into());
            }
            *s = Some(nucleo::siglip::Siglip::solo_vista(&c)?);
        }
        let s = s.as_mut().unwrap();
        let mut errori = vec![];
        for (i, f) in foto.iter().enumerate() {
            if stato.impronte.lock().unwrap().contains_key(f) {
                continue;
            }
            match nucleo::siglip::impronta(s, Path::new(f), &c) {
                Ok(v) => { stato.impronte.lock().unwrap().insert(f.clone(), v); }
                Err(e) => errori.push(e),
            }
            app.emit("impronte", (i + 1, foto.len())).ok();
        }
        Ok(errori)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Le candidate in ordine di somiglianza ai sì e non ai no; vuoto sotto i 3 sì o se mancano impronte dei sì.
#[tauri::command]
fn proposte(stato: tauri::State<Stato>, candidate: Vec<String>, si: Vec<String>, no: Vec<String>) -> Vec<String> {
    let imp = stato.impronte.lock().unwrap();
    fn prendi<'a>(imp: &'a HashMap<String, Vec<f32>>, v: &'a [String]) -> (Vec<&'a String>, Vec<&'a [f32]>) {
        v.iter().filter_map(|f| imp.get(f).map(|x| (f, x.as_slice()))).unzip()
    }
    let (c, cv) = prendi(&imp, &candidate);
    let (_, s) = prendi(&imp, &si);
    let (_, n) = prendi(&imp, &no);
    nucleo::gusto::ordina(&cv, &s, &n).into_iter().map(|(i, _)| c[i].clone()).collect()
}

#[tauri::command]
fn registro(app: tauri::AppHandle) -> Result<Registro, String> {
    con_db(&app, |db| db.gusto())
}

fn parola_valida(p: &str) -> Result<String, String> {
    let p = p.trim();
    if p.is_empty() || p.contains('|') { Err(format!("parola non valida: «{p}»")) } else { Ok(p.to_string()) }
}

/// Un sì, un no, un dubbio o un giudizio tolto (None), salvato subito: chiudere la finestra a metà parola non perde niente.
#[tauri::command]
fn giudica(app: tauri::AppHandle, parola: String, foto: String, valore: Option<Risposta>) -> Result<(), String> {
    let parola = parola_valida(&parola)?;
    con_db(&app, |db| db.giudica(&parola, Path::new(&foto), valore))
}

/// Chiude una parola della passata: aggiunge la sua riga al registro (i giudizi sono già salvati da `giudica`).
#[tauri::command]
fn chiudi_parola(app: tauri::AppHandle, passata: Passata) -> Result<(), String> {
    let parola = parola_valida(&passata.parola)?;
    con_db(&app, |db| db.chiudi_passata(&Passata { parola, ..passata }))
}

#[derive(serde::Serialize, Default)]
struct EsitoScrittura {
    creati: usize,
    aggiornati: usize,
    /// Motivo → foto.
    saltati: std::collections::BTreeMap<&'static str, Vec<String>>,
    errori: Vec<String>,
}

/// Scrive nei sidecar le parole mie col sì di ogni foto (`dc:subject` e `Mie|parola`). Un sidecar di un altro programma non si tocca,
/// e una foto con dati propri dentro si salta (`nucleo::sidecar::scrivi`).
#[tauri::command]
async fn scrivi_sidecar(app: tauri::AppHandle) -> Result<EsitoScrittura, String> {
    // fuori dal thread della finestra: migliaia di file non la bloccano
    tauri::async_runtime::spawn_blocking(move || scrivi_tutti(&app)).await.map_err(|e| e.to_string())?
}

fn scrivi_tutti(app: &tauri::AppHandle) -> Result<EsitoScrittura, String> {
    let stato = app.state::<Stato>();
    let _una = stato.scrittura.lock().map_err(|e| e.to_string())?;
    let da = con_db(app, |db| db.da_scrivere())?;
    let mut esito = EsitoScrittura::default();
    esito.errori = da.errori;
    for (foto, parole) in &da.foto {
        // una foto senza più sì si riscrive solo se il suo sidecar è nostro (lo svuota)
        if parole.is_empty() && !nucleo::sidecar::nostro(&nucleo::sidecar::percorso(foto)) {
            continue;
        }
        let gerarchia: Vec<String> = parole.iter().map(|p| format!("Mie|{p}")).collect();
        let (p1, g1): (Vec<&str>, Vec<&str>) = (parole.iter().map(String::as_str).collect(), gerarchia.iter().map(String::as_str).collect());
        match nucleo::sidecar::scrivi(foto, &p1, &g1) {
            Ok(nucleo::sidecar::Scrittura::Creato) => esito.creati += 1,
            Ok(nucleo::sidecar::Scrittura::Aggiornato | nucleo::sidecar::Scrittura::Invariato) => esito.aggiornati += 1,
            Ok(nucleo::sidecar::Scrittura::Saltato(motivo)) => esito.saltati.entry(motivo).or_default().push(foto.display().to_string()),
            Err(e) => esito.errori.push(format!("{}: {e}", foto.display())),
        }
    }
    Ok(esito)
}

#[tauri::command]
fn avvio(stato: tauri::State<Avvio>) -> Avvio {
    stato.inner().clone()
}

#[tauri::command]
fn registra(app: tauri::AppHandle, testo: String, esci: bool) {
    println!("{testo}");
    use std::io::Write;
    std::io::stdout().flush().ok();
    if esci {
        app.exit(0);
    }
}

fn main() {
    // l'app che fa da aiutante per l'Analisi (D153): niente finestra
    let mut argomenti = std::env::args_os().skip(1);
    if argomenti.next().is_some_and(|a| a == nucleo::aiutante::ARGOMENTO) {
        return nucleo::aiutante::aiutante(argomenti);
    }
    let args: Vec<String> = std::env::args().collect();
    let avvio_args = Avvio {
        cartella: args.iter().position(|a| a == "--cartella").and_then(|i| args.get(i + 1).cloned()),
        misura: args.iter().any(|a| a == "--misura"),
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // dragDropEnabled è spento in tauri.conf.json, se no la Raccolta non riceve il trascinamento. Così però un file lasciato
        // dal Finder sulla finestra prenderebbe il posto dell'app: si rifiuta in ogni schermata
        .plugin(tauri::plugin::Builder::<_, ()>::new("file-lasciati").js_init_script(
            "for (const t of ['dragover', 'drop']) addEventListener(t, (e) => { if (e.dataTransfer?.types.includes('Files')) e.preventDefault(); });").build())
        .manage(avvio_args)
        .manage(Stato::default())
        .manage(importa::StatoImporta::default())
        .manage(modelli::Scaricamento::default())
        .manage(analisi::StatoAnalisi::default())
        .register_uri_scheme_protocol("mini", |ctx, req| {
            // solo i nomi che fa nome_cache (esadecimale + .jpg): niente «..», sottocartelle o altri file
            let nome = req.uri().path().trim_start_matches('/').to_string();
            let ok = nome.strip_suffix(".jpg").is_some_and(|h| !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit()));
            match ok.then(|| std::fs::read(cache(ctx.app_handle()).join(&nome)).ok()).flatten() {
                Some(b) => tauri::http::Response::builder().header("Content-Type", "image/jpeg").body(b).unwrap(),
                None => tauri::http::Response::builder().status(404).body(vec![]).unwrap(),
            }
        })
        .invoke_handler(tauri::generate_handler![apri, miniature, impronte, proposte, registro, giudica, chiudi_parola, scrivi_sidecar, avvio, registra,
            importa::inizio, importa::leggi_impostazioni, importa::scegli_cartella, importa::salva_impostazioni, importa::apri_scheda, importa::prepara, importa::copia,
            importa::chiudi_senza_riprendere, importa::completa, importa::mostra,
            cerca::cerca, cerca::sessioni, cerca::foto_blocco, cerca::raccolte, cerca::aggiungi_a_raccolta, cerca::raccolta,
            cerca::ordina_raccolta, cerca::togli_da_raccolta, cerca::rinomina_raccolta, cerca::elimina_raccolta,
            modelli::stato_modelli, modelli::scarica_modelli,
            analisi::stato_analisi, analisi::resoconto_analisi, analisi::analizza, analisi::ferma_analisi,
            aggiorna::cerca_aggiornamento, aggiorna::installa_aggiornamento])
        .run(tauri::generate_context!())
        .expect("avvio di Tauri");
}
