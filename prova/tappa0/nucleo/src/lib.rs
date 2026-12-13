//! Tappa 0 di Archivista: le quattro parti da provare (miniature, SigLIP, EXIF, sidecar).
pub mod miniature;
pub mod siglip;
pub mod exif_data;
pub mod sidecar;
pub mod gusto;
pub mod dizionario;

use std::path::{Path, PathBuf};

/// Apre una foto già raddrizzata secondo l'orientamento EXIF. Tutto ciò che guarda i pixel passa di qui.
pub fn apri(foto: &Path) -> image::ImageResult<image::DynamicImage> {
    use image::ImageDecoder;
    let mut d = image::ImageReader::open(foto)?.into_decoder()?;
    let o = d.orientation().unwrap_or(image::metadata::Orientation::NoTransforms); // EXIF rotto: la foto si apre com'è
    image::Limits::default().reserve(d.total_bytes())?; // il tetto di 512 MiB di image::open, che from_decoder salta
    let mut img = image::DynamicImage::from_decoder(d)?;
    img.apply_orientation(o);
    Ok(img)
}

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
