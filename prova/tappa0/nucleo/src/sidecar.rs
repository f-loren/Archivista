//! Sidecar XMP accanto a una foto: RAW `foto.xmp`, JPG/TIFF/HEIC `foto.jpg.xmp` (SPEC §6).
//! Tappa 0: solo creazione. Un sidecar che esiste già non si tocca mai (aggiornarlo è lavoro della tappa 2,
//! come `SidecarXMP.swift` di FotoTag che cambia solo i suoi campi).
use crate::scrittura::{foglia, usata};
use std::io::Write;
use std::path::{Path, PathBuf};

// L'aggiornamento campo per campo (sidecar già esistenti, anche di altri programmi) sta in `xmp.rs`.
pub use crate::xmp::{aggiorna, leggi_alt, leggi_lista, leggi_testo, modifica, proprietario, unisci, Aggiornamento, Campo, Proprietario, Valore, NS_ARCHIVISTA, NS_DC, NS_LR, NS_XMP};

const RAW: [&str; 18] = ["nef", "nrw", "arw", "srf", "sr2", "cr2", "cr3", "crw", "dng", "raf", "orf", "rw2", "pef", "srw", "x3f", "3fr", "iiq", "rwl"];

/// Sidecar accanto alla foto (SPEC §6, scelta dell'autore 21/12): RAW `DSC_0412.xmp` (D18); JPG, TIFF e HEIC `DSC_0412.jpg.xmp`,
/// perché `DSC_0412.NEF` e `DSC_0412.jpg` nella stessa cartella non devono finire nello stesso sidecar.
pub fn percorso(foto: &Path) -> PathBuf {
    if foto.extension().and_then(|e| e.to_str()).is_some_and(|e| RAW.contains(&e.to_ascii_lowercase().as_str())) {
        return foto.with_extension("xmp");
    }
    let mut s = foto.as_os_str().to_owned();
    s.push(".xmp");
    PathBuf::from(s)
}

pub(crate) fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\r', "&#13;")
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
/// Il ritorno a capo è ammesso: `xml` lo scrive come `&#13;`, così il parser non lo normalizza.
pub(crate) fn valido(v: &str) -> bool {
    !v.chars().any(|c| (c < ' ' && !matches!(c, '\t' | '\n' | '\r')) || c == '\u{FFFE}' || c == '\u{FFFF}')
}

fn controlla_parole(parole: &[&str], gerarchia: &[&str]) -> std::io::Result<()> {
    match parole.iter().chain(gerarchia).find(|v| !valido(v)) {
        Some(v) => Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("parola con caratteri non ammessi in XML: {v:?}"))),
        None => Ok(()),
    }
}

