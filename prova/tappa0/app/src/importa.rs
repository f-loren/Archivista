//! Comandi delle schermate di Importa (SPEC §4.1-4.5): il lavoro lo fa `nucleo::importa`, qui ci sono le impostazioni,
//! la scheda aperta e i passaggi fra la finestra e il nucleo.
use nucleo::importa::{Dettagli, Destinazioni, Registro, Scheda, Scatto, Tipo};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
pub struct StatoImporta {
    scheda: Mutex<Option<Scheda>>,
    pub(crate) registro: Mutex<()>, // una scrittura del registro alla volta
}

#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
pub struct Impostazioni {
    pub archivio: String,
    pub sicurezza: String,
    pub altri: String,
}

pub(crate) fn dati(app: &tauri::AppHandle, nome: &str) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join(nome))
}

pub(crate) fn impostazioni(app: &tauri::AppHandle) -> Result<Impostazioni, String> {
    nucleo::leggi_json(&dati(app, "impostazioni.json")?)
}

/// Una cartella delle impostazioni, solo se c'è davvero (disco collegato).
fn collegata(p: &str) -> Option<PathBuf> {
    Some(PathBuf::from(p)).filter(|p| !p.as_os_str().is_empty() && p.is_dir())
}

#[derive(serde::Serialize)]
pub struct SchedaCollegata {
    percorso: String,
    modello: String,
    foto: usize,
    prima: String,
    ultima: String,
}

#[derive(serde::Serialize)]
pub struct Inizio {
    schede: Vec<SchedaCollegata>,
    da_completare: usize,
    in_corso: usize,
    sicurezza_collegata: bool,
}

/// Le schede di memoria collegate: i volumi con una cartella DCIM.
// shortcut: cerca in /Volumes (Mac) e /media, /run/media (Linux); su Windows le lettere dei dischi arrivano con gli installatori (Aperta 12).
fn schede_collegate() -> Vec<PathBuf> {
    let utente = std::env::var("USER").unwrap_or_default();
    let radici = [PathBuf::from("/Volumes"), Path::new("/media").join(&utente), Path::new("/run/media").join(&utente)];
    let mut v: Vec<PathBuf> = radici
        .iter()
        .filter_map(|r| std::fs::read_dir(r).ok())
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join("DCIM").is_dir())
        .collect();
    v.sort();
    v
}

