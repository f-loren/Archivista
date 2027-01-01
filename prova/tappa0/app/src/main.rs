// Tappa 0 più la passata delle parole mie (SPEC §4.12): apre una cartella di foto, mostra la griglia di miniature
// fatte in Rust e permette di segnare le foto parola per parola; da 3 sì propone le foto simili.
// Uso per le misure: archivista-tappa0 --cartella <dir> --misura  (apre, scorre, stampa i numeri ed esce)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod aggiorna;
mod analisi;
mod cerca;
mod gusto;
mod importa;
mod modelli;
use nucleo::cerca::Trovata;
use nucleo::db::{chiave, Db};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use tauri::Manager;

#[derive(Default)]
struct Stato {
    siglip: Mutex<Option<nucleo::siglip::Siglip>>,
    impronte: Mutex<HashMap<String, Vec<f32>>>, // impronta del file → vettore SigLIP
    giro: Arc<AtomicU64>, // l'ultima richiesta di preparare una passata: le altre si fermano
    db: Mutex<Option<Db>>, // si apre al primo uso
    scrittura: Mutex<()>, // preso mentre si scrivono i sidecar: l'aggiornamento non riavvia a metà
}

#[derive(serde::Serialize)]
struct Esito {
    foto: Vec<cerca::Foto>,
    errori: Vec<String>,
    millisecondi: u128,
    /// Miniature fatte al secondo; `None` se erano già tutte pronte.
    al_secondo: Option<f64>,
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
        let pronte = |p: &PathBuf| nucleo::miniature::nome_miniatura(p).is_ok_and(|n| c.join(n).exists());
        let nuove: Vec<PathBuf> = percorsi.iter().filter(|p| !pronte(p)).cloned().collect();
        let prima = std::time::Instant::now();
        let fatte = nucleo::miniature::tutte(&nuove, &c).iter().filter(|m| m.is_ok()).count();
        let al_secondo = (fatte > 0).then(|| fatte as f64 / prima.elapsed().as_secs_f64().max(0.001));
        // ogni foto si registra: così le sue risposte si ritrovano anche se è stata spostata
        let (trovate, mut errori) = con_db(&app, |db| {
            let errori = db.registra_tutte(&percorsi);
            Ok((percorsi.iter().filter_map(|p| Some(Trovata { impronta: db.impronta_di(p).ok()??, percorso: Some(p.display().to_string()) })).collect::<Vec<_>>(), errori))
        })?;
        let mut foto = cerca::con_miniature(&app, trovate);
        errori.extend(foto.extract_if(.., |f| f.mini.is_none()).map(|f| format!("{}: miniatura non riuscita", f.percorso.unwrap_or_default())));
        Ok(Esito { foto, errori, millisecondi: t.elapsed().as_millis(), al_secondo })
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

#[derive(serde::Serialize, Default)]
struct EsitoScrittura {
    creati: usize,
    aggiornati: usize,
    /// Motivo → foto.
    saltati: std::collections::BTreeMap<&'static str, Vec<String>>,
    errori: Vec<String>,
}

/// Scrive nei sidecar le parole mie col sì di ogni foto (`dc:subject` e `Mie|gruppo|parola`). Un sidecar di un altro programma non si tocca,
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
        let gerarchia: Vec<String> = parole.iter().map(|(g, p)| format!("Mie|{g}|{p}")).collect();
        let (p1, g1): (Vec<&str>, Vec<&str>) = (parole.iter().map(|(_, p)| p.as_str()).collect(), gerarchia.iter().map(String::as_str).collect());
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
            // solo i nomi che fa il nucleo (esadecimale + .jpg): niente «..», sottocartelle o altri file
            let nome = req.uri().path().trim_start_matches('/').to_string();
            let ok = nome.strip_suffix(".jpg").is_some_and(|h| !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit()));
            match ok.then(|| std::fs::read(cache(ctx.app_handle()).join(&nome)).ok()).flatten() {
                Some(b) => tauri::http::Response::builder().header("Content-Type", "image/jpeg").body(b).unwrap(),
                None => tauri::http::Response::builder().status(404).body(vec![]).unwrap(),
            }
        })
        .invoke_handler(tauri::generate_handler![apri, miniature, scrivi_sidecar, avvio, registra,
            gusto::parole_mie, gusto::passate, gusto::risposte, gusto::risposte_foto, gusto::rispondi, gusto::assegna_gruppo, gusto::chiudi_parola,
            gusto::impronte, gusto::proposte, gusto::forse, gusto::simili, gusto::grande,
            importa::inizio, importa::leggi_impostazioni, importa::scegli_cartella, importa::salva_impostazioni, importa::apri_scheda, importa::prepara, importa::copia,
            importa::chiudi_senza_riprendere, importa::completa, importa::mostra,
            cerca::cerca, cerca::albero, cerca::sessioni, cerca::foto_blocco, cerca::raccolte, cerca::aggiungi_a_raccolta, cerca::raccolta,
            cerca::ordina_raccolta, cerca::togli_da_raccolta, cerca::rinomina_raccolta, cerca::elimina_raccolta,
            modelli::stato_modelli, modelli::scarica_modelli,
            analisi::stato_analisi, analisi::resoconto_analisi, analisi::analizza, analisi::ferma_analisi,
            aggiorna::cerca_aggiornamento, aggiorna::installa_aggiornamento])
        .run(tauri::generate_context!())
        .expect("avvio di Tauri");
}
