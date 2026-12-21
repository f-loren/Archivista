//! Prova su COPIE di sidecar veri (darktable, FotoTag…): mai sugli originali dell'archivio, mai nel repository.
//! Ignorata di solito. Uso: ARCHIVISTA_XMP_COPIE=<cartella di copie> cargo test -p nucleo --test xmp_reali -- --ignored
use nucleo::sidecar::{leggi_lista, modifica, unisci, Campo, Valore, NS_ARCHIVISTA, NS_DC, NS_LR};

/// Albero del documento senza i campi che Archivista tocca: se due documenti hanno lo stesso albero, fuori da quei campi
/// nessun elemento, attributo o testo è cambiato.
fn albero(t: &str) -> String {
    fn giu(n: roxmltree::Node, fuori: &mut String) {
        for f in n.children() {
            if f.is_element() {
                let ns = f.tag_name().namespace().unwrap_or("");
                let nome = f.tag_name().name();
                if (ns == NS_DC && nome == "subject") || (ns == NS_LR && nome == "hierarchicalSubject") || ns == NS_ARCHIVISTA {
                    continue;
                }
                fuori.push_str(&format!("<{ns}|{nome}"));
                let mut a: Vec<_> = f.attributes().map(|a| format!("{}|{}={}", a.namespace().unwrap_or(""), a.name(), a.value())).collect();
                a.sort();
                fuori.push_str(&a.join(","));
                fuori.push('>');
                giu(f, fuori);
                fuori.push_str("</>");
            } else if f.is_text() {
                fuori.push_str(f.text().unwrap().trim());
            }
        }
    }
    let d = roxmltree::Document::parse_with_options(t, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).unwrap();
    let mut s = String::new();
    giu(d.root(), &mut s);
    s
}

#[test]
#[ignore]
fn sidecar_veri_copiati() {
    let dir = std::env::var("ARCHIVISTA_XMP_COPIE").expect("manca ARCHIVISTA_XMP_COPIE");
    let (mut n, mut identici_al_ritorno) = (0, 0);
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        let orig = std::fs::read_to_string(&p).unwrap();
        let nome = p.file_name().unwrap().to_string_lossy().into_owned();
        let esi_p = leggi_lista(&orig, NS_DC, "subject").unwrap();
        let esi_g = leggi_lista(&orig, NS_LR, "hierarchicalSubject").unwrap();
        let (np, ng) = (unisci(&esi_p, &[], &["calma".into()]), unisci(&esi_g, &[], &["Mie|calma".into()]));
        let solo_archivista = [
            Campo { ns: NS_ARCHIVISTA, prefisso: "archivista", nome: "rifiutate", valore: Some(Valore::Bag(vec!["x".into()])) },
            Campo { ns: NS_ARCHIVISTA, prefisso: "archivista", nome: "nota", valore: Some(Valore::Testo("n & <m>".into())) },
        ];
        // 1. solo campi di Archivista: aggiunti e tolti, il file torna identico byte per byte
        let con = modifica(&orig, &solo_archivista).unwrap_or_else(|e| panic!("{nome}: {e}"));
        let via: Vec<Campo> = solo_archivista.iter().map(|c| Campo { valore: None, ..c.clone() }).collect();
        let indietro = modifica(&con, &via).unwrap_or_else(|e| panic!("{nome}: {e}"));
        // resta al più la dichiarazione xmlns:archivista sul Description (innocua): tutto il resto identico
        assert_eq!(indietro.replace(" xmlns:archivista=\"https://archivista.app/ns/1.0/\"", ""), orig, "{nome}: aggiungere e togliere campi nostri");
        // 2. parole nostre accanto a quelle di altri: il resto non cambia e le parole di altri restano
        let tutti = [
            Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(np.clone())) },
            Campo { ns: NS_LR, prefisso: "lr", nome: "hierarchicalSubject", valore: Some(Valore::Bag(ng.clone())) },
            solo_archivista[0].clone(),
        ];
        let nuovo = modifica(&orig, &tutti).unwrap_or_else(|e| panic!("{nome}: {e}"));
        assert_eq!(albero(&nuovo), albero(&orig), "{nome}: qualcosa fuori dai nostri campi è cambiato");
        assert_eq!(leggi_lista(&nuovo, NS_DC, "subject").unwrap(), np, "{nome}");
        assert_eq!(leggi_lista(&nuovo, NS_LR, "hierarchicalSubject").unwrap(), ng, "{nome}");
        assert_eq!(modifica(&nuovo, &tutti).unwrap(), nuovo, "{nome}: ripetere non cambia nulla");
        // 3. tornare alle parole di prima: stesso albero, parole di prima
        let giu = [
            Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(esi_p.clone())) },
            Campo { ns: NS_LR, prefisso: "lr", nome: "hierarchicalSubject", valore: Some(Valore::Bag(esi_g.clone())) },
            Campo { valore: None, ..solo_archivista[0].clone() },
        ];
        let ritorno = modifica(&nuovo, &giu).unwrap();
        assert_eq!(albero(&ritorno), albero(&orig));
        assert_eq!(leggi_lista(&ritorno, NS_DC, "subject").unwrap(), esi_p);
        if ritorno == orig {
            identici_al_ritorno += 1;
        }
        n += 1;
    }
    println!("{n} sidecar veri provati su copia, {identici_al_ritorno} tornati identici byte per byte anche dopo il giro completo");
    assert!(n > 0);
}
