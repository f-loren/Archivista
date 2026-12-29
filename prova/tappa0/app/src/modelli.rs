//! «Modelli di riconoscimento» nell'Inizio (SPEC §4.11): che cosa manca, e lo scaricamento (D111, D165).
use nucleo::modelli::{mancano, scarica, DELL_APP};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Default)]
pub struct Scaricamento {
    /// Preso mentre si scarica: uno scaricamento alla volta, e l'aggiornamento dell'app aspetta.
    pub in_corso: Mutex<()>,
    /// Perché l'ultimo non è riuscito: chi in quel momento era in un'altra schermata lo legge tornando.
    errore: Mutex<Option<String>>,
}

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
    mancano: u64,
}

#[derive(serde::Serialize)]
pub struct Situazione {
    modelli: Vec<Riga>,
    /// Lo scaricamento continua anche cambiando schermata: chi torna all'Inizio lo ritrova.
    in_corso: bool,
    errore: Option<String>,
}

#[tauri::command]
pub fn stato_modelli(app: AppHandle) -> Result<Situazione, String> {
    let c = cartella(&app)?;
    let modelli = DELL_APP.iter().map(|m| Riga { nome: m.nome, riconosce: m.riconosce, licenza: m.licenza, byte: m.byte, mancano: mancano(m, &c) }).collect();
    let stato = app.state::<Scaricamento>();
    let in_corso = stato.in_corso.try_lock().is_err();
    let errore = stato.errore.lock().map_err(|e| e.to_string())?.clone();
    Ok(Situazione { modelli, in_corso, errore })
}

/// Scarica ciò che manca (evento «modelli»: byte fatti, totale); alla fine, bene o male, l'evento «modelli-fine»; il motivo, se non è riuscito, sta in `stato_modelli`.
#[tauri::command]
pub async fn scarica_modelli(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let stato = app.state::<Scaricamento>();
        let uno = stato.in_corso.try_lock().map_err(|_| "Scaricamento o aggiornamento già in corso")?;
        *stato.errore.lock().map_err(|e| e.to_string())? = None;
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
        *stato.errore.lock().map_err(|e| e.to_string())? = r.err();
        drop(uno);
        app.emit("modelli-fine", ()).ok();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
