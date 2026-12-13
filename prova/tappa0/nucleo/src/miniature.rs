use rayon::prelude::*;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

pub const LATO: u32 = 256;
/// Si alza quando cambia il modo di fare le miniature: quelle già in cache si rifanno.
const VERSIONE: u8 = 2; // 2: orientamento EXIF

/// Nome in cache: dipende da percorso, dimensione e data di modifica, così una foto cambiata si rifà.
// shortcut: DefaultHasher non promette lo stesso valore fra versioni di Rust; al nucleo vero usare blake3 o sha256.
pub fn nome_cache(foto: &Path) -> std::io::Result<String> {
    let m = std::fs::metadata(foto)?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    VERSIONE.hash(&mut h);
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
    let img = crate::apri(foto).map_err(|e| format!("{}: {e}", foto.display()))?;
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

#[cfg(test)]
pub(crate) mod test {
    use super::*;

    /// JPEG 32×16, sinistra rossa e destra blu, con il solo tag EXIF «Orientation».
    pub(crate) fn jpeg_girato(orientamento: u8) -> Vec<u8> {
        let img = image::RgbImage::from_fn(32, 16, |x, _| image::Rgb(if x < 16 { [255, 0, 0] } else { [0, 0, 255] }));
        let mut jpg = std::io::Cursor::new(vec![]);
        img.write_to(&mut jpg, image::ImageFormat::Jpeg).unwrap();
        let jpg = jpg.into_inner();
        let mut v = jpg[..2].to_vec();
        v.extend_from_slice(b"\xff\xe1\x00\x22Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0");
        v.extend_from_slice(&[orientamento, 0, 0, 0, 0, 0, 0]);
        v.extend_from_slice(&jpg[2..]);
        v
    }

    #[test]
    fn la_miniatura_segue_l_orientamento_exif() {
        let dir = std::env::temp_dir().join(format!("archivista-mini-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let foto = dir.join("girata.jpg");
        std::fs::write(&foto, jpeg_girato(6)).unwrap(); // 6 = da ruotare di 90° in senso orario
        let m = image::open(miniatura(&foto, &dir).unwrap()).unwrap().to_rgb8();
        assert!(m.height() > m.width(), "{}×{}", m.width(), m.height());
        let (alto, basso) = (m.get_pixel(m.width() / 2, 4), m.get_pixel(m.width() / 2, m.height() - 5));
        assert!(alto[0] > 200 && basso[2] > 200, "alto {alto:?} basso {basso:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn dimensioni_enormi_dichiarate_sono_un_errore() {
        let mut v = jpeg_girato(1);
        let sof = v.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
        v[sof + 5..sof + 9].copy_from_slice(&[0xff; 4]); // altezza e larghezza 65535
        let foto = std::env::temp_dir().join(format!("archivista-enorme-{}.jpg", std::process::id()));
        std::fs::write(&foto, v).unwrap();
        let e = crate::apri(&foto).unwrap_err();
        assert!(matches!(e, image::ImageError::Limits(_)), "{e}");
        std::fs::remove_file(&foto).unwrap();
    }
}
