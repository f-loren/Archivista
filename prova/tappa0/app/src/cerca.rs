//! Comandi di Cerca, Risultati e Raccolta (SPEC §4.6-4.8): il lavoro lo fanno `nucleo::cerca` e il dizionario,
//! qui ci sono le miniature, i gruppi per blocco e i passaggi fra la finestra e il nucleo.
use nucleo::cerca::{blocco_di, foto_del_blocco, Raccolta, Trovata};
use nucleo::dizionario::Dizionario;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tauri::{Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

fn dizionario() -> Result<&'static Dizionario, String> {
    static D: OnceLock<Result<Dizionario, String>> = OnceLock::new();
    D.get_or_init(|| Dizionario::leggi(include_str!("../../../../Risorse/dizionario.json"))).as_ref().map_err(|e| e.clone())
}

#[derive(serde::Serialize)]
pub struct Foto {
    impronta: String,
    percorso: Option<String>,
    /// `None`: il file non si raggiunge (disco staccato) o non si apre; la finestra mostra il riquadro vuoto.
    mini: Option<String>,
}

#[derive(serde::Serialize)]
pub struct Gruppo {
    cartella: String,
    nome: String,
    foto: Vec<Foto>,
}

#[derive(serde::Serialize)]
pub struct Risultati {
    gruppi: Vec<Gruppo>,
    totale: usize,
    /// Parole fuori dal dizionario: si cercano solo fra le parole già scritte (le didascalie e SigLIP non ci sono ancora).
    libere: Vec<String>,
}

fn con_miniature(app: &tauri::AppHandle, t: Vec<Trovata>) -> Vec<Foto> {
    let c = crate::cache(app);
    let percorsi: Vec<PathBuf> = t.iter().map(|f| f.percorso.as_deref().map(PathBuf::from).unwrap_or_default()).collect();
    let mini = nucleo::miniature::tutte(&percorsi, &c);
    t.into_iter()
        .zip(mini)
        .map(|(f, m)| Foto {
            mini: f.percorso.as_ref().and(m.ok()).map(|m| m.file_name().unwrap().to_string_lossy().into_owned()),
            impronta: f.impronta,
            percorso: f.percorso,
        })
        .collect()
}

