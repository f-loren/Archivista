//! Sidecar XMP nuovo accanto a una foto JPG/TIFF/HEIC: `foto.jpg.xmp` (SPEC §6, proposta sul nome).
//! Tappa 0: solo creazione. Un sidecar che esiste già non si tocca mai (aggiornarlo è lavoro della tappa 2,
//! come `SidecarXMP.swift` di FotoTag che cambia solo i suoi campi).
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn percorso(foto: &Path) -> PathBuf {
    let mut s = foto.as_os_str().to_owned();
    s.push(".xmp");
    PathBuf::from(s)
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn bag(nome: &str, valori: &[&str]) -> String {
    if valori.is_empty() {
        return String::new();
    }
    let li: String = valori.iter().map(|v| format!("     <rdf:li>{}</rdf:li>\n", xml(v))).collect();
    format!("   <{nome}>\n    <rdf:Bag>\n{li}    </rdf:Bag>\n   </{nome}>\n")
}

pub fn testo(parole: &[&str], gerarchia: &[&str]) -> String {
    let corpo = bag("dc:subject", parole) + &bag("lr:hierarchicalSubject", gerarchia);
    [
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"Archivista\">",
        " <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "  <rdf:Description rdf:about=\"\"",
        "    xmlns:dc=\"http://purl.org/dc/elements/1.1/\"",
        "    xmlns:lr=\"http://ns.adobe.com/lightroom/1.0/\">",
        &format!("{corpo}  </rdf:Description>"),
        " </rdf:RDF>",
        "</x:xmpmeta>\n",
    ]
    .join("\n")
}

/// Caratteri che XML 1.0 non ammette nemmeno come entità: un valore che li contiene renderebbe illeggibile tutto il file.
fn valido(v: &str) -> bool {
    !v.chars().any(|c| (c < ' ' && !matches!(c, '\t' | '\n')) || c == '\u{FFFE}' || c == '\u{FFFF}')
}

/// Crea il sidecar; se ne esiste già uno (di darktable, Lightroom…) si ferma con un errore e non lo tocca.
pub fn crea(foto: &Path, parole: &[&str], gerarchia: &[&str]) -> std::io::Result<PathBuf> {
    use std::io::{Error, ErrorKind};
    if !foto.is_file() {
        return Err(Error::new(ErrorKind::NotFound, format!("{}: la foto non c'è", foto.display())));
    }
    if let Some(v) = parole.iter().chain(gerarchia).find(|v| !valido(v)) {
        return Err(Error::new(ErrorKind::InvalidInput, format!("parola con caratteri non ammessi in XML: {v:?}")));
    }
    let p = percorso(foto);
    // prima un file temporaneo completo, poi un collegamento al nome vero: hard_link fallisce se il sidecar
    // c'è già (anche se compare all'ultimo momento) e il nome vero non esiste mai a metà
    let tmp = PathBuf::from(format!("{}.archivista-{}.tmp", p.display(), std::process::id()));
    let scrivi = || -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(testo(parole, gerarchia).as_bytes())?;
        f.sync_all()?;
        match std::fs::hard_link(&tmp, &p) {
            Err(x) if x.kind() != std::io::ErrorKind::AlreadyExists => {
                // dischi senza collegamenti (exFAT, forse SMB): create_new dà la stessa garanzia di non sovrascrivere
                let mut g = std::fs::OpenOptions::new().write(true).create_new(true).open(&p)?;
                g.write_all(testo(parole, gerarchia).as_bytes())?;
                g.sync_all()
            }
            r => r,
        }
    };
    let esito = scrivi();
    std::fs::remove_file(&tmp).ok(); // il temporaneo va via in ogni caso
    esito.map(|_| p)
}

#[derive(Debug, PartialEq)]
pub enum Scrittura { Creato, Aggiornato, Saltato }

/// Un sidecar è nostro se l'ha scritto Archivista (`x:xmptk="Archivista"`): solo quello si può riscrivere per intero.
pub fn nostro(p: &Path) -> bool {
    std::fs::read_to_string(p).is_ok_and(|t| t.contains("x:xmptk=\"Archivista\""))
}

/// Crea il sidecar se manca, lo riscrive se è nostro, lo salta se è di un altro programma (darktable, Lightroom…).
// shortcut: un sidecar nostro si riscrive per intero, quindi oggi può tenere solo le parole mie;
// quando anche il riconoscimento ci scriverà (D99) serve l'aggiornamento campo per campo della tappa 2.
pub fn scrivi(foto: &Path, parole: &[&str], gerarchia: &[&str]) -> std::io::Result<Scrittura> {
    use std::io::{Error, ErrorKind};
    let p = percorso(foto);
    if !p.exists() {
        return crea(foto, parole, gerarchia).map(|_| Scrittura::Creato);
    }
    if !nostro(&p) {
        return Ok(Scrittura::Saltato);
    }
    if !foto.is_file() {
        return Err(Error::new(ErrorKind::NotFound, format!("{}: la foto non c'è", foto.display())));
    }
    if let Some(v) = parole.iter().chain(gerarchia).find(|v| !valido(v)) {
        return Err(Error::new(ErrorKind::InvalidInput, format!("parola con caratteri non ammessi in XML: {v:?}")));
    }
    let tmp = PathBuf::from(format!("{}.archivista-{}.tmp", p.display(), std::process::id()));
    let esito = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(testo(parole, gerarchia).as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, &p)
    })();
    std::fs::remove_file(&tmp).ok();
    esito.map(|_| Scrittura::Aggiornato)
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn non_sovrascrive_e_scappa_i_caratteri() {
        let dir = std::env::temp_dir().join(format!("archivista-sidecar-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let foto = dir.join("a.jpg");
        std::fs::write(&foto, b"x").unwrap();
        let p = crea(&foto, &["albero", "R&D <1>"], &["Serie|prova"]).unwrap();
        assert_eq!(p, dir.join("a.jpg.xmp"));
        let t = std::fs::read_to_string(&p).unwrap();
        assert!(t.contains("<rdf:li>R&amp;D &lt;1&gt;</rdf:li>") && t.contains("<rdf:li>Serie|prova</rdf:li>"));
        std::fs::write(&p, "di darktable").unwrap();
        assert!(crea(&foto, &["x"], &[]).is_err());
        assert!(crea(&dir.join("manca.jpg"), &["x"], &[]).is_err());
        assert!(crea(&foto, &["a\u{1}"], &[]).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "niente temporanei rimasti");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "di darktable");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn scrivi_riscrive_solo_i_nostri() {
        let dir = std::env::temp_dir().join(format!("archivista-scrivi-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a.jpg"), dir.join("b.jpg"));
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"x").unwrap();
        assert_eq!(scrivi(&a, &["calma"], &["Mie|calma"]).unwrap(), Scrittura::Creato);
        assert_eq!(scrivi(&a, &["calma", "equilibrio"], &["Mie|calma", "Mie|equilibrio"]).unwrap(), Scrittura::Aggiornato);
        assert!(std::fs::read_to_string(percorso(&a)).unwrap().contains("Mie|equilibrio"));
        std::fs::write(percorso(&b), "<x:xmpmeta x:xmptk=\"XMP Core 4.4.0-Exiv2\"/>").unwrap();
        assert_eq!(scrivi(&b, &["calma"], &["Mie|calma"]).unwrap(), Scrittura::Saltato);
        assert!(!std::fs::read_to_string(percorso(&b)).unwrap().contains("calma"));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 4, "niente temporanei rimasti");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