/// Crea il sidecar; se ne esiste già uno (di darktable, Lightroom…) si ferma con un errore e non lo tocca.
/// Non guarda che cosa c'è dentro la foto: da fuori si passa da `scrivi`.
fn crea(foto: &Path, parole: &[&str], gerarchia: &[&str]) -> std::io::Result<PathBuf> {
    use std::io::{Error, ErrorKind};
    if !foto.is_file() {
        return Err(Error::new(ErrorKind::NotFound, format!("{}: la foto non c'è", foto.display())));
    }
    controlla_parole(parole, gerarchia)?;
    let p = percorso(foto);
    // prima un file temporaneo completo, poi un collegamento al nome vero: hard_link fallisce se il sidecar
    // c'è già (anche se compare all'ultimo momento) e il nome vero non esiste mai a metà
    let tmp = crate::xmp::temporaneo(&p);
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
pub enum Scrittura {
    Creato,
    Aggiornato,
    /// Il sidecar dice già le stesse cose, o non c'è niente da scrivere.
    Invariato,
    /// Nessun file toccato; il motivo si legge dopo «le foto…».
    Saltato(&'static str),
}

/// Un sidecar è nostro se l'ha scritto Archivista (`x:xmptk="Archivista"`): solo quello si può riscrivere per intero.
pub fn nostro(p: &Path) -> bool {
    std::fs::read_to_string(p).is_ok_and(|t| e_nostro(&t))
}

pub(crate) fn e_nostro(testo: &str) -> bool {
    testo.contains("x:xmptk=\"Archivista\"")
}

/// Le due liste di parole hanno la sola forma che si sa riscrivere senza perdere niente: un testo, o un Bag di voci semplici.
fn liste_semplici(doc: &roxmltree::Document) -> bool {
    let nudo = |n: &roxmltree::Node| n.attributes().len() == 0;
    let bianco = |n: &roxmltree::Node| n.is_text() && n.text().is_some_and(|t| t.trim().is_empty());
    let solo_testo = |n: &roxmltree::Node| nudo(n) && n.children().all(|c| c.is_text());
    let bag = |b: &roxmltree::Node| {
        b.tag_name().name() == "Bag" && nudo(b) && b.children().all(|v| bianco(&v) || v.tag_name().name() == "li" && solo_testo(&v))
    };
    doc.descendants().filter(|n| n.has_tag_name((NS_DC, "subject")) || n.has_tag_name((NS_LR, "hierarchicalSubject"))).all(|l| {
        solo_testo(&l) || nudo(&l) && l.children().filter(|c| c.is_element()).count() == 1 && l.children().all(|c| bianco(&c) || bag(&c))
    })
}

const DI_ALTRO_PROGRAMMA: &str = "hanno già un sidecar di un altro programma";

/// Perché accanto a questa foto non si scrive, se c'è un motivo: vale per le parole mie e per quelle dell'Analisi.
pub fn motivo_per_saltare(foto: &Path) -> std::io::Result<Option<&'static str>> {
    if proprietario(&percorso(foto)) == Proprietario::DiAltri {
        return Ok(Some(DI_ALTRO_PROGRAMMA));
    }
    crate::incorporati::motivo_per_saltare(foto)
}

/// Scrive le parole mie (`Mie|parola`) accanto alla foto: crea il sidecar se manca, aggiorna il nostro, salta quello di un
/// altro programma. In un sidecar nostro si toccano solo i rami `Mie|` e le loro parole; il resto rimane com'è.
/// Si salta, dicendo il motivo, ogni volta che scrivendo qualcosa andrebbe perso o nascosto, anche dentro la foto.
pub fn scrivi(foto: &Path, parole: &[&str], gerarchia: &[&str]) -> std::io::Result<Scrittura> {
    let p = percorso(foto);
    if let Some(motivo) = motivo_per_saltare(foto)? {
        return Ok(Scrittura::Saltato(motivo));
    }
    if !p.exists() {
        return crea(foto, parole, gerarchia).map(|_| Scrittura::Creato);
    }
    let (attuale, visto) = crate::xmp::leggi_sidecar(&p)?;
    if !e_nostro(&attuale) {
        return Ok(Scrittura::Saltato(DI_ALTRO_PROGRAMMA)); // arrivato dopo il primo controllo
    }
    let Ok(doc) = roxmltree::Document::parse(&attuale) else {
        // nostro ma troncato (la strada senza collegamenti fisici non è atomica: disco pieno, scheda estratta): si finisce di
        // scrivere solo se ciò che c'è è l'inizio di ciò che scriveremmo adesso, se no potrebbe contenere altro
        let intero = testo(parole, gerarchia);
        if !intero.starts_with(&attuale) {
            return Ok(Scrittura::Saltato("hanno un sidecar rovinato, che non so riparare senza perdere qualcosa"));
        }
        controlla_parole(parole, gerarchia)?;
        crate::xmp::sostituisci(&p, &intero, &visto)?;
        return Ok(Scrittura::Aggiornato);
    };
    let errore = |m| std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{}: {m}", p.display()));
    const DI_ALTRI: Scrittura = Scrittura::Saltato("hanno un sidecar con parole di altri che non so conservare");
    if !liste_semplici(&doc) {
        return Ok(DI_ALTRI);
    }
    let (sogg, fam) = (leggi_lista(&attuale, NS_DC, "subject").map_err(errore)?, leggi_lista(&attuale, NS_LR, "hierarchicalSubject").map_err(errore)?);
    // darktable, se c'è la gerarchia, ignora `dc:subject`: creandola, le parole che stanno solo lì gli sparirebbero
    if fam.is_empty() && !sogg.is_empty() && !gerarchia.is_empty() {
        return Ok(DI_ALTRI);
    }
    let (mie, altre): (Vec<String>, Vec<String>) = fam.iter().cloned().partition(|r| r.starts_with("Mie|"));
    // le parole di un ramo altrui servono tutte, anche quelle a metà («Luoghi|Italia|Firenze»); di un ramo messo
    // dall'Analisi serve solo l'ultima, l'unica che ha scritto in `dc:subject`
    // shortcut: se la parola mia c'era prima dell'Analisi il suo ramo non è in `messe`, e un pezzo a metà («natura») può restare
    // in `dc:subject` dopo il no; da rivedere se qualcuno legge quel campo. `trovate` non va bene: comprende rami messi a mano
    let messe = leggi_lista(&attuale, NS_ARCHIVISTA, "messe").map_err(errore)?;
    let pezzi: Vec<&str> = altre.iter().flat_map(|r| if messe.contains(r) { vec![foglia(r)] } else { r.split('|').collect() }).collect();
    // shortcut: una parola solo in `dc:subject` e uguale a una mia non si distingue da quella mia; va via con lei
    let mie_p: Vec<String> = mie.iter().map(|r| foglia(r).to_string()).filter(|x| !usata(x, pezzi.iter().copied(), &sogg)).collect();
    let nuove = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let nuovo = modifica(&attuale, &[
        Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(unisci(&sogg, &mie_p, &nuove(parole)))) },
        Campo { ns: NS_LR, prefisso: "lr", nome: "hierarchicalSubject", valore: Some(Valore::Bag(unisci(&fam, &mie, &nuove(gerarchia)))) },
    ])
    .map_err(errore)?;
    if nuovo != attuale {
        crate::xmp::sostituisci(&p, &nuovo, &visto)?;
    }
    Ok(Scrittura::Aggiornato)
}

