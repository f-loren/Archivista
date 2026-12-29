//! Parole incorporate in JPEG/TIFF, solo per inizializzare un sidecar assente.
//! Niente pixel decodificati. Se un formato dei metadati non si può interpretare,
//! si salta il file anziché nascondere le parole che un altro programma vede.
use crate::xmp::{leggi_lista, nfc, NS_DC, NS_LR};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use tiff::{decoder::{ifd::Value, Decoder, Limits}, tags::{ByteOrder, Tag}};

const MAX_META: usize = 1024 * 1024;
type Esito<T> = Result<T, String>;
fn errore(e: impl std::fmt::Display) -> String { format!("metadati incorporati: {e}") }

#[derive(Default)]
struct Parole {
    soggetti: Vec<String>,
    gerarchie: Vec<String>,
}
fn aggiungi(v: &mut Vec<String>, s: String) {
    if !s.trim().is_empty() && !v.iter().any(|a| nfc(a) == nfc(&s)) {
        v.push(s);
    }
}
impl Parole {
    fn xmp(&mut self, b: &[u8]) -> Esito<()> {
        if b.len() > MAX_META { return Err(errore("XMP troppo grande")); }
        let x = std::str::from_utf8(b).map_err(errore)?.trim_end_matches('\0');
        let doc = roxmltree::Document::parse(x).map_err(errore)?;
        let esteso = "http://ns.adobe.com/xmp/note/";
        if doc.descendants().any(|n| n.tag_name().namespace() == Some(esteso) && n.tag_name().name() == "HasExtendedXMP"
            || n.attributes().any(|a| a.namespace() == Some(esteso) && a.name() == "HasExtendedXMP")) {
            return Err(errore("XMP esteso non supportato"));
        }
        // Il lettore condiviso interpreta le Description RDF di primo livello. Se la
        // proprietà compare altrove, non possiamo garantire di averla conservata.
        const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
        let descrizione = |n: roxmltree::Node| n.has_tag_name((RDF, "Description"))
            && n.parent().is_some_and(|p| p.has_tag_name((RDF, "RDF")));
        for n in doc.descendants().filter(|n| n.is_element()) {
            let campo = |ns, nome| (ns == Some(NS_DC) && nome == "subject") || (ns == Some(NS_LR) && nome == "hierarchicalSubject");
            if campo(n.tag_name().namespace(), n.tag_name().name()) {
                if !n.parent().is_some_and(descrizione)
                    || n.attributes().len() != 0
                    || n.children().filter(|c| c.is_element()).count() != 1
                    || !n.children().any(|c| c.has_tag_name((RDF, "Bag"))) {
                    return Err(errore("proprietà XMP non supportata"));
                }
            }
            if n.attributes().any(|a| campo(a.namespace(), a.name())) {
                return Err(errore("proprietà XMP lista rappresentata come attributo"));
            }
        }
        for s in leggi_lista(x, NS_DC, "subject").map_err(errore)? { aggiungi(&mut self.soggetti, s); }
        for s in leggi_lista(x, NS_LR, "hierarchicalSubject").map_err(errore)? { aggiungi(&mut self.gerarchie, s); }
        Ok(())
    }
    fn iptc(&mut self, mut b: &[u8]) -> Esito<()> {
        if b.len() > MAX_META { return Err(errore("IPTC troppo grande")); }
        let mut parole = Vec::new();
        let mut utf8 = false;
        while !b.is_empty() {
            if b.len() <= 3 && b.iter().all(|v| *v == 0) { break; } // padding LONG in TIFF
            let h = b.get(..5).ok_or_else(|| errore("IPTC troncato"))?;
            if h[0] != 0x1c { return Err(errore("IPTC IIM non valido")); }
            let (record, campo) = (h[1], h[2]);
            let len = u16::from_be_bytes([h[3], h[4]]);
            b = &b[5..];
            let n = if len & 0x8000 == 0 { len as usize } else {
                let k = (len & 0x7fff) as usize;
                if !(1..=4).contains(&k) { return Err(errore("lunghezza IPTC non supportata")); }
                let v = b.get(..k).ok_or_else(|| errore("IPTC troncato"))?;
                b = &b[k..];
                v.iter().fold(0usize, |n, a| (n << 8) | *a as usize)
            };
            let v = b.get(..n).ok_or_else(|| errore("IPTC troncato"))?;
            b = &b[n..];
            match (record, campo) {
                (1, 90) if v == b"\x1b%G" => utf8 = true,
                (1, 90) => return Err(errore("codifica IPTC non supportata")),
                (2, 25) => parole.push(v),
                _ => {}
            }
        }
        for p in parole {
            if !utf8 && !p.is_ascii() { return Err(errore("parola IPTC non ASCII senza codifica UTF-8 esplicita")); }
            let p = std::str::from_utf8(p).map_err(errore)?;
            aggiungi(&mut self.soggetti, p.to_owned());
        }
        Ok(())
    }
    // Adobe Image Resource Blocks: JPEG APP13 e TIFF tag 34377.
    fn photoshop(&mut self, mut b: &[u8]) -> Esito<()> {
        while !b.is_empty() {
            let h = b.get(..7).ok_or_else(|| errore("risorsa Photoshop troncata"))?;
            if &h[..4] != b"8BIM" { return Err(errore("risorsa Photoshop non supportata")); }
            let id = u16::from_be_bytes([h[4], h[5]]);
            let nome = 1 + h[6] as usize;
            b = b.get(6 + nome + nome % 2..).ok_or_else(|| errore("nome risorsa Photoshop troncato"))?;
            let n = u32::from_be_bytes(b.get(..4).ok_or_else(|| errore("lunghezza risorsa Photoshop troncata"))?.try_into().unwrap()) as usize;
            b = &b[4..];
            let v = b.get(..n).ok_or_else(|| errore("risorsa Photoshop troncata"))?;
            b = b.get(n.checked_add(n % 2).ok_or_else(|| errore("risorsa Photoshop troppo grande"))?..).ok_or_else(|| errore("padding Photoshop troncato"))?;
            match id {
                0x0404 => self.iptc(v)?,
                0x0424 => self.xmp(v)?, // XMP Image Resource
                _ => {}
            }
        }
        Ok(())
    }
    fn completa(mut self) -> Esito<(Vec<String>, Vec<String>)> {
        for ramo in &self.gerarchie {
            if ramo.split('|').any(|p| p.trim().is_empty()) {
                return Err(errore("ramo XMP ambiguo"));
            }
            aggiungi(&mut self.soggetti, crate::scrittura::foglia(ramo).to_owned());
        }
        for s in &self.soggetti {
            if !self.gerarchie.iter().any(|r| nfc(crate::scrittura::foglia(r)) == nfc(s)) {
                if s.contains('|') { return Err(errore("parola piatta con separatore gerarchico")); }
                aggiungi(&mut self.gerarchie, s.clone());
            }
        }
        Ok((self.soggetti, self.gerarchie))
    }
}

