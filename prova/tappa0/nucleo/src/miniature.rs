use image::metadata::Orientation;
use rayon::prelude::*;
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Il doppio dei 168 px più grandi a cui si mostrano, per gli schermi fitti.
pub const LATO: u32 = 340;
/// Il lato lungo della foto grande in «Una alla volta».
const LATO_GRANDE: u32 = 1600;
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

/// Il nome della miniatura ha il lato davanti: cambiando il lato si rifanno le miniature, non le impronte (`.vec`), che usano `nome_cache`.
pub fn nome_miniatura(foto: &Path) -> std::io::Result<String> {
    Ok(format!("{LATO}{}", nome_cache(foto)?))
}

/// Crea (se manca) la miniatura di una foto e ne restituisce il percorso in cache.
pub fn miniatura(foto: &Path, cache: &Path) -> Result<PathBuf, String> {
    let dest = cache.join(nome_miniatura(foto).map_err(|e| e.to_string())?);
    if !dest.exists() {
        riduci(foto, LATO, dest.clone())?;
        // quella da 256 px delle versioni fino alla 0.0.4, senza lato nel nome
        std::fs::remove_file(cache.join(nome_cache(foto).map_err(|e| e.to_string())?)).ok();
    }
    Ok(dest)
}

/// Come `miniatura`, per la foto grande; in cache ha lo stesso nome col lato davanti.
// shortcut: restano in cache, circa 0,3 MB l'una; se le passate «Una alla volta» diventano migliaia, togliere le più vecchie.
pub fn grande(foto: &Path, cache: &Path) -> Result<PathBuf, String> {
    riduci(foto, LATO_GRANDE, cache.join(format!("{LATO_GRANDE}{}", nome_cache(foto).map_err(|e| e.to_string())?)))
}

/// Una foto di qualunque tipo; di un RAW l'anteprima, col lato lungo di almeno `lato_min` se c'è.
pub fn apri(foto: &Path, lato_min: u32) -> Result<image::DynamicImage, String> {
    if crate::importa::e_raw(foto) { apri_raw(foto, lato_min) } else { crate::apri(foto).map_err(|e| e.to_string()) }
}

