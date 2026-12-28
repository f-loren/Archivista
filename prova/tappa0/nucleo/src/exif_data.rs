use std::io::{BufRead, Read, Seek};
use std::path::Path;

/// Data di scatto (DateTimeOriginal, altrimenti DateTime) come scritta nell'EXIF: «AAAA:MM:GG hh:mm:ss».
pub fn data_scatto(foto: &Path) -> Option<String> {
    data_e_modello(foto).0
}

/// La testa di un TIFF o di un RAW che di solito contiene tutto l'EXIF: nei NEF, ARW e CR2 provati bastano 256 KB.
const TESTA: u64 = 512 << 10;

/// L'EXIF di una foto. La libreria di un TIFF legge tutto il file: qui prima la testa, e il resto solo se non basta.
/// Se la testa si legge senza errori ogni campo sta lì dentro, quindi il risultato è lo stesso.
fn leggi(r: &mut (impl BufRead + Seek)) -> Option<exif::Exif> {
    let mut b = vec![];
    r.by_ref().take(4).read_to_end(&mut b).ok()?;
    if !matches!(&b[..], b"MM\0\x2a" | b"II\x2a\0") {
        r.rewind().ok()?;
        return exif::Reader::new().read_from_container(r).ok();
    }
    r.by_ref().take(TESTA - 4).read_to_end(&mut b).ok()?;
    exif::Reader::new().read_raw(b.clone()).ok().or_else(|| {
        r.read_to_end(&mut b).ok()?;
        exif::Reader::new().read_raw(b).ok()
    })
}

/// Data di scatto, come sopra, e «marca modello» della fotocamera o dello scanner (vuoto se manca).
pub fn data_e_modello(foto: &Path) -> (Option<String>, String) {
    let Some(e) = std::fs::File::open(foto).ok().and_then(|f| leggi(&mut std::io::BufReader::new(f))) else {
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

#[cfg(test)]
mod test {
    use super::*;
    use std::io::{Cursor, SeekFrom};

    /// Conta i byte chiesti al file, come se fosse sulla scheda.
    struct Conta(Cursor<Vec<u8>>, usize);
    impl Read for Conta {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            let n = self.0.read(b)?;
            self.1 += n;
            Ok(n)
        }
    }
    impl Seek for Conta {
        fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> {
            self.0.seek(p)
        }
    }

    /// Un TIFF di `byte` byte con la sola data (DateTime), scritta in `dove`.
    fn tiff(dove: usize, byte: usize) -> Vec<u8> {
        let mut v = b"MM\0\x2a\0\0\0\x08\0\x01\x01\x32\0\x02\0\0\0\x14".to_vec();
        v.extend_from_slice(&u32::try_from(dove).unwrap().to_be_bytes());
        v.resize(byte, 0);
        v[dove..dove + 19].copy_from_slice(b"2026:12:28 01:13:00");
        v
    }

    /// La data trovata e quanti byte si sono letti.
    fn prova(v: Vec<u8>) -> (Option<String>, usize) {
        let mut r = std::io::BufReader::new(Conta(Cursor::new(v), 0));
        let data = leggi(&mut r).map(|e| e.get_field(exif::Tag::DateTime, exif::In::PRIMARY).unwrap().display_value().to_string());
        (data, r.get_ref().1)
    }

    #[test]
    fn di_un_raw_si_legge_solo_la_testa() {
        const INTERO: usize = 4 << 20;
        let data = Some("2026-12-28 01:13:00".to_string());
        let (d, letti) = prova(tiff(100, INTERO));
        assert_eq!(d, data);
        assert!(letti < INTERO / 4, "letti {letti} byte");
        // data che finisce giusto con la testa, un byte oltre, in fondo al file, e file più corto della testa
        let testa = TESTA as usize;
        for (dove, byte, tutto) in [(testa - 20, INTERO, false), (testa - 19, INTERO, true), (INTERO - 20, INTERO, true), (100, 200, true)] {
            let (d, letti) = prova(tiff(dove, byte));
            assert_eq!((d, letti == byte), (data.clone(), tutto), "data in {dove} di {byte}, letti {letti}");
        }
        assert_eq!(prova(b"MM\0\x2a".to_vec()).0, None, "troncato");
        assert_eq!(prova(vec![]).0, None);
        assert_eq!(prova(crate::importa::test::jpeg_con_data("2026:12:28 01:13:00")).0, data, "gli altri formati come prima");
    }
}