#[tauri::command]
pub async fn inizio(app: tauri::AppHandle) -> Result<Inizio, String> {
    let imp = impostazioni(&app)?;
    let r = Registro::leggi(&dati(&app, "importa.json")?)?;
    let schede = tauri::async_runtime::spawn_blocking(|| {
        schede_collegate()
            .into_iter()
            .filter_map(|p| {
                let s = nucleo::importa::leggi_scheda(&p).ok()?;
                let d = |x: Option<&Scatto>| x.and_then(|s| s.data.as_deref()).unwrap_or("").to_string();
                let modello = s.scatti.iter().map(|x| x.modello.as_str()).find(|m| !m.is_empty()).unwrap_or("").to_string();
                Some(SchedaCollegata { percorso: p.to_string_lossy().into_owned(), modello, foto: s.scatti.len() + s.senza_data.len(), prima: d(s.scatti.first()), ultima: d(s.scatti.last()) })
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(Inizio { sicurezza_collegata: collegata(&imp.sicurezza).is_some(), schede, da_completare: r.da_completare(), in_corso: r.in_corso.len() })
}

#[tauri::command]
pub fn leggi_impostazioni(app: tauri::AppHandle) -> Result<Impostazioni, String> {
    impostazioni(&app)
}

/// Il pannello del sistema per scegliere una cartella o una scheda (SPEC §4.1); `None` se si annulla.
// async: il pannello aspetta, e sul thread della finestra la fermerebbe
#[tauri::command]
pub async fn scegli_cartella(finestra: tauri::Window, titolo: String) -> Result<Option<String>, String> {
    let scelta = finestra.dialog().file().set_parent(&finestra).set_title(titolo).blocking_pick_folder();
    scelta.map(|p| p.into_path().map(|p| p.to_string_lossy().into_owned()).map_err(|e| e.to_string())).transpose()
}

#[tauri::command]
pub fn salva_impostazioni(app: tauri::AppHandle, impostazioni: Impostazioni) -> Result<(), String> {
    for p in [&impostazioni.archivio, &impostazioni.sicurezza, &impostazioni.altri] {
        if !p.is_empty() && !Path::new(p).is_absolute() {
            return Err(format!("«{p}» non è un percorso completo"));
        }
    }
    nucleo::salva_json(&impostazioni, &dati(&app, "impostazioni.json")?)
}

#[derive(serde::Serialize)]
pub struct Foto {
    nome: String,
    data: String,
    chiave: String,
    mini: Option<String>,
    stato: &'static str, // «nuova», «importata», «esclusa»
}

#[derive(serde::Serialize)]
pub struct SchedaAperta {
    foto: Vec<Foto>,
    senza_data: Vec<String>,
    modello: String,
    tagli_pellicola: Vec<usize>,
    tagli_digitale: Vec<usize>,
}

/// Apre la scheda (o una cartella) in sola lettura, con le miniature e lo stato di ogni scatto nel registro.
#[tauri::command]
pub async fn apri_scheda(app: tauri::AppHandle, percorso: String) -> Result<SchedaAperta, String> {
    let r = Registro::leggi(&dati(&app, "importa.json")?)?;
    let cache = crate::cache(&app);
    let (scheda, aperta) = tauri::async_runtime::spawn_blocking(move || {
        let s = nucleo::importa::leggi_scheda(Path::new(&percorso)).map_err(|e| format!("{percorso}: {e}"))?;
        let percorsi: Vec<PathBuf> = s.scatti.iter().map(|x| x.percorso.clone()).collect();
        let mini = nucleo::miniature::tutte(&percorsi, &cache);
        let foto = s
            .scatti
            .iter()
            .zip(mini)
            .map(|(x, m)| Foto {
                nome: x.nome.clone(),
                data: x.data.clone().unwrap_or_default(),
                chiave: x.chiave(),
                mini: m.ok().map(|m| m.file_name().unwrap().to_string_lossy().into_owned()),
                stato: if r.importati.contains_key(&x.chiave()) { "importata" } else if r.esclusi.contains(&x.chiave()) { "esclusa" } else { "nuova" },
            })
            .collect();
        let aperta = SchedaAperta {
            foto,
            senza_data: s.senza_data.iter().map(|x| x.nome.clone()).collect(),
            modello: s.scatti.iter().map(|x| x.modello.as_str()).find(|m| !m.is_empty()).unwrap_or("").to_string(),
            tagli_pellicola: nucleo::importa::proponi_tagli(&s.scatti, Tipo::Pellicola),
            tagli_digitale: nucleo::importa::proponi_tagli(&s.scatti, Tipo::Digitale),
        };
        Ok::<_, String>((s, aperta))
    })
    .await
    .map_err(|e| e.to_string())??;
    *app.state::<StatoImporta>().scheda.lock().map_err(|e| e.to_string())? = Some(scheda);
    Ok(aperta)
}

#[derive(serde::Serialize)]
pub struct Riepilogo {
    file: usize,
    byte: u64,
    cartelle: Vec<String>,
    sicurezza_collegata: bool,
}

/// Prepara la copia e ne dà il riepilogo (N36). Si ferma se l'archivio non è collegato o se un blocco non va (SPEC §4.5).
// (async): aspetta il registro fuori dal thread della finestra, che serve al riavvio dell'aggiornamento
#[tauri::command(async)]
pub fn prepara(app: tauri::AppHandle, tipo: Tipo, tagli: Vec<usize>, dettagli: Vec<Dettagli>, esclusi: Vec<String>) -> Result<Riepilogo, String> {
    let stato = app.state::<StatoImporta>();
    let scheda = stato.scheda.lock().map_err(|e| e.to_string())?;
    let scheda = scheda.as_ref().ok_or("Nessuna scheda aperta")?;
    let imp = impostazioni(&app)?;
    let archivio = collegata(&imp.archivio).ok_or("L'archivio non è collegato: collegalo o sceglilo all'Inizio")?;
    let (sicurezza, altri) = (collegata(&imp.sicurezza), collegata(&imp.altri));
    let dest = Destinazioni { archivio: &archivio, sicurezza: sicurezza.as_deref(), altri: altri.as_deref() };
    let _uno = stato.registro.lock().map_err(|e| e.to_string())?;
    let f = dati(&app, "importa.json")?;
    let mut r = Registro::leggi(&f)?;
    r.prepara(tipo, &scheda.scatti, &tagli, &dettagli, &esclusi.into_iter().collect::<BTreeSet<_>>(), &dest)?;
    r.salva(&f)?;
    let (file, byte) = r.riepilogo();
    Ok(Riepilogo { file, byte, cartelle: r.in_corso.iter().map(|b| b.cartella.to_string_lossy().into_owned()).collect(), sicurezza_collegata: sicurezza.is_some() })
}

/// Copia (o riprende) l'importazione preparata; avvisa la finestra con l'evento «copia» (fatti, totale).
#[tauri::command]
pub async fn copia(app: tauri::AppHandle) -> Result<nucleo::importa::Esito, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let imp = impostazioni(&app)?;
        let archivio = collegata(&imp.archivio).ok_or("L'archivio non è collegato")?;
        let (sicurezza, altri) = (collegata(&imp.sicurezza), collegata(&imp.altri));
        let dest = Destinazioni { archivio: &archivio, sicurezza: sicurezza.as_deref(), altri: altri.as_deref() };
        let stato = app.state::<StatoImporta>();
        let _uno = stato.registro.lock().map_err(|e| e.to_string())?;
        let f = dati(&app, "importa.json")?;
        let mut r = Registro::leggi(&f)?;
        r.copia(&dest, &f, |n, t| {
            app.emit("copia", (n, t)).ok();
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(async)] // come prepara
pub fn chiudi_senza_riprendere(app: tauri::AppHandle) -> Result<(), String> {
    let stato = app.state::<StatoImporta>();
    let _uno = stato.registro.lock().map_err(|e| e.to_string())?;
    let f = dati(&app, "importa.json")?;
    let mut r = Registro::leggi(&f)?;
    r.chiudi_senza_riprendere();
    r.salva(&f)
}

/// «Completa la copia»: dall'archivio alla copia di sicurezza appena il disco torna.
#[tauri::command]
pub async fn completa(app: tauri::AppHandle) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let imp = impostazioni(&app)?;
        let archivio = collegata(&imp.archivio).ok_or("L'archivio non è collegato")?;
        let sicurezza = collegata(&imp.sicurezza).ok_or("La copia di sicurezza non è collegata")?;
        let stato = app.state::<StatoImporta>();
        let _uno = stato.registro.lock().map_err(|e| e.to_string())?;
        let f = dati(&app, "importa.json")?;
        Registro::leggi(&f)?.completa(&archivio, &sicurezza, &f)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// «Mostra nella cartella»: apre la cartella nel gestore dei file del sistema.
#[tauri::command]
pub fn mostra(percorso: String) -> Result<(), String> {
    if !Path::new(&percorso).is_dir() {
        return Err(format!("{percorso} non c'è"));
    }
    let programma = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
    std::process::Command::new(programma).arg(&percorso).spawn().map(|_| ()).map_err(|e| e.to_string())
}
