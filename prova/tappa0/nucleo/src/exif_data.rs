use std::path::Path;

/// Data di scatto (DateTimeOriginal, altrimenti DateTime) come scritta nell'EXIF: «AAAA:MM:GG hh:mm:ss».
pub fn data_scatto(foto: &Path) -> Option<String> {
    data_e_modello(foto).0
}

/// Data di scatto, come sopra, e «marca modello» della fotocamera o dello scanner (vuoto se manca).
pub fn data_e_modello(foto: &Path) -> (Option<String>, String) {
    let Some(e) = std::fs::File::open(foto).ok().and_then(|f| exif::Reader::new().read_from_container(&mut std::io::BufReader::new(f)).ok()) else {
        return (None, String::new());
    };
    let testo = |t: exif::Tag| {
        e.get_field(t, exif::In::PRIMARY).and_then(|c| match &c.value {
            exif::Value::Ascii(v) => v.first().map(|s| String::from_utf8_lossy(s).trim().to_string()).filter(|s| !s.is_empty()),
            _ => None,
        })
    };
    let data = testo(exif::Tag::DateTimeOriginal).or_else(|| testo(exif::Tag::DateTime));
    let modello = [testo(exif::Tag::Make), testo(exif::Tag::Model)].into_iter().flatten().collect::<Vec<_>>().join(" ");
    (data, modello)
}