fn nome_cartella(c: &Path) -> String {
    c.file_name().map_or_else(|| c.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// Per tema: le foto con tutte le parole, raggruppate per blocco nell'ordine dei percorsi.
#[tauri::command]
pub async fn cerca(app: tauri::AppHandle, testo: String) -> Result<Risultati, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let d = dizionario()?;
        let r = d.cerca(&testo);
        let trovate = crate::con_db(&app, |db| db.cerca(d, &r))?;
        let totale = trovate.len();
        // un gruppo per blocco, anche se le sue foto non sono una dopo l'altra (una sottocartella di altro nome in mezzo)
        let mut gruppi: Vec<Gruppo> = vec![];
        for f in con_miniature(&app, trovate) {
            let c = f.percorso.as_deref().map(|p| blocco_di(Path::new(p))).unwrap_or_default();
            let cartella = c.display().to_string();
            match gruppi.iter_mut().find(|g| g.cartella == cartella) {
                Some(g) => g.foto.push(f),
                None => gruppi.push(Gruppo { nome: if f.percorso.is_some() { nome_cartella(&c) } else { "Foto non raggiungibili".into() }, cartella, foto: vec![f] }),
            }
        }
        Ok(Risultati { gruppi, totale, libere: r.libere })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(serde::Serialize)]
pub struct Sessione {
    cartella: String,
    nome: String,
    tipo: nucleo::importa::Tipo,
    foto: usize,
}

/// Per sessione: i blocchi importati il cui nome o cartella contiene il testo (accenti e maiuscole non contano),
/// dal più recente. Le foto di altri restano fuori (SPEC §4.5).
// shortcut: solo i blocchi passati da Importa; quelli vecchi arrivano coi profili (SPEC §4.10, D54).
#[tauri::command]
pub fn sessioni(app: tauri::AppHandle, testo: String) -> Result<Vec<Sessione>, String> {
    let archivio = PathBuf::from(crate::importa::impostazioni(&app)?.archivio);
    let r = nucleo::importa::Registro::leggi(&crate::importa::dati(&app, "importa.json")?)?;
    let cerca = nucleo::dizionario::normale(&testo);
    Ok(r.blocchi
        .iter()
        .rev()
        .filter(|b| !b.dettagli.di_altri)
        .filter(|b| nucleo::dizionario::normale(&format!("{} {}", b.dettagli.nome, b.cartella.display())).contains(&cerca))
        .map(|b| Sessione {
            cartella: archivio.join(&b.cartella).display().to_string(),
            nome: if b.dettagli.nome.is_empty() { nome_cartella(&b.cartella) } else { b.dettagli.nome.clone() },
            tipo: b.tipo,
            foto: b.scatti.len(),
        })
        .collect())
}

/// Le foto di un blocco, registrate (serve l'impronta per metterle in una raccolta).
#[tauri::command]
pub async fn foto_blocco(app: tauri::AppHandle, cartella: String) -> Result<Gruppo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let c = PathBuf::from(&cartella);
        let percorsi = foto_del_blocco(&c).map_err(|e| format!("{cartella}: {e}"))?;
        let trovate = crate::con_db(&app, |db| {
            db.registra_tutte(&percorsi); // shortcut: una foto che non si registra resta fuori senza avviso; mostrarlo quando serve
            Ok(percorsi
                .iter()
                .filter_map(|p| Some(Trovata { impronta: db.impronta_di(p).ok()??, percorso: Some(p.display().to_string()) }))
                .collect::<Vec<_>>())
        })?;
        Ok(Gruppo { nome: nome_cartella(&c), cartella, foto: con_miniature(&app, trovate) })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn raccolte(app: tauri::AppHandle) -> Result<Vec<Raccolta>, String> {
    crate::con_db(&app, |db| db.raccolte())
}

/// Mette le foto in una raccolta: quella con `id`, o una nuova con `nome`. Restituisce l'id e quante foto sono entrate.
#[tauri::command]
pub fn aggiungi_a_raccolta(app: tauri::AppHandle, id: Option<i64>, nome: Option<String>, impronte: Vec<String>, ricerca: Option<String>) -> Result<(i64, usize), String> {
    crate::con_db(&app, |db| {
        let id = match (id, nome) {
            (Some(id), _) => id,
            (None, Some(n)) => db.crea_raccolta(&n)?,
            (None, None) => return Err("scegli una raccolta o dai un nome a una nuova".into()),
        };
        Ok((id, db.aggiungi_a_raccolta(id, &impronte, ricerca.as_deref())?))
    })
}

#[derive(serde::Serialize)]
pub struct RaccoltaAperta {
    raccolta: Raccolta,
    foto: Vec<Foto>,
}

#[tauri::command]
pub async fn raccolta(app: tauri::AppHandle, id: i64) -> Result<RaccoltaAperta, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (raccolta, foto) = crate::con_db(&app, |db| Ok((db.raccolta(id)?, db.foto_raccolta(id)?)))?;
        Ok(RaccoltaAperta { raccolta, foto: con_miniature(&app, foto) })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn ordina_raccolta(app: tauri::AppHandle, id: i64, impronte: Vec<String>) -> Result<(), String> {
    crate::con_db(&app, |db| db.ordina_raccolta(id, &impronte))
}

#[tauri::command]
pub fn togli_da_raccolta(app: tauri::AppHandle, id: i64, impronte: Vec<String>) -> Result<(), String> {
    crate::con_db(&app, |db| db.togli_da_raccolta(id, &impronte))
}

#[tauri::command]
pub fn rinomina_raccolta(app: tauri::AppHandle, id: i64, nome: String) -> Result<(), String> {
    crate::con_db(&app, |db| db.rinomina_raccolta(id, &nome))
}

#[tauri::command]
pub fn elimina_raccolta(app: tauri::AppHandle, id: i64) -> Result<(), String> {
    crate::con_db(&app, |db| db.elimina_raccolta(id))
}

/// Com'è finito uno zip: `file` oppure `errore`.
#[derive(serde::Serialize, Clone)]
struct ZipFinito {
    nome: String,
    file: Option<String>,
    errore: Option<String>,
}

/// «Crea zip» (SPEC §4.8, D144): chiede la cartella (parte da Download) e ci mette lo zip della raccolta. Avvisa la finestra
/// a ogni foto con l'evento «zip» (fatte, totale) e alla fine con «zip-finito»: un evento e non il valore restituito,
/// perché la pagina che l'ha chiesto può essere stata lasciata e riaperta.
// shortcut: se alla fine è aperta un'altra pagina (Importa, passata) l'esito non si vede; quando ci sarà una barra comune, lì.
#[tauri::command]
pub async fn crea_zip(app: tauri::AppHandle, finestra: tauri::Window, id: i64) -> Result<(), String> {
    // prima del pannello: se una foto non si raggiunge si sa subito
    let (raccolta, foto) = crate::con_db(&app, |db| Ok((db.raccolta(id)?, db.file_raccolta(id)?)))?;
    let mut pannello = finestra.dialog().file().set_parent(&finestra).set_title("Cartella dove creare lo zip");
    if let Ok(d) = app.path().download_dir() {
        pannello = pannello.set_directory(d);
    }
    let Some(cartella) = pannello.blocking_pick_folder() else { return Ok(()) };
    let cartella = cartella.into_path().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let stato = app.state::<crate::Stato>();
        let _uno = stato.zip.try_lock().map_err(|_| "Creazione di uno zip già in corso")?;
        let r = nucleo::zip_raccolta::crea(&raccolta.nome, &foto, &cartella, |n, t| {
            app.emit("zip", (n, t)).ok();
        });
        let (file, errore) = match r {
            Ok(p) => (Some(p.display().to_string()), None),
            Err(e) => (None, Some(e)),
        };
        app.emit("zip-finito", ZipFinito { nome: raccolta.nome, file, errore }).ok();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
