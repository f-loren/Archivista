//! Prova EXIF e sidecar: legge la data di scatto e crea `foto.jpg.xmp` con le parole `Mie|prova` e `Mie|albero`.
//! Uso: sidecar_prova <foto.jpg>   (mai su una foto dell'archivio vero: solo su una copia)
fn main() -> Result<(), String> {
    let foto = std::path::PathBuf::from(std::env::args_os().nth(1).ok_or("manca la foto")?);
    println!("data di scatto: {}", nucleo::exif_data::data_scatto(&foto).unwrap_or_else(|| "nessuna".into()));
    let esito = nucleo::sidecar::scrivi(&foto, &["prova", "albero"], &["Mie|prova", "Mie|albero"]).map_err(|e| format!("sidecar non scritto: {e}"))?;
    println!("{esito:?} {}", nucleo::sidecar::percorso(&foto).display());
    Ok(())
}
