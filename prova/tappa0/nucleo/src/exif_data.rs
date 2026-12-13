use std::path::Path;

/// Data di scatto (DateTimeOriginal, altrimenti DateTime) come scritta nell'EXIF: «AAAA:MM:GG hh:mm:ss».
pub fn data_scatto(foto: &Path) -> Option<String> {
    let f = std::fs::File::open(foto).ok()?;
    let e = exif::Reader::new().read_from_container(&mut std::io::BufReader::new(f)).ok()?;
    [exif::Tag::DateTimeOriginal, exif::Tag::DateTime].iter().find_map(|t| {
        e.get_field(*t, exif::In::PRIMARY).and_then(|c| match &c.value {
            exif::Value::Ascii(v) => v.first().map(|s| String::from_utf8_lossy(s).trim().to_string()),
            _ => None,
        })
    })
}
