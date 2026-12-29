//! «Scrivi» accanto a foto che hanno già metadati dentro: un sidecar nuovo li nasconderebbe ai programmi che lo leggono
//! (visto con darktable 5.6.2), quindi la foto si salta e non nasce nessun file. Foto finte costruite qui, byte per byte.
use nucleo::sidecar::{leggi_lista, percorso, scrivi, NS_DC, NS_LR};
use std::path::{Path, PathBuf};

struct Cartella(PathBuf);
impl Cartella {
    fn nuova(nome: &str) -> Self {
        let d = std::env::temp_dir().join(format!("archivista-incorporati-{nome}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        Cartella(d)
    }
    fn foto(&self, nome: &str, byte: &[u8]) -> PathBuf {
        let p = self.0.join(nome);
        std::fs::write(&p, byte).unwrap();
        p
    }
}
impl Drop for Cartella {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn jpeg(segmenti: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let mut v = vec![0xff, 0xd8];
    for (m, d) in segmenti {
        v.extend([0xff, *m]);
        v.extend((d.len() as u16 + 2).to_be_bytes());
        v.extend(d);
    }
    v.extend(b"\xff\xda\0\x02pixel\xff\xd9");
    v
}

/// Un TIFF (o il blocco EXIF di un JPEG) con le voci date: (tag, tipo, valore). `esif` va in un IFD EXIF a parte.
fn tiff(le: bool, voci: &[(u16, u16, &[u8])], esif: &[(u16, u16, &[u8])], pagine: usize) -> Vec<u8> {
    let c2 = |n: u16| if le { n.to_le_bytes() } else { n.to_be_bytes() };
    let c4 = |n: u32| if le { n.to_le_bytes() } else { n.to_be_bytes() };
    let mut v = if le { b"II*\0".to_vec() } else { b"MM\0*".to_vec() };
    v.extend(c4(8));
    let ifd = |v: &mut Vec<u8>, voci: &[(u16, u16, &[u8])], figlio: bool, altro: bool| {
        let fine = v.len() + 2 + 12 * (voci.len() + figlio as usize) + 4;
        let (mut righe, mut dati) = (vec![], vec![]);
        for (t, tipo, d) in voci {
            let n = d.len() / if *tipo == 4 { 4 } else if *tipo == 3 { 2 } else { 1 };
            righe.extend([&c2(*t)[..], &c2(*tipo), &c4(n as u32)].concat());
            if d.len() <= 4 {
                righe.extend(d.iter().copied().chain([0; 4]).take(4));
            } else {
                righe.extend(c4((fine + dati.len()) as u32));
                dati.extend(*d);
                dati.resize(dati.len().next_multiple_of(2), 0);
            }
        }
        if figlio {
            righe.extend([&c2(34665)[..], &c2(4), &c4(1), &c4((fine + dati.len()) as u32)].concat());
        }
        v.extend(c2((voci.len() + figlio as usize) as u16));
        v.extend(righe);
        v.extend(c4(if altro { (fine + dati.len()) as u32 } else { 0 }));
        v.extend(dati);
    };
    if !esif.is_empty() {
        ifd(&mut v, voci, true, false);
        ifd(&mut v, esif, false, false);
        return v;
    }
    for i in 0..pagine {
        ifd(&mut v, voci, false, i + 1 < pagine);
    }
    v
}

fn xmp(corpo: &str) -> Vec<u8> {
    format!(
        r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?><x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:lr="http://ns.adobe.com/lightroom/1.0/" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:darktable="http://darktable.sf.net/" xmlns:ignoto="https://esempio.invalid/" {corpo}</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end="w"?>"#
    )
    .into_bytes()
}
fn iptc(serie: u8, campo: u8, v: &[u8]) -> Vec<u8> {
    [&[0x1c, serie, campo][..], &(v.len() as u16).to_be_bytes(), v].concat()
}
fn risorsa(id: u16, d: &[u8]) -> Vec<u8> {
    let mut v = [b"8BIM", &id.to_be_bytes()[..], &[0, 0], &(d.len() as u32).to_be_bytes(), d].concat();
    v.resize(v.len().next_multiple_of(2), 0);
    v
}
fn app1(x: &[u8]) -> (u8, Vec<u8>) {
    (0xe1, [b"http://ns.adobe.com/xap/1.0/\0", x].concat())
}
fn app13(x: &[u8]) -> (u8, Vec<u8>) {
    (0xed, [b"Photoshop 3.0\0", x].concat())
}
fn esif(t: Vec<u8>) -> (u8, Vec<u8>) {
    (0xe1, [b"Exif\0\0".to_vec(), t].concat())
}

fn calma(foto: &Path) -> String {
    format!("{:?}", scrivi(foto, &["calma"], &["Mie|calma"]).unwrap())
}
fn si_salta(d: &Cartella, nome: &str, byte: &[u8]) {
    let foto = d.foto(nome, byte);
    for giro in 1..=2 {
        let esito = calma(&foto);
        assert!(esito.starts_with("Saltato"), "{nome}, giro {giro}: {esito}");
        assert!(!percorso(&foto).exists(), "{nome}: è nato un sidecar");
        assert_eq!(std::fs::read(&foto).unwrap(), byte, "{nome}: foto cambiata");
    }
}
fn si_scrive(d: &Cartella, nome: &str, byte: &[u8]) {
    let foto = d.foto(nome, byte);
    assert_eq!(calma(&foto), "Creato", "{nome}");
    let t = std::fs::read_to_string(percorso(&foto)).unwrap();
    assert_eq!(leggi_lista(&t, NS_DC, "subject").unwrap(), ["calma"]);
    assert_eq!(leggi_lista(&t, NS_LR, "hierarchicalSubject").unwrap(), ["Mie|calma"]);
    calma(&foto);
    assert_eq!(std::fs::read_to_string(percorso(&foto)).unwrap(), t, "{nome}: il secondo giro cambia il sidecar");
    assert_eq!(std::fs::read(&foto).unwrap(), byte, "{nome}: foto cambiata");
}

#[test]
fn xmp_con_dati_si_salta() {
    let d = Cartella::nuova("xmp");
    let casi = [
        ("parole", r#"><dc:subject><rdf:Bag><rdf:li>Firenze</rdf:li></rdf:Bag></dc:subject>"#),
        ("gerarchia", r#"><lr:hierarchicalSubject><rdf:Bag><rdf:li>Viaggi|Italia|Firenze</rdf:li></rdf:Bag></lr:hierarchicalSubject>"#),
        ("titolo", r#"><dc:title><rdf:Alt><rdf:li xml:lang="x-default">T</rdf:li></rdf:Alt></dc:title>"#),
        ("autore", r#"><dc:creator><rdf:Seq><rdf:li>A</rdf:li></rdf:Seq></dc:creator>"#),
        ("descrizione", r#"><dc:description><rdf:Alt><rdf:li xml:lang="x-default">D</rdf:li></rdf:Alt></dc:description>"#),
        ("diritti", r#"><dc:rights><rdf:Alt><rdf:li xml:lang="x-default">C</rdf:li></rdf:Alt></dc:rights>"#),
        ("stelle", r#" xmp:Rating="4">"#),
        ("colore", r#"><xmp:Label>Red</xmp:Label>"#),
        ("storia", r#" darktable:history_end="2"><darktable:history><rdf:Seq><rdf:li darktable:num="0"/></rdf:Seq></darktable:history>"#),
        ("sconosciuta", r#" ignoto:cosa="x">"#),
        ("posizione", r#" xmlns:exif="http://ns.adobe.com/exif/1.0/" exif:GPSLatitude="45,26.0N">"#),
        ("fotografo", r#" xmlns:exifEX="http://cipa.jp/exif/1.0/" exifEX:Photographer="Mario">"#),
    ];
    for (nome, corpo) in casi {
        let x = xmp(corpo);
        si_salta(&d, &format!("{nome}.jpg"), &jpeg(&[app1(&x)]));
        si_salta(&d, &format!("{nome}.tif"), &tiff(true, &[(700, 1, &x)], &[], 1));
        si_salta(&d, &format!("{nome}-photoshop.jpg"), &jpeg(&[app13(&risorsa(0x0424, &x))]));
    }
}

#[test]
fn iptc_con_dati_si_salta() {
    let d = Cartella::nuova("iptc");
    for (nome, campo) in [("titolo", 5), ("parole", 25), ("autore", 80), ("diritti", 116), ("descrizione", 120), ("citta", 90)] {
        // «Città» in Latin-1, senza dichiarazione: per saltare non serve decodificarla
        let i = [iptc(2, 0, &[0, 2]), iptc(2, campo, b"Citt\xe0")].concat();
        si_salta(&d, &format!("{nome}.jpg"), &jpeg(&[app13(&risorsa(0x0404, &i))]));
        si_salta(&d, &format!("{nome}.tif"), &tiff(true, &[(34377, 1, &risorsa(0x0404, &i))], &[], 1));
        let mut lunghi = i.clone();
        lunghi.resize(i.len().next_multiple_of(4), 0);
        si_salta(&d, &format!("{nome}-be.tif"), &tiff(false, &[(33723, 4, &lunghi)], &[], 1));
    }
    // la risorsa IPTC comincia nel secondo segmento Photoshop
    let tutto = [risorsa(0x040c, &[0; 60_000]), risorsa(0x0404, &iptc(2, 25, b"Firenze"))].concat();
    si_salta(&d, "due-segmenti.jpg", &jpeg(&[app13(&tutto[..50_000]), app13(&tutto[50_000..])]));
}

#[test]
fn exif_con_dati_si_salta() {
    let d = Cartella::nuova("exif");
    let casi: [(&str, u16, u16, &[u8]); 5] =
        [("descrizione", 270, 2, b"Una gita\0"), ("autore", 315, 2, b"Io\0"), ("diritti", 33432, 2, b"(c) Io\0"), ("stelle", 18246, 3, &[4, 4]), ("parole-windows", 40094, 1, b"m\0a\0r\0e\0\0\0")];
    for (nome, tag, tipo, v) in casi {
        for le in [true, false] {
            let t = tiff(le, &[(271, 2, b"Nikon\0"), (tag, tipo, v)], &[], 1);
            si_salta(&d, &format!("{nome}-{le}.tif"), &t);
            si_salta(&d, &format!("{nome}-{le}.jpg"), &jpeg(&[esif(t)]));
        }
    }
    let commento = tiff(true, &[(271, 2, b"Nikon\0")], &[(37510, 7, b"ASCII\0\0\0ciao")], 1);
    si_salta(&d, "commento.tif", &commento);
    si_salta(&d, "commento.jpg", &jpeg(&[esif(commento)]));
    for (nome, tag, v) in [("proprietario", 42032, &b"Mario Rossi\0"[..]), ("titolo-exif3", 42038, b"Una gita\0"), ("fotografo", 42039, b"Mario\0"), ("testo-ignoto", 65000, b"boh, chissa'\0")] {
        si_salta(&d, &format!("{nome}.jpg"), &jpeg(&[esif(tiff(true, &[(271, 2, b"Nikon\0")], &[(tag, 2, v)], 1))]));
    }
    for corto in [&b"Vacanze"[..], b"Vacanza!", b"Vacanze al mare"] {
        si_salta(&d, "commento-senza-codifica.jpg", &jpeg(&[esif(tiff(true, &[(271, 2, b"Nikon\0")], &[(37510, 7, corto)], 1))]));
    }
    // il nome del proprietario sta nelle note Canon, che non leggiamo
    si_salta(&d, "canon.jpg", &jpeg(&[esif(tiff(true, &[(271, 2, b"Canon\0")], &[(37500, 7, b"note del produttore")], 1))]));
}

#[test]
fn metadati_illeggibili_o_formato_sconosciuto_si_salta() {
    let d = Cartella::nuova("illeggibili");
    si_salta(&d, "non-jpeg.jpg", b"x");
    si_salta(&d, "mozzo.jpg", &jpeg(&[app1(&xmp(">"))])[..200]);
    si_salta(&d, "xml-rotto.jpg", &jpeg(&[app1(b"<x:xmpmeta")]));
    si_salta(&d, "xmp-esteso.jpg", &jpeg(&[(0xe1, b"http://ns.adobe.com/xmp/extension/\0abc".to_vec())]));
    si_salta(&d, "app1-ignoto.jpg", &jpeg(&[(0xe1, b"altro\0abc".to_vec())]));
    si_salta(&d, "app13-ignoto.jpg", &jpeg(&[(0xed, b"altro\0abc".to_vec())]));
    si_salta(&d, "iptc-rotto.jpg", &jpeg(&[app13(&risorsa(0x0404, b"\x1c\x02"))]));
    si_salta(&d, "bigtiff.tif", b"II+\0\x08\0\0\0\x10\0\0\0\0\0\0\0");
    let mut giro = tiff(true, &[(271, 2, b"Nikon\0")], &[], 1);
    giro[22..26].copy_from_slice(&8u32.to_le_bytes()); // l'IFD dopo è lui stesso
    si_salta(&d, "ciclo.tif", &giro);
    // mille voci che puntano agli stessi 3 MB: si smette di leggere, non si riempie la memoria
    let voce = [330u16.to_le_bytes(), 4u16.to_le_bytes()].concat();
    let mut ripetuto = [&b"II*\0\x08\0\0\0"[..], &1000u16.to_le_bytes()].concat();
    for _ in 0..1000 {
        ripetuto.extend([&voce[..], &750_000u32.to_le_bytes(), &12_014u32.to_le_bytes()].concat());
    }
    ripetuto.resize(12_014 + 3_000_000, 0);
    si_salta(&d, "ripetuto.tif", &ripetuto);
    let tanti: String = (0..30_000).map(|i| format!(" ignoto:a{i}=\"\"")).collect();
    si_salta(&d, "xmp-enorme.tif", &tiff(true, &[(700, 1, &xmp(&format!("{tanti}>")))], &[], 1));
    si_salta(&d, "formato.png", b"\x89PNG\r\n\x1a\n");
    si_salta(&d, "formato.heic", b"\0\0\0\x18ftypheic");
}

#[test]
fn senza_dati_da_nascondere_si_scrive() {
    let d = Cartella::nuova("positivi");
    let tecnici = xmp(r#" xmp:CreatorTool="scanner" xmp:CreateDate="2026-12-01T10:00:00">"#);
    let i = [iptc(1, 90, b"\x1b%G"), iptc(2, 0, &[0, 2]), iptc(2, 55, b"20261201"), iptc(2, 120, b"")].concat();
    let e = |le| tiff(le, &[(270, 2, b"          \0"), (271, 2, b"Nikon\0"), (315, 2, b"\0")], &[(37510, 7, b"ASCII\0\0\0   \0")], 1);
    si_scrive(&d, "nuda.jpg", &jpeg(&[]));
    si_scrive(&d, "NUDA.JPEG", &jpeg(&[(0xe0, b"JFIF\0\x01\x01".to_vec()), (0xe2, b"ICC_PROFILE\0".to_vec()), (0xed, b"Adobe_CM\0\x01".to_vec())]));
    si_scrive(&d, "tecnici.jpg", &jpeg(&[esif(e(true)), app1(&tecnici), app13(&risorsa(0x0404, &i))]));
    si_scrive(&d, "tecnici.tif", &e(true));
    si_scrive(&d, "obiettivo.jpg", &jpeg(&[esif(tiff(true, &[(272, 2, b"Z 6\0")], &[(42036, 2, b"NIKKOR Z 40mm\0"), (42037, 2, b"20012345\0")], 1))]));
    si_scrive(&d, "tecnici-be.TIFF", &e(false));
    si_scrive(&d, "xmp.tif", &tiff(true, &[(700, 1, &tecnici)], &[], 1));
    si_scrive(&d, "tre-pagine.tif", &tiff(true, &[(271, 2, b"Nikon\0")], &[], 3));
    let due = risorsa(0x040c, &[0; 60_000]);
    si_scrive(&d, "due-segmenti.jpg", &jpeg(&[app13(&due[..50_000]), app13(&due[50_000..])]));
}

/// Un sidecar che c'è già: di altri, nostro ma con dati nascosti nella foto, nostro con aggiunte di altri, `.photo-edit`.
#[test]
fn i_file_accanto_restano() {
    let d = Cartella::nuova("accanto");
    let nuda = jpeg(&[]);
    let foto = d.foto("altri.jpg", &nuda);
    let altrui = String::from_utf8(xmp(r#" xmp:Rating="4">"#)).unwrap();
    std::fs::write(percorso(&foto), &altrui).unwrap();
    let edit = d.foto("altri.photo-edit", b"di un altro programma");
    assert!(calma(&foto).starts_with("Saltato"));
    assert_eq!(std::fs::read_to_string(percorso(&foto)).unwrap(), altrui);
    assert_eq!(std::fs::read(edit).unwrap(), b"di un altro programma");

    // nato con la versione 0.0.2 accanto a una foto con le stelle dentro: non si tocca più
    let foto = d.foto("vecchio.jpg", &nuda);
    calma(&foto);
    let prima = std::fs::read_to_string(percorso(&foto)).unwrap();
    std::fs::write(&foto, jpeg(&[app1(&xmp(r#" xmp:Rating="4">"#))])).unwrap();
    assert!(format!("{:?}", scrivi(&foto, &["altra"], &["Mie|altra"]).unwrap()).starts_with("Saltato"));
    assert_eq!(std::fs::read_to_string(percorso(&foto)).unwrap(), prima);
}

fn nostro(corpo: &str) -> String {
    format!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"Archivista\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:lr=\"http://ns.adobe.com/lightroom/1.0/\" xmlns:ignoto=\"https://esempio.invalid/\" ignoto:cosa=\"resta\">{corpo}</rdf:Description></rdf:RDF></x:xmpmeta>"
    )
}
fn liste(sogg: &str, fam: &str) -> String {
    let b = |n: &str, l: &str| format!("<{n}><rdf:Bag>{}</rdf:Bag></{n}>", l.split(',').filter(|v| !v.is_empty()).map(|v| format!("<rdf:li>{v}</rdf:li>")).collect::<String>());
    nostro(&(b("dc:subject", sogg) + &b("lr:hierarchicalSubject", fam)))
}

#[test]
fn nel_sidecar_nostro_le_parole_di_altri_restano() {
    let d = Cartella::nuova("parole-altrui");
    let foto = d.foto("a.jpg", &jpeg(&[]));
    let p = percorso(&foto);
    let leggi = || {
        let t = std::fs::read_to_string(&p).unwrap();
        assert!(t.contains("ignoto:cosa=\"resta\""));
        (leggi_lista(&t, NS_DC, "subject").unwrap(), leggi_lista(&t, NS_LR, "hierarchicalSubject").unwrap())
    };
    std::fs::write(&p, liste("Mario,vecchia,blu", "Gente|Mario,Mie|vecchia,Mie|blu,Colore|blu")).unwrap();
    calma(&foto);
    let atteso = |s: &[&str], f: &[&str]| (s.iter().map(|x| x.to_string()).collect::<Vec<_>>(), f.iter().map(|x| x.to_string()).collect::<Vec<_>>());
    assert_eq!(leggi(), atteso(&["Mario", "blu", "calma"], &["Gente|Mario", "Colore|blu", "Mie|calma"]));
    scrivi(&foto, &[], &[]).unwrap();
    assert_eq!(leggi(), atteso(&["Mario", "blu"], &["Gente|Mario", "Colore|blu"]));

    // «Italia» serve anche al ramo di un altro, e «città» è la stessa parola con l'accento scomposto
    std::fs::write(&p, liste("Luoghi,Italia,Firenze,citta\u{300}", "Luoghi|Italia|Firenze,Luoghi|citta\u{300},Mie|Italia,Mie|città")).unwrap();
    scrivi(&foto, &[], &[]).unwrap();
    assert_eq!(leggi(), atteso(&["Luoghi", "Italia", "Firenze", "citta\u{300}"], &["Luoghi|Italia|Firenze", "Luoghi|citta\u{300}"]));

    // creando la gerarchia, darktable non leggerebbe più le parole che stanno solo in dc:subject; e una voce
    // strutturata non si sa riscrivere: in tutti e due i casi il file resta com'è
    for t in [liste("Mario", ""), nostro(r#"<dc:subject><rdf:Bag><rdf:li rdf:parseType="Resource"><rdf:value>x</rdf:value></rdf:li></rdf:Bag></dc:subject>"#),
        nostro("<dc:subject><rdf:li>Mario</rdf:li></dc:subject>"),
        nostro("<dc:subject><rdf:Bag><rdf:li>calma</rdf:li></rdf:Bag><rdf:Bag><rdf:li>Mario</rdf:li></rdf:Bag></dc:subject>"),
        nostro("<dc:subject><rdf:Seq><rdf:li>Mario</rdf:li></rdf:Seq></dc:subject><lr:hierarchicalSubject>Mario</lr:hierarchicalSubject>")] {
        std::fs::write(&p, &t).unwrap();
        assert!(calma(&foto).starts_with("Saltato"), "{t}");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), t);
    }
    // scritto da noi, poi una parola aggiunta a mano con una «&» che rovina l'XML: non si ricostruisce
    std::fs::remove_file(&p).unwrap();
    calma(&foto);
    let rotto = std::fs::read_to_string(&p).unwrap().replacen("    </rdf:Bag>", "     <rdf:li>Mario & Anna</rdf:li>\n    </rdf:Bag>", 1);
    std::fs::write(&p, &rotto).unwrap();
    assert!(calma(&foto).starts_with("Saltato"));
    assert_eq!(std::fs::read_to_string(&p).unwrap(), rotto);
    // rovinato e con dentro qualcosa che non abbiamo messo noi
    let rotto = liste("Mario", "Gente|Mario").replace("</rdf:RDF></x:xmpmeta>", "");
    std::fs::write(&p, &rotto).unwrap();
    assert!(calma(&foto).starts_with("Saltato"));
    assert_eq!(std::fs::read_to_string(&p).unwrap(), rotto);
}
