//! «Modelli di riconoscimento» nell'Inizio (SPEC §4.1): che cosa manca, e lo scaricamento (D111, D165).
use nucleo::modelli::{presente, scarica, DELL_APP};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};

/// Preso mentre si scarica: uno scaricamento alla volta, e l'aggiornamento dell'app aspetta.
#[derive(Default)]
pub struct Scaricamento(pub std::sync::Mutex<()>);

/// `ARCHIVISTA_MODELLI`, altrimenti «modelli» fra i dati dell'app.
pub fn cartella(app: &AppHandle) -> Result<PathBuf, String> {
    match std::env::var_os("ARCHIVISTA_MODELLI") {
        Some(c) => Ok(c.into()),
        None => Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("modelli")),
    }
}

#[derive(serde::Serialize)]
pub struct Riga {
    nome: &'static str,
    riconosce: &'static str,
    licenza: &'static str,
    byte: u64,
    presente: bool,
}

#[derive(serde::Serialize)]
pub struct Situazione {
    modelli: Vec<Riga>,
    /// Lo scaricamento continua anche cambiando schermata: chi torna all'Inizio lo ritrova.
    in_corso: bool,
}

#[tauri::command]
pub fn stato_modelli(app: AppHandle) -> Result<Situazione, String> {
    let c = cartella(&app)?;
    let modelli = DELL_APP.iter().map(|m| Riga { nome: m.nome, riconosce: m.riconosce, licenza: m.licenza, byte: m.byte, presente: presente(m, &c) }).collect();
    let in_corso = app.state::<Scaricamento>().0.try_lock().is_err();
    Ok(Situazione { modelli, in_corso })
}

/// Scarica ciò che manca (evento «modelli»: byte fatti, totale); alla fine, bene o male, l'evento «modelli-fine» col motivo se non è riuscito.
#[tauri::command]
pub async fn scarica_modelli(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let stato = app.state::<Scaricamento>();
        let Ok(uno) = stato.0.try_lock() else { return Ok(()) }; // già in corso: gli eventi arrivano lo stesso
        let totale: u64 = DELL_APP.iter().map(|m| m.byte).sum();
        let mut detti = u64::MAX;
        let r = cartella(&app).and_then(|c| {
            scarica(&DELL_APP, &c, |fatti| {
                // un evento ogni 0,1%: di più la finestra non li mostra
                if detti != fatti * 1000 / totale {
                    detti = fatti * 1000 / totale;
                    app.emit("modelli", (fatti, totale)).ok();
                }
            })
        });
        drop(uno);
        app.emit("modelli-fine", r.err()).ok();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
