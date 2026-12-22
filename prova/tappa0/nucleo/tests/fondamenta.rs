//! Le tre fondamenta insieme: impronta, database e sidecar campo per campo, su una foto finta e un sidecar
//! scritto come lo scrive darktable (solo in cartelle temporanee: mai l'archivio vero).
use nucleo::db::Db;
use nucleo::sidecar::{aggiorna, leggi_lista, unisci, Aggiornamento, Campo, Valore, NS_DC, NS_LR};
use std::path::Path;

const DARKTABLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="XMP Core 4.4.0-Exiv2">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:xmp="http://ns.adobe.com/xap/1.0/"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    xmlns:lr="http://ns.adobe.com/lightroom/1.0/"
    xmlns:darktable="http://darktable.sf.net/"
   xmp:Rating="2"
   darktable:xmp_version="5">
   <darktable:history>
    <rdf:Seq>
     <rdf:li darktable:num="0" darktable:operation="exposure" darktable:params="00000000"/>
    </rdf:Seq>
   </darktable:history>
   <dc:subject>
    <rdf:Bag>
     <rdf:li>Mario</rdf:li>
    </rdf:Bag>
   </dc:subject>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#;

fn campi<'a>(parole: &[String], gerarchia: &[String]) -> [Campo<'a>; 2] {
    [
        Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(parole.to_vec())) },
        Campo { ns: NS_LR, prefisso: "lr", nome: "hierarchicalSubject", valore: Some(Valore::Bag(gerarchia.to_vec())) },
    ]
}

fn scrivi_parole(db: &mut Db, foto: &Path, nuove: &[&str]) -> Aggiornamento {
    let imp = db.registra(foto).unwrap();
    let sidecar = std::fs::read_to_string(nucleo::sidecar::percorso(foto)).unwrap_or_default();
    let nuove: Vec<String> = nuove.iter().map(|s| s.to_string()).collect();
    let (gia_p, gia_g) = (db.scritte(&imp, "dc:subject").unwrap(), db.scritte(&imp, "lr:hierarchicalSubject").unwrap());
    let esi_p = leggi_lista(&sidecar, NS_DC, "subject").unwrap_or_default();
    let esi_g = leggi_lista(&sidecar, NS_LR, "hierarchicalSubject").unwrap_or_default();
    let gerarchia: Vec<String> = nuove.iter().map(|p| format!("Mie|{p}")).collect();
    let r = aggiorna(foto, &campi(&unisci(&esi_p, &gia_p, &nuove), &unisci(&esi_g, &gia_g, &gerarchia))).unwrap();
    db.imposta_scritte(&imp, "dc:subject", &nuove).unwrap();
    db.imposta_scritte(&imp, "lr:hierarchicalSubject", &gerarchia).unwrap();
    r
}

#[test]
fn parole_nostre_accanto_a_quelle_di_darktable_e_la_foto_che_si_sposta() {
    let d = std::env::temp_dir().join(format!("archivista-fondamenta-{}", std::process::id()));
    std::fs::create_dir_all(d.join("nuova")).unwrap();
    let foto = d.join("DSC_0001.jpg");
    std::fs::write(&foto, (0..200_000u32).map(|i| (i % 253) as u8).collect::<Vec<u8>>()).unwrap();
    std::fs::write(nucleo::sidecar::percorso(&foto), DARKTABLE).unwrap();
    let mut db = Db::apri(&d.join("dati/archivista.db")).unwrap();

    assert_eq!(scrivi_parole(&mut db, &foto, &["calma", "mare"]), Aggiornamento::Aggiornato);
    let t = std::fs::read_to_string(nucleo::sidecar::percorso(&foto)).unwrap();
    assert_eq!(leggi_lista(&t, NS_DC, "subject").unwrap(), ["Mario", "calma", "mare"], "la parola di darktable resta");
    assert!(t.contains(r#"xmp:Rating="2""#) && t.contains(r#"darktable:params="00000000""#), "il resto non si tocca");
    assert_eq!(scrivi_parole(&mut db, &foto, &["calma", "mare"]), Aggiornamento::Invariato, "ripetere non riscrive");

    // la foto e il suo sidecar cambiano cartella e nome: stessa impronta, le parole nostre si ritrovano
    let prima = db.registra(&foto).unwrap();
    let nuova = d.join("nuova/Casentino_01.jpg");
    std::fs::rename(&foto, &nuova).unwrap();
    std::fs::rename(nucleo::sidecar::percorso(&foto), nucleo::sidecar::percorso(&nuova)).unwrap();
    assert_eq!(db.registra(&nuova).unwrap(), prima);
    assert_eq!(db.scritte(&prima, "dc:subject").unwrap(), ["calma", "mare"]);

    // una parola nostra tolta: se ne va solo quella; «Mario» resta
    assert_eq!(scrivi_parole(&mut db, &nuova, &["mare"]), Aggiornamento::Aggiornato);
    let t = std::fs::read_to_string(nucleo::sidecar::percorso(&nuova)).unwrap();
    assert_eq!(leggi_lista(&t, NS_DC, "subject").unwrap(), ["Mario", "mare"]);
    assert_eq!(leggi_lista(&t, NS_LR, "hierarchicalSubject").unwrap(), ["Mie|mare"]);
    drop(db); // su Windows la cartella non si toglie con il database aperto
    std::fs::remove_dir_all(&d).unwrap();
}
