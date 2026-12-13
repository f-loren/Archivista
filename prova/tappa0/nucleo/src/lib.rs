//! Tappa 0 di Archivista: le quattro parti da provare (miniature, SigLIP, EXIF, sidecar).
pub mod miniature;
pub mod siglip;
pub mod exif_data;
pub mod sidecar;
pub mod gusto;

use std::path::{Path, PathBuf};

/// Le foto JPG di una cartella (non ricorsiva), in ordine di nome. Salta i file «._» del Mac.
pub fn foto_in(cartella: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(cartella)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let nome = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            !nome.starts_with("._")
                && matches!(p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(), Some("jpg" | "jpeg"))
        })
        .collect();
    v.sort();
    Ok(v)
}