/// Aggiunge rami di dati certi (non parole riconosciute) al sidecar accanto alla foto, ognuno anche come parola semplice (D145);
/// ciò che c'è già resta. `Some`: il motivo per cui la foto si salta.
/// Un RAW si scrive senza guardare dentro: `incorporati` non lo legge, e il suo sidecar è il posto previsto da SPEC §6.
/// Non un DNG: Lightroom ci scrive dentro parole e stelle, e il sidecar potrebbe nasconderle (D163).
pub fn scrivi_rami(foto: &Path, rami: &[String]) -> std::io::Result<Option<&'static str>> {
    let motivo = if !crate::importa::e_raw(foto) || crate::importa::estensione(foto) == "dng" {
        motivo_per_saltare(foto)?
    } else {
        (proprietario(&percorso(foto)) == Proprietario::DiAltri).then_some(DI_ALTRO_PROGRAMMA)
    };
    if motivo.is_some() {
        return Ok(motivo);
    }
    let parole: Vec<String> = rami.iter().map(|r| foglia(r).to_string()).collect();
    crate::xmp::aggiorna_con(foto, |t| {
        Ok(vec![
            Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(unisci(&leggi_lista(t, NS_DC, "subject")?, &[], &parole))) },
            Campo { ns: NS_LR, prefisso: "lr", nome: "hierarchicalSubject", valore: Some(Valore::Bag(unisci(&leggi_lista(t, NS_LR, "hierarchicalSubject")?, &[], rami))) },
        ])
    })?;
    Ok(None)
}

#[cfg(test)]
mod test {
    use super::*;

    /// La foto più piccola in cui si vede che non ci sono metadati.
    const FOTO: &[u8] = b"\xff\xd8\xff\xda\0\x02";

