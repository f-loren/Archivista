//! «Informazioni» (SPEC §4.11): cerca la versione nuova fra le Release di GitHub, la scarica e la installa (D162).
//! La firma la controlla il plugin con la chiave pubblica di tauri.conf.json: un file non firmato da noi non si installa.
use crate::importa::StatoImporta;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

async fn cerca(app: &AppHandle) -> Result<Option<Update>, String> {
    let u = app.updater_builder().timeout(Duration::from_secs(15)).build().map_err(|e| e.to_string())?;
    u.check().await.map_err(|e| match e {
        Error::TargetNotFound(_) | Error::TargetsNotFound(_) => "Nessun aggiornamento disponibile per questo sistema".into(),
        e => format!("Ricerca non riuscita: {e}"),
    })
}

/// La versione più nuova di questa, se c'è.
#[tauri::command]
pub async fn cerca_aggiornamento(app: AppHandle) -> Result<Option<String>, String> {
    Ok(cerca(&app).await?.map(|u| u.version))
}

/// Scarica (evento «aggiorna»: byte fatti, totale), installa e riavvia. Se va bene non ritorna.
#[tauri::command]
pub async fn installa_aggiornamento(app: AppHandle) -> Result<(), String> {
    let mut nuova = cerca(&app).await?.ok_or("Nessun aggiornamento disponibile")?;
    nuova.timeout = None; // i 15 s valgono per la ricerca, non per lo scaricamento
    let mut fatti = 0;
    let byte = nuova
        .download(
            |n, totale| {
                fatti += n;
                app.emit("aggiorna", (fatti, totale)).ok();
            },
            || (),
        )
        .await
        .map_err(|e| format!("Scaricamento non riuscito: {e}"))?;
    // i quattro blocchi restano presi fino al riavvio: nessuna copia, scrittura, analisi o scaricamento a metà, nessuno nuovo
    let (importa, stato, modelli) = (app.state::<StatoImporta>(), app.state::<crate::Stato>(), app.state::<crate::modelli::Scaricamento>());
    let _uno = importa.registro.try_lock().map_err(|_| "Copia in corso: aggiornamento possibile al termine")?;
    let _una = stato.scrittura.try_lock().map_err(|_| "Scrittura dei sidecar in corso: aggiornamento possibile al termine")?;
    let _modelli = modelli.in_corso.try_lock().map_err(|_| "Scaricamento dei modelli in corso: aggiornamento possibile al termine")?;
    let analisi = app.state::<crate::analisi::StatoAnalisi>();
    let _analisi = analisi.in_corso.try_lock().map_err(|_| "Analisi in corso: aggiornamento possibile al termine")?;
    nuova.install(byte).map_err(|e| format!("Installazione non riuscita: {e}"))?;
    app.restart()
}
