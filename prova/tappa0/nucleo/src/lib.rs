//! Tappa 0 di Archivista: le quattro parti da provare (miniature, SigLIP, EXIF, sidecar).
pub mod miniature;
pub mod siglip;
pub mod exif_data;
mod incorporati;
pub mod sidecar;
pub mod xmp;
pub mod impronta;
pub mod db;
pub mod gusto;
pub mod dizionario;
pub mod interprete;
pub mod modelli;
pub mod specialisti;
pub mod importa;
pub mod cerca;
pub mod parole;
pub mod analisi;
pub mod aiutante;
pub mod scrittura;

use std::path::{Path, PathBuf};

/// Apre una foto già raddrizzata secondo l'orientamento EXIF. Tutto ciò che guarda i pixel passa di qui.
pub fn apri(foto: &Path) -> image::ImageResult<image::DynamicImage> {
    raddrizza(image::ImageReader::open(foto)?.into_decoder()?, None)
}

/// Come `apri`, ma da byte già in memoria (Archivista server); il formato si riconosce dal contenuto.
pub fn apri_byte(byte: &[u8]) -> image::ImageResult<image::DynamicImage> {
    apri_girata(byte, None)
}

/// Come `apri_byte`, ma girata come dice chi chiama (l'anteprima di un RAW); con `None` vale il suo EXIF.
pub(crate) fn apri_girata(byte: &[u8], giro: Option<image::metadata::Orientation>) -> image::ImageResult<image::DynamicImage> {
    raddrizza(image::ImageReader::new(std::io::Cursor::new(byte)).with_guessed_format()?.into_decoder()?, giro)
}

fn raddrizza(mut d: impl image::ImageDecoder, giro: Option<image::metadata::Orientation>) -> image::ImageResult<image::DynamicImage> {
    let o = giro.unwrap_or_else(|| d.orientation().unwrap_or(image::metadata::Orientation::NoTransforms)); // EXIF rotto: la foto si apre com'è
    image::Limits::default().reserve(d.total_bytes())?; // il tetto di 512 MiB di image::open, che from_decoder salta
    let mut img = image::DynamicImage::from_decoder(d)?;
    img.apply_orientation(o);
    Ok(img)
}

/// Le foto JPG e TIFF di una cartella (non ricorsiva), in ordine di nome. Salta i file «._» del Mac.
pub fn foto_in(cartella: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(cartella)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| e_foto_aperta(p))
        .collect();
    v.sort();
    Ok(v)
}

/// Una foto che `apri` sa leggere (JPG e TIFF), non un file «._» del Mac.
pub fn e_foto_aperta(p: &Path) -> bool {
    let nome = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    !nome.starts_with("._") && matches!(p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(), Some("jpg" | "jpeg" | "tif" | "tiff"))
}

/// Legge un registro JSON; se il file non c'è ancora, quello vuoto. Un file rotto è un errore, mai un registro vuoto.
pub fn leggi_json<T: serde::de::DeserializeOwned + Default>(file: &Path) -> Result<T, String> {
    match std::fs::read(file) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", file.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

/// Scrive su un file temporaneo e poi lo rinomina: un registro a metà non resta mai.
pub fn salva_json<T: serde::Serialize>(dato: &T, file: &Path) -> Result<(), String> {
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    use std::io::Write;
    let e = |x: std::io::Error| format!("{}: {x}", file.display());
    let tmp = file.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp).map_err(e)?;
    f.write_all(&serde_json::to_vec_pretty(dato).map_err(|x| x.to_string())?).map_err(e)?;
    f.sync_all().map_err(e)?; // senza, dopo un'interruzione di corrente il nome nuovo può puntare a un file vuoto
    if file.exists() {
        std::fs::copy(file, file.with_extension("json.bak")).map_err(e)?; // la versione prima, se l'ultima si rompe
    }
    std::fs::rename(&tmp, file).map_err(e)
}

#[cfg(test)]
mod test {
    /// Le esportazioni in `sviluppate/` sono spesso TIFF a 16 bit (SPEC §6): si elencano e si aprono come i JPG.
    #[test]
    fn tiff_elencati_e_aperti() {
        let dir = std::env::temp_dir().join(format!("archivista-tiff-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let img = image::DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(8, 4, image::Rgb([65535u16, 0, 0])));
        img.save(dir.join("b.tif")).unwrap();
        img.save(dir.join("c.TIFF")).unwrap();
        std::fs::write(dir.join("a.jpg"), crate::miniature::test::jpeg_girato(1)).unwrap();
        std::fs::write(dir.join("d.txt"), "no").unwrap();
        let v = super::foto_in(&dir).unwrap();
        let nomi: Vec<_> = v.iter().map(|p| p.file_name().unwrap().to_str().unwrap()).collect();
        assert_eq!(nomi, ["a.jpg", "b.tif", "c.TIFF"]);
        let t = super::apri(&dir.join("b.tif")).unwrap();
        assert_eq!((t.width(), t.height()), (8, 4));
        assert_eq!(t.to_rgb8().get_pixel(0, 0).0, [255, 0, 0]);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Un TIFF a 16 bit da 45 MP (circa 270 MB) si apre: il tetto di 512 MiB vale anche dentro il decoder TIFF.
    /// Ignorata di solito perché scrive 270 MB nella cartella temporanea: `cargo test -p nucleo -- --ignored`.
    #[test]
    #[ignore]
    fn tiff_grande_si_apre() {
        let f = std::env::temp_dir().join(format!("archivista-tiff-grande-{}.tif", std::process::id()));
        image::DynamicImage::ImageRgb16(image::ImageBuffer::new(8256, 5504)).save(&f).unwrap();
        let r = super::apri(&f).map(|i| (i.width(), i.height()));
        std::fs::remove_file(&f).ok();
        assert_eq!(r.unwrap(), (8256, 5504));
    }
}
