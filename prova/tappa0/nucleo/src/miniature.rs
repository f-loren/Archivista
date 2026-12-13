use rayon::prelude::*;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

pub const LATO: u32 = 256;

/// Nome in cache: dipende da percorso, dimensione e data di modifica, così una foto cambiata si rifà.
// shortcut: DefaultHasher non promette lo stesso valore fra versioni di Rust; al nucleo vero usare blake3 o sha256.
pub fn nome_cache(foto: &Path) -> std::io::Result<String> {
    let m = std::fs::metadata(foto)?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    foto.hash(&mut h);
    m.len().hash(&mut h);
    m.modified()?.hash(&mut h);
    Ok(format!("{:016x}.jpg", h.finish()))
}

/// Crea (se manca) la miniatura di una foto e ne restituisce il percorso in cache.
pub fn miniatura(foto: &Path, cache: &Path) -> Result<PathBuf, String> {
    let dest = cache.join(nome_cache(foto).map_err(|e| e.to_string())?);
    if dest.exists() {
        return Ok(dest);
    }
    let img = image::open(foto).map_err(|e| format!("{}: {e}", foto.display()))?;
    let t = img.thumbnail(LATO, LATO).to_rgb8();
    // scrittura su file temporaneo e rinomina: una miniatura a metà non resta mai in cache
    let tmp = dest.with_extension("tmp");
    t.save_with_format(&tmp, image::ImageFormat::Jpeg).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// Tutte le miniature in parallelo. Una foto illeggibile non ferma le altre: torna come errore nella sua posizione.
pub fn tutte(foto: &[PathBuf], cache: &Path) -> Vec<Result<PathBuf, String>> {
    std::fs::create_dir_all(cache).ok();
    foto.par_iter().map(|f| miniatura(f, cache)).collect()
}
