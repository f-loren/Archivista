//! Schermata «Analisi» (SPEC §4.9): il resoconto prima di partire (D152), poi il lavoro nel processo aiutante (D153).
//! L'analisi continua anche cambiando schermata: qui resta il punto a cui è, e l'esito dell'ultima.
use crate::modelli;
use nucleo::aiutante::{comando, dirigi, BLOCCATA};
use nucleo::analisi::{dizionario, foto_da_analizzare, resoconto, versione, Messaggio, Resoconto, Sidecar, SOGLIA};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// Se tace per tanto su una foto, l'aiutante è bloccato.
const ATTESA: Duration = Duration::from_secs(300);
const ESEMPI: usize = 4;

#[derive(Default)]
pub struct StatoAnalisi {
    /// Preso mentre si analizza: un'analisi alla volta, e l'aggiornamento dell'app aspetta.
    pub in_corso: Mutex<()>,
    ferma: AtomicBool,
    ultima: Mutex<Option<Andamento>>,
    /// Le foto su cui l'aiutante è caduto: la volta dopo vanno in fondo, se no cinque di fila fermerebbero sempre l'analisi lì.
    // shortcut: si ricordano finché l'app è aperta; nel database se capitano davvero.
    bloccate: Mutex<HashSet<String>>,
    /// Il resoconto di una cartella si interrompe quando se ne chiede un altro.
    giro: AtomicUsize,
}

#[derive(serde::Serialize, Clone)]
pub struct Voce {
    foto: String,
    motivo: String,
}

#[derive(serde::Serialize, Clone)]
pub struct Esempio {
    foto: String,
    parole: Vec<String>,
}

#[derive(serde::Serialize, Clone, Default)]
pub struct Andamento {
    cartella: String,
    totale: usize,
    analizzate: usize,
    creati: usize,
    aggiornati: usize,
    /// Accanto a queste non si scrive (D163).
    escluse: Vec<Voce>,
    /// Il sidecar andava scritto ma non è riuscito.
    non_scritte: Vec<Voce>,
    senza_parole: Vec<String>,
    non_lette: Vec<Voce>,
    cartelle_non_lette: Vec<String>,
    esempi: Vec<Esempio>,
    avanzamento: Avanzamento,
    fermata: bool,
    errore: Option<String>,
}

/// La parte che cambia a ogni foto: viaggia con l'evento «analisi».
#[derive(serde::Serialize, Clone, Default)]
pub struct Avanzamento {
    fatte: usize,
    totale: usize,
    creati: usize,
    caricamento: bool,
    /// Secondi che mancano; `None` finché non ci sono abbastanza foto per dirlo.
    mancano: Option<f32>,
}

#[derive(serde::Serialize)]
pub struct Situazione {
    in_corso: bool,
    /// Di quella in corso, o dell'ultima finita da quando l'app è aperta.
    ultima: Option<Andamento>,
}

#[tauri::command]
pub fn stato_analisi(app: AppHandle) -> Result<Situazione, String> {
    let s = app.state::<StatoAnalisi>();
    let in_corso = s.in_corso.try_lock().is_err();
    let ultima = s.ultima.lock().map_err(|e| e.to_string())?.clone();
    Ok(Situazione { in_corso, ultima })
}

/// Quante foto, quante da analizzare e quanti sidecar, senza scrivere niente.
#[tauri::command]
pub async fn resoconto_analisi(app: AppHandle, cartella: String) -> Result<Resoconto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let s = app.state::<StatoAnalisi>();
        let mio = s.giro.fetch_add(1, Ordering::Relaxed) + 1;
        let v = versione(&dizionario()?, SOGLIA);
        // il database si prende a ogni foto, non per tutta la lettura: le altre schermate intanto funzionano
        let gia = |f: &std::path::Path, m: &std::fs::Metadata| crate::con_db(&app, |db| db.gia_analizzata(f, m, &v));
        resoconto(&PathBuf::from(cartella), gia, &|| s.giro.load(Ordering::Relaxed) != mio)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn ferma_analisi(app: AppHandle) {
    app.state::<StatoAnalisi>().ferma.store(true, Ordering::Relaxed);
}