fn jpeg(mut f: BufReader<File>, p: &mut Parole) -> Esito<()> {
    let mut firma = [0; 2];
    f.read_exact(&mut firma).map_err(errore)?;
    if firma != [0xff, 0xd8] { return Err(errore("firma JPEG non valida")); }
    let mut totale = 0usize;
    let mut visto_xmp = false;
    let mut visto_sof = false;
    for _ in 0..4096 {
        let mut b = [0u8];
        f.read_exact(&mut b).map_err(errore)?;
        if b[0] != 0xff { return Err(errore("marcatore JPEG non valido")); }
        loop {
            f.read_exact(&mut b).map_err(errore)?;
            if b[0] != 0xff { break; }
        }
        let m = b[0];

        if matches!(m, 0x00 | 0xd0..=0xd9 | 0x01) { return Err(errore("JPEG senza intestazione valida")); }
        let mut l = [0; 2];
        f.read_exact(&mut l).map_err(errore)?;
        let n = (u16::from_be_bytes(l) as usize).checked_sub(2).ok_or_else(|| errore("segmento JPEG non valido"))?;
        if matches!(m, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) {
            visto_sof = true;
        }
        if m == 0xda {
            // I metadati standard d'immagine precedono la prima scansione.
            if !visto_sof || n < 6 { return Err(errore("intestazione JPEG incompleta")); }
            let mut intestazione = vec![0; n];
            f.read_exact(&mut intestazione).map_err(errore)?;
            f.read_exact(&mut b).map_err(errore)?;
            return Ok(());
        }
        if m == 0xe1 || m == 0xed {
            totale += n;
            if totale > MAX_META { return Err(errore("metadati JPEG troppo grandi")); }
            let mut v = vec![0; n];
            f.read_exact(&mut v).map_err(errore)?;
            if m == 0xe1 {
                if v.starts_with(b"http://ns.adobe.com/xmp/extension/\0") {
                    return Err(errore("XMP JPEG esteso non supportato"));
                }
                if let Some(x) = v.strip_prefix(b"http://ns.adobe.com/xap/1.0/\0") {
                    if visto_xmp { return Err(errore("XMP JPEG multipli")); }
                    visto_xmp = true;
                    p.xmp(x)?;
                }
            } else {
                let irb = v.strip_prefix(b"Photoshop 3.0\0").ok_or_else(|| errore("APP13 JPEG non supportato"))?;
                p.photoshop(irb)?;
            }
        } else {
            f.seek(SeekFrom::Current(n as i64)).map_err(errore)?;
        }
    }
    Err(errore("troppi segmenti JPEG"))
}