    #[test]
    fn nome_del_sidecar_raw_e_non_raw() {
        assert_eq!(percorso(Path::new("/a/DSC_0412.NEF")), Path::new("/a/DSC_0412.xmp"));
        assert_eq!(percorso(Path::new("/a/DSC_0412.dng")), Path::new("/a/DSC_0412.xmp"));
        assert_eq!(percorso(Path::new("/a/DSC_0412.jpg")), Path::new("/a/DSC_0412.jpg.xmp"));
        assert_eq!(percorso(Path::new("/a/DSC_0412.tif")), Path::new("/a/DSC_0412.tif.xmp"));
    }

    #[test]
    fn non_sovrascrive_e_scappa_i_caratteri() {
        let dir = std::env::temp_dir().join(format!("archivista-sidecar-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let foto = dir.join("a.jpg");
        std::fs::write(&foto, FOTO).unwrap();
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
        std::fs::write(&a, FOTO).unwrap();
        std::fs::write(&b, FOTO).unwrap();
        assert_eq!(scrivi(&a, &["calma"], &["Mie|calma"]).unwrap(), Scrittura::Creato);
        assert_eq!(scrivi(&a, &["calma", "equilibrio"], &["Mie|calma", "Mie|equilibrio"]).unwrap(), Scrittura::Aggiornato);
        assert!(std::fs::read_to_string(percorso(&a)).unwrap().contains("Mie|equilibrio"));
        std::fs::write(percorso(&b), "<x:xmpmeta x:xmptk=\"XMP Core 4.4.0-Exiv2\"/>").unwrap();
        assert!(matches!(scrivi(&b, &["calma"], &["Mie|calma"]).unwrap(), Scrittura::Saltato(_)));
        assert!(!std::fs::read_to_string(percorso(&b)).unwrap().contains("calma"));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 4, "niente temporanei rimasti");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn rifiutate_nota_voto() -> Vec<Campo<'static>> {
        vec![
            Campo { ns: NS_ARCHIVISTA, prefisso: "archivista", nome: "rifiutate", valore: Some(Valore::Bag(vec!["gatto".into()])) },
            Campo { ns: NS_ARCHIVISTA, prefisso: "archivista", nome: "nota", valore: Some(Valore::Testo("perche' l'ho scelta".into())) },
            Campo { ns: NS_XMP, prefisso: "xmp", nome: "Rating", valore: Some(Valore::Testo("4".into())) },
        ]
    }

    #[test]
    fn scrivi_tiene_i_campi_che_non_conosce() {
        let dir = std::env::temp_dir().join(format!("archivista-scrivi-campi-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.jpg");
        std::fs::write(&a, FOTO).unwrap();
        // il sidecar nasce da `aggiorna` (porta lo stesso x:xmptk) e ha campi che `scrivi` non conosce
        assert_eq!(aggiorna(&a, &rifiutate_nota_voto()).unwrap(), crate::xmp::Aggiornamento::Creato);
        assert!(nostro(&percorso(&a)));
        assert_eq!(scrivi(&a, &["calma"], &["Mie|calma"]).unwrap(), Scrittura::Aggiornato);
        let t = std::fs::read_to_string(percorso(&a)).unwrap();
        assert_eq!(leggi_lista(&t, NS_DC, "subject").unwrap(), ["calma"]);
        assert_eq!(leggi_lista(&t, NS_LR, "hierarchicalSubject").unwrap(), ["Mie|calma"]);
        assert_eq!(leggi_lista(&t, NS_ARCHIVISTA, "rifiutate").unwrap(), ["gatto"]);
        assert_eq!(leggi_testo(&t, NS_ARCHIVISTA, "nota").unwrap().as_deref(), Some("perche' l'ho scelta"));
        assert_eq!(leggi_testo(&t, NS_XMP, "Rating").unwrap().as_deref(), Some("4"));
        // niente parole: i due campi se ne vanno, gli altri restano
        assert_eq!(scrivi(&a, &[], &[]).unwrap(), Scrittura::Aggiornato);
        let t = std::fs::read_to_string(percorso(&a)).unwrap();
        assert!(leggi_lista(&t, NS_DC, "subject").unwrap().is_empty() && leggi_lista(&t, NS_ARCHIVISTA, "rifiutate").unwrap() == ["gatto"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn scrivi_tiene_i_permessi_e_rispetta_la_sola_lettura() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("archivista-scrivi-perm-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.jpg");
        std::fs::write(&a, FOTO).unwrap();
        scrivi(&a, &["calma"], &[]).unwrap();
        let p = percorso(&a);
        let modo = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(scrivi(&a, &["calma", "equilibrio"], &[]).unwrap(), Scrittura::Aggiornato);
        assert_eq!(modo(&p), 0o600, "permessi persi");
        // protetto dall'utente: non si sostituisce
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o444)).unwrap();
        let prima = std::fs::read_to_string(&p).unwrap();
        assert_eq!(scrivi(&a, &["altro"], &[]).unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), prima);
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "niente temporanei rimasti");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn scrivi_ripara_un_sidecar_nostro_troncato() {
        let dir = std::env::temp_dir().join(format!("archivista-scrivi-troncato-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.jpg");
        std::fs::write(&a, FOTO).unwrap();
        let intero = testo(&["uno"], &[]);
        // interrotto a metà (scheda estratta, disco pieno) dalla strada senza collegamenti fisici
        let mozzo = &intero[..intero.find("x:xmptk=\"Archivista\"").unwrap() + 21 + 40];
        std::fs::write(percorso(&a), mozzo).unwrap();
        assert!(nostro(&percorso(&a)));
        assert_eq!(scrivi(&a, &["uno", "due"], &["Mie|uno"]).unwrap(), Scrittura::Aggiornato);
        let t = std::fs::read_to_string(percorso(&a)).unwrap();
        assert_eq!(leggi_lista(&t, NS_DC, "subject").unwrap(), ["uno", "due"]);
        assert_eq!(leggi_lista(&t, NS_LR, "hierarchicalSubject").unwrap(), ["Mie|uno"]);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "niente temporanei rimasti");
        // un sidecar nostro ma che non è XMP per un altro motivo (non UTF-8) non si tocca
        std::fs::write(percorso(&a), b"x:xmptk=\"Archivista\" \xff").unwrap();
        assert!(matches!(scrivi(&a, &["uno"], &[]).unwrap(), Scrittura::Saltato(_)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn sidecar_bloccato_nel_finder_non_lascia_avanzi() {
        use std::process::Command;
        struct Sblocca(PathBuf); // lo sblocco avviene anche se un assert fallisce
        impl Drop for Sblocca {
            fn drop(&mut self) {
                Command::new("chflags").arg("nouchg").arg(&self.0).status().ok();
            }
        }
        let dir = std::env::temp_dir().join(format!("archivista-scrivi-uchg-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.jpg");
        std::fs::write(&a, FOTO).unwrap();
        scrivi(&a, &["uno"], &[]).unwrap();
        let p = percorso(&a);
        assert!(Command::new("chflags").arg("uchg").arg(&p).status().unwrap().success());
        let _sblocca = Sblocca(p.clone());
        let prima = std::fs::read_to_string(&p).unwrap();
        assert_eq!(scrivi(&a, &["uno", "due"], &[]).unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), prima);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "nessun temporaneo bloccato rimasto");
        drop(_sblocca);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn nome_lungo_e_ritorno_a_capo() {
        let dir = std::env::temp_dir().join(format!("archivista-scrivi-lungo-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        // sidecar di 254 byte: legale (limite 255), il temporaneo non deve allungare il nome
        let a = dir.join(format!("{}.jpg", "a".repeat(246)));
        std::fs::write(&a, FOTO).unwrap();
        crea(&a, &["uno"], &[]).unwrap();
        assert_eq!(scrivi(&a, &["uno", "due"], &[]).unwrap(), Scrittura::Aggiornato);
        // un a capo dentro una parola fa il giro del file
        let b = dir.join("b.jpg");
        std::fs::write(&b, FOTO).unwrap();
        crea(&b, &["riga1\rriga2"], &[]).unwrap();
        let t = std::fs::read_to_string(percorso(&b)).unwrap();
        assert_eq!(leggi_lista(&t, NS_DC, "subject").unwrap(), ["riga1\rriga2"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