fn riduci(foto: &Path, lato: u32, dest: PathBuf) -> Result<PathBuf, String> {
    if dest.exists() {
        return Ok(dest);
    }
    let img = apri(foto, lato).map_err(|e| format!("{}: {e}", foto.display()))?;
    // una foto più piccola resta com'è: ingrandirla non aggiunge niente
    let t = if lato > LATO && img.width().max(img.height()) <= lato { img } else { img.thumbnail(lato, lato) }.to_rgb8();
    // scrittura su file temporaneo e rinomina: una miniatura a metà non resta mai in cache
    // e ognuno ha il suo: la stessa foto si può chiedere due volte insieme
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let tmp = dest.with_extension(format!("{}tmp", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    t.save_with_format(&tmp, image::ImageFormat::Jpeg).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// La testata del JPEG che comincia all'inizio di `b`, se è di un tipo che si apre (non quello senza perdita dei dati RAW):
/// il lato lungo e dove comincia la parte compressa. Oltre 100 segmenti non è un JPEG di fotocamera.
fn testata_jpeg(b: &[u8]) -> Option<(u32, usize)> {
    let (mut j, mut lato) = (2, 0);
    for _ in 0..100 {
        let &[0xff, m, a, c] = b.get(j..j + 4)? else { return None };
        if matches!(m, 0xc0..=0xc2) {
            let d = b.get(j + 5..j + 9)?;
            lato = u32::from(u16::from_be_bytes([d[0], d[1]]).max(u16::from_be_bytes([d[2], d[3]])));
        }
        j += 2 + usize::from(u16::from_be_bytes([a, c]));
        if m == 0xda {
            return (lato > 0).then_some((lato, j));
        }
    }
    None
}

/// L'anteprima JPEG che la fotocamera mette dentro il RAW: si cerca nei byte, senza leggere il formato di ogni marca.
/// La più piccola che basta per la miniatura; se nessuna basta, la più grande. Ogni byte si scorre una volta sola:
/// un file rovinato non deve bloccare la scheda.
// shortcut: in un DNG compresso con perdita i riquadri dell'immagine sono JPEG normali e potrebbero passare per anteprima: da provare con un file vero.
fn anteprima(b: &[u8], lato_min: u32) -> Option<(u32, &[u8])> {
    let mut trovate = vec![];
    let (mut i, mut senza_fine_da) = (0, b.len()); // da `senza_fine_da` in poi non c'è la fine di nessun JPEG
    while i + 3 <= b.len() {
        let testata = (b[i..i + 3] == [0xff, 0xd8, 0xff]).then(|| testata_jpeg(&b[i..])).flatten();
        let Some((lato, inizio)) = testata else {
            i += 1;
            continue;
        };
        let inizio = i + inizio;
        let coda = b.get(inizio..(senza_fine_da + 1).min(b.len())).unwrap_or_default();
        let Some(p) = coda.windows(2).position(|w| w == [0xff, 0xd9]) else {
            senza_fine_da = senza_fine_da.min(inizio);
            i += 1;
            continue;
        };
        let fine = inizio + p + 2;
        trovate.push((lato, &b[i..fine]));
        i = fine;
    }
    trovate.into_iter().min_by_key(|&(lato, _)| if lato >= lato_min { lato } else { u32::MAX - lato })
}

/// Le anteprime stanno in testa al file: di solito basta leggere questo, senza tutto il RAW dalla scheda.
const TESTA: u64 = 2 << 20;

// shortcut: in RAF, RW2, ORF e CR3 vale l'orientamento scritto nell'anteprima; se manca (CR3) una foto verticale resta coricata.
fn apri_raw(foto: &Path, lato_min: u32) -> Result<image::DynamicImage, String> {
    let e = |x: std::io::Error| x.to_string();
    let mut f = std::fs::File::open(foto).map_err(e)?;
    let mut b = vec![];
    (&mut f).take(TESTA).read_to_end(&mut b).map_err(e)?;
    if !anteprima(&b, lato_min).is_some_and(|(lato, _)| lato >= lato_min) {
        f.read_to_end(&mut b).map_err(e)?;
    }
    let (_, jpg) = anteprima(&b, lato_min).ok_or("nessuna anteprima dentro il RAW")?;
    // l'anteprima di solito non dice come va girata: lo dice il RAW
    let exif = exif::Reader::new().continue_on_error(true).read_raw(b.clone()).or_else(|x| x.distill_partial_result(|_| {}));
    let giro = exif.ok().and_then(|x| x.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?.value.get_uint(0));
    let giro = giro.and_then(|g| Orientation::from_exif(u8::try_from(g).ok()?));
    crate::apri_girata(jpg, giro).map_err(|x| x.to_string())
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

    fn jpeg(l: u32, a: u32) -> Vec<u8> {
        let mut c = std::io::Cursor::new(vec![]);
        image::RgbImage::new(l, a).write_to(&mut c, image::ImageFormat::Jpeg).unwrap();
        c.into_inner()
    }

    /// Un finto RAW TIFF: l'orientamento in IFD0, poi i JPEG uno dopo l'altro.
    fn raw(orientamento: u8, jpeg: &[&[u8]]) -> Vec<u8> {
        let mut v = b"MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
        v.extend_from_slice(&[orientamento, 0, 0, 0, 0, 0, 0]);
        for j in jpeg {
            v.extend_from_slice(&[0; 32]);
            v.extend_from_slice(j);
        }
        v
    }

    #[test]
    fn dal_raw_l_anteprima_giusta_e_girata() {
        let (piccola, giusta, piena) = (jpeg(160, 120), jpeg(400, 200), jpeg(1200, 800));
        let tronco = &jpeg(600, 400)[..300]; // intestazione e basta: non si usa
        let mut senza_perdita = jpeg(300, 300);
        let sof = senza_perdita.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
        senza_perdita[sof + 1] = 0xc3; // come i dati dei RAW in DNG e CR2
        let b = raw(1, &[&piccola, &senza_perdita, &piena, &giusta, tronco]);
        assert_eq!(anteprima(&b, LATO).unwrap(), (400, &giusta[..]));
        assert_eq!(anteprima(&raw(1, &[&piccola]), LATO).unwrap().0, 160, "se non c'è di meglio");
        assert!(anteprima(&raw(1, &[&senza_perdita, tronco]), LATO).is_none());

        let dir = std::env::temp_dir().join(format!("archivista-raw-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("DSC_1.NEF");
        std::fs::write(&f, raw(6, &[&giusta])).unwrap();
        assert!(apri(&f, 384).is_ok(), "serve anche all'impronta per le proposte");
        let m = image::open(miniatura(&f, &dir).unwrap()).unwrap();
        assert_eq!((m.width(), m.height()), (170, 340), "verticale");

        // l'anteprima buona oltre i primi 2 MB si trova lo stesso
        let mut lontana = raw(1, &[&piccola]);
        lontana.resize(TESTA as usize + 10, 0);
        lontana.extend_from_slice(&giusta);
        let f = dir.join("DSC_2.arw");
        std::fs::write(&f, lontana).unwrap();
        assert_eq!(image::open(miniatura(&f, &dir).unwrap()).unwrap().width(), 340);

        let f = dir.join("DSC_3.nef");
        std::fs::write(&f, raw(1, &[])).unwrap();
        assert!(miniatura(&f, &dir).unwrap_err().contains("nessuna anteprima"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn un_raw_rovinato_non_blocca() {
        let t = std::time::Instant::now();
        // ogni inizio ripercorrerebbe tutta la catena di segmenti, o cercherebbe la fine fino in fondo
        let catena = b"\xff\xd8\xff\xe0\x00\x04".repeat(1 << 18);
        let mut senza_fine = b"\xff\xd8\xff\xc0\x00\x0b\x08\x01\x90\x01\x90\x01\x01\x11\x00\xff\xda\x00\x02".repeat(1 << 16);
        assert!(anteprima(&catena, LATO).is_none());
        assert!(anteprima(&senza_fine, LATO).is_none());
        senza_fine.extend_from_slice(&[0xff, 0xd9]);
        assert_eq!(anteprima(&senza_fine, LATO).unwrap().0, 400);
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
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

    #[test]
    fn la_foto_grande_sta_accanto_alla_miniatura_e_non_si_ingrandisce() {
        let d = std::env::temp_dir().join(format!("archivista-grande-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("a.png"), d.join("b.png"));
        image::RgbImage::new(2400, 1200).save(&a).unwrap();
        image::RgbImage::new(700, 500).save(&b).unwrap();
        let lato = |p: PathBuf| image::image_dimensions(p).unwrap();
        assert_eq!(lato(grande(&a, &d).unwrap()), (1600, 800));
        assert_eq!(lato(grande(&b, &d).unwrap()), (700, 500));
        assert_eq!(lato(miniatura(&a, &d).unwrap()), (340, 170), "non prende il posto della miniatura");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn la_miniatura_vecchia_si_rifa_e_l_impronta_resta() {
        let d = std::env::temp_dir().join(format!("archivista-mini-vecchia-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let foto = d.join("a.png");
        image::RgbImage::new(1200, 800).save(&foto).unwrap();
        // come le lasciava la 0.0.4
        let vecchia = d.join(nome_cache(&foto).unwrap());
        image::RgbImage::new(256, 171).save(&vecchia).unwrap();
        crate::siglip::salva_impronta(&foto, &d, &[0.5, 1.0]).unwrap();

        let m = miniatura(&foto, &d).unwrap();
        assert_eq!(image::image_dimensions(&m).unwrap().0, LATO);
        assert!(!vecchia.exists(), "non resta a occupare posto");
        assert_eq!(crate::siglip::dalla_cache(&foto, &d), Some(vec![0.5, 1.0]), "rifarla costa molto");
        assert_eq!(miniatura(&foto, &d).unwrap(), m);
        std::fs::remove_dir_all(&d).ok();
    }
}