/// Riconosce e scrive (D99). A ogni foto l'evento «analisi»; alla fine, bene o male, «analisi-fine»: l'esito sta in `stato_analisi`.
#[tauri::command]
pub async fn analizza(app: AppHandle, cartella: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let s = app.state::<StatoAnalisi>();
        let una = s.in_corso.try_lock().map_err(|_| "Analisi o aggiornamento già in corso")?;
        s.ferma.store(false, Ordering::Relaxed);
        {
            let mut ultima = s.ultima.lock().map_err(|e| e.to_string())?;
            // se riprende quella interrotta, i file creati si contano in tutto; il resto si riconta, perché ripassa da ogni foto
            let (creati, aggiornati) =
                ultima.take().filter(|a| a.cartella == cartella && (a.fermata || a.errore.is_some())).map_or((0, 0), |a| (a.creati, a.aggiornati));
            *ultima = Some(Andamento { cartella: cartella.clone(), creati, aggiornati, ..Default::default() });
        }
        app.emit("analisi", Avanzamento::default()).ok();
        let r = lavora(&app, &cartella);
        if let Some(a) = s.ultima.lock().map_err(|e| e.to_string())?.as_mut() {
            a.errore = r.err();
            a.fermata = s.ferma.load(Ordering::Relaxed);
        }
        drop(una);
        app.emit("analisi-fine", ()).ok();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn lavora(app: &AppHandle, cartella: &str) -> Result<(), String> {
    let s = app.state::<StatoAnalisi>();
    let modelli = modelli::cartella(app)?;
    if nucleo::modelli::DELL_APP.iter().any(|m| !nucleo::modelli::presente(m, &modelli)) {
        return Err("modelli di riconoscimento mancanti".into());
    }
    let radice = PathBuf::from(cartella);
    if !radice.is_dir() {
        return Err(format!("{cartella}: cartella non raggiungibile"));
    }
    let (mut percorsi, cartelle_non_lette) = foto_da_analizzare(&radice);
    crate::con_db(app, |db| {
        db.noti_prima(&mut percorsi);
        Ok(())
    })?;
    // un percorso non UTF-8 non entra nel database: si dice subito
    let (foto, strane): (Vec<_>, Vec<_>) = percorsi.into_iter().map(|p| p.into_os_string().into_string()).partition(Result::is_ok);
    let mut foto: Vec<String> = foto.into_iter().map(Result::unwrap).collect();
    foto.sort_by_key(|f| s.bloccate.lock().unwrap().contains(f)); // le altre restano nel loro ordine
    let non_lette: Vec<Voce> =
        strane.into_iter().filter_map(Result::err).map(|p| Voce { foto: p.to_string_lossy().into_owned(), motivo: "nome del file non valido".into() }).collect();
    let totale = foto.len() + non_lette.len();
    let mut av = Avanzamento { totale, fatte: non_lette.len(), ..Default::default() };
    con(&s, |a| (a.totale, a.cartelle_non_lette, a.non_lette, a.avanzamento) = (totale, cartelle_non_lette, non_lette, av.clone()));

    let programma = std::env::current_exe().map_err(|e| e.to_string())?;
    let db = app.path().app_data_dir().map_err(|e| e.to_string())?.join(crate::DATABASE);
    let cache = crate::cache(app);
    // la velocità si misura dalla prima foto riconosciuta: quelle già analizzate, che passano per prime, sono molto più veloci
    let mut partenza: Option<(Instant, usize)> = None;
    let mut detto = Instant::now();
    dirigi(|| comando(&programma, &db, &modelli, &cache, &radice), foto, ATTESA, &s.ferma, &mut |m| {
        match &m {
            Messaggio::Caricamento => av.caricamento = true,
            Messaggio::Riconosce => {
                av.caricamento = false;
                partenza.get_or_insert_with(|| (Instant::now(), av.fatte));
            }
            Messaggio::Fatta { .. } | Messaggio::NonLetta { .. } => av.fatte += 1,
            Messaggio::Errore(_) | Messaggio::Fine => {}
        }
        av.mancano = partenza.filter(|(_, da)| av.fatte >= da + 5).map(|(t, da)| t.elapsed().as_secs_f32() / (av.fatte - da) as f32 * (totale - av.fatte) as f32);
        con(&s, |a| {
            match m {
                Messaggio::Fatta { foto, parole, sidecar } => {
                    a.analizzate += 1;
                    match sidecar {
                        Sidecar::Creato => a.creati += 1,
                        Sidecar::Aggiornato => a.aggiornati += 1,
                        Sidecar::Invariato => {}
                        Sidecar::Saltata(motivo) => a.escluse.push(Voce { foto: foto.clone(), motivo }),
                        Sidecar::Errore(motivo) => a.non_scritte.push(Voce { foto: foto.clone(), motivo }),
                    }
                    // esempi sparsi per la cartella, non le prime foto di uno stesso rullino
                    if parole.is_empty() {
                        a.senza_parole.push(foto);
                    } else if a.esempi.len() < ESEMPI && av.fatte * ESEMPI >= a.esempi.len() * totale {
                        a.esempi.push(Esempio { foto, parole });
                    }
                }
                Messaggio::NonLetta { foto, motivo } => {
                    if motivo == BLOCCATA {
                        s.bloccate.lock().unwrap().insert(foto.clone());
                    }
                    a.non_lette.push(Voce { foto, motivo });
                }
                _ => {}
            }
            av.creati = a.creati;
            a.avanzamento = av.clone();
        });
        // le foto già analizzate passano a centinaia al secondo: la finestra ne mostra dieci
        if av.caricamento || detto.elapsed() > Duration::from_millis(100) {
            detto = Instant::now();
            app.emit("analisi", av.clone()).ok();
        }
    })
}

fn con(s: &StatoAnalisi, f: impl FnOnce(&mut Andamento)) {
    if let Some(a) = s.ultima.lock().unwrap().as_mut() {
        f(a);
    }
}