fn tiff_bytes(v: Value, ordine: ByteOrder, long: bool) -> Esito<Vec<u8>> {
    let valori = match v { Value::List(v) => v, v => vec![v] };
    let mut b = Vec::new();
    for v in valori {
        match v {
            Value::Byte(n) => b.push(n),
            Value::Unsigned(n) if long => b.extend_from_slice(&match ordine {
                ByteOrder::LittleEndian => n.to_le_bytes(), ByteOrder::BigEndian => n.to_be_bytes(),
            }),
            _ => return Err(errore("tipo del tag TIFF non supportato")),
        }
        if b.len() > MAX_META { return Err(errore("metadati TIFF troppo grandi")); }
    }
    Ok(b)
}
fn tiff(f: BufReader<File>, p: &mut Parole) -> Esito<()> {
    // Decoder::new usa già Limits::default() (IFD <= 1 MiB) prima
    // di leggere i tag. Manteniamo il limite esplicito anche nelle letture successive.
    let mut limiti = Limits::default();
    limiti.ifd_value_size = MAX_META;
    let mut d = Decoder::new(f).map_err(errore)?.with_limits(limiti);
    if d.more_images() || d.find_tag(Tag::SubIfd).map_err(errore)?.is_some() {
        return Err(errore("TIFF con più IFD immagine non supportato"));
    }
    let ordine = d.byte_order();
    for (tag, long) in [(700, false), (33723, true), (34377, false)] {
        if let Some(v) = d.find_tag(Tag::Unknown(tag)).map_err(errore)? {
            let b = tiff_bytes(v, ordine, long)?;
            match tag {
                700 => p.xmp(&b)?,
                33723 => p.iptc(&b)?,
                34377 => p.photoshop(&b)?,
                _ => unreachable!(),
            }
        }
    }
    Ok(())
}

pub(crate) fn leggi(foto: &Path) -> Esito<(Vec<String>, Vec<String>)> {
    let f = BufReader::new(File::open(foto).map_err(errore)?);
    let mut p = Parole::default();
    match foto.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("jpg" | "jpeg") => jpeg(f, &mut p)?,
        Some("tif" | "tiff") => tiff(f, &mut p)?,
        _ => return Err(errore("formato non supportato: sidecar nuovo non creato")),
    }
    p.completa()
}

#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn xmp_misto_conserva_parole_piatte_non_rappresentate_e_ramificazioni() {
        let x = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
          <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
            <rdf:Description xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:lr="http://ns.adobe.com/lightroom/1.0/">
              <dc:subject><rdf:Bag><rdf:li>Solo flat</rdf:li><rdf:li>Mario</rdf:li><rdf:li>Mario</rdf:li></rdf:Bag></dc:subject>
              <lr:hierarchicalSubject><rdf:Bag><rdf:li>Gente|Mario</rdf:li><rdf:li>Luoghi|Firenze</rdf:li></rdf:Bag></lr:hierarchicalSubject>
            </rdf:Description>
          </rdf:RDF>
        </x:xmpmeta>"#;
        let mut p = Parole::default();
        p.xmp(x.as_bytes()).unwrap();
        let (s, r) = p.completa().unwrap();
        assert_eq!(s, ["Solo flat", "Mario", "Firenze"]);
        assert_eq!(r, ["Gente|Mario", "Luoghi|Firenze", "Solo flat"]);
    }
}
