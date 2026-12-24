//! Le parole dell'Analisi nel sidecar (SPEC §4.9 e §6, D99, D121, D151). Quali parole ha messo Archivista sta scritto nel
//! sidecar stesso (`archivista:trovate`, `archivista:messe`), non nel database: così vale anche se la foto si sposta,
//! si copia, si riesporta, o se il database si perde. Nel dubbio una parola è di chi usa il file, e resta.
use crate::dizionario::Dizionario;
use crate::xmp::{aggiorna_con, leggi_lista, nfc, Aggiornamento, Campo, Valore, NS_ARCHIVISTA, NS_DC, NS_LR};
use std::path::Path;

/// Una parola e la sua famiglia («albero», «natura|pianta|albero»), per ogni id che si scrive.
pub fn nomi(d: &Dizionario, ids: &[String]) -> Vec<(String, String)> {
    ids.iter().filter_map(|id| Some((d.voce(id)?.it.clone(), d.famiglia(id, "it")?))).collect()
}

/// L'ultima parola di un ramo: «Mie|calma» → «calma».
pub(crate) fn foglia(ramo: &str) -> &str {
    ramo.rsplit('|').next().unwrap_or(ramo)
}

fn ha(lista: &[String], v: &str) -> bool {
    lista.iter().any(|x| nfc(x) == nfc(v))
}

/// Come `ha`, ma «Albero» scritto a mano conta come «albero»: non si aggiunge un quasi doppione.
fn ha_simile(lista: &[String], v: &str) -> bool {
    lista.iter().any(|x| nfc(x).to_lowercase() == nfc(v).to_lowercase())
}

/// I campi da scrivere, dato il sidecar com'è adesso e le parole trovate nella foto.
/// - Si toglie solo una parola che abbiamo messo noi per intero (`messe`), se la foto non l'ha più o se è rifiutata.
/// - Una parola trovata l'altra volta (`trovate`) che ora manca, anche da uno solo dei due campi, l'ha tolta qualcuno: è
///   rifiutata, non torna, e ciò che ne resta non si tocca. Vale anche per le parole che c'erano già a mano.
// shortcut: se un altro programma butta via i campi `archivista:`, i rifiuti si perdono e le parole tolte tornano; da tenere
// anche nel database quando l'app rileggerà i sidecar cambiati fuori (D151).
fn campi(xmp: &str, trovate: &[(String, String)]) -> Result<Vec<Campo<'static>>, String> {
    let (mut sogg, mut fam) = (leggi_lista(xmp, NS_DC, "subject")?, leggi_lista(xmp, NS_LR, "hierarchicalSubject")?);
    let mut rifiutate = leggi_lista(xmp, NS_ARCHIVISTA, "rifiutate")?;
    for r in leggi_lista(xmp, NS_ARCHIVISTA, "trovate")? {
        let p = foglia(&r);
        if !(ha_simile(&sogg, p) && ha_simile(&fam, &r)) && !ha_simile(&rifiutate, p) {
            rifiutate.push(p.to_string());
        }
    }
    let trovate: Vec<_> = trovate.iter().filter(|(p, _)| !ha_simile(&rifiutate, p)).collect();

    let mut messe = vec![];
    for r in leggi_lista(xmp, NS_ARCHIVISTA, "messe")? {
        let p = foglia(&r);
        if !ha(&fam, &r) || !ha(&sogg, p) {
            continue; // qualcuno l'ha cambiata: non è più nostra
        }
        if trovate.iter().any(|(_, n)| nfc(n) == nfc(&r)) {
            messe.push(r);
            continue;
        }
        fam.retain(|x| nfc(x) != nfc(&r));
        if !fam.iter().any(|x| nfc(foglia(x)) == nfc(p)) {
            sogg.retain(|x| nfc(x) != nfc(p)); // se no la usa un altro ramo («Mie|albero»)
        }
    }
    for (p, ramo) in &trovate {
        let (c_e, c_e_ramo) = (ha_simile(&sogg, p), ha_simile(&fam, ramo));
        if !c_e_ramo {
            if fam.is_empty() {
                // darktable, se c'è la gerarchia, ignora `dc:subject`: le parole che stanno solo lì gli sparirebbero
                fam.extend(sogg.iter().filter(|x| !ha_simile(std::slice::from_ref(p), x)).cloned());
            }
            fam.push(ramo.clone());
        }
        if !c_e {
            sogg.push(p.clone());
        }
        if !c_e && !c_e_ramo {
            messe.push(ramo.clone());
        }
    }
    // l'ordine dei segni è quello del campo, così rifare l'analisi lascia il file identico
    let rami: Vec<String> = trovate.iter().map(|(_, r)| r.clone()).collect();
    let segni = |v: &[String]| fam.iter().filter(|x| ha_simile(v, x)).cloned().collect::<Vec<_>>();
    let (segno_trovate, segno_messe) = (segni(&rami), segni(&messe));
    let campo = |ns, prefisso, nome, v| Campo { ns, prefisso, nome, valore: Some(Valore::Bag(v)) };
    Ok(vec![
        campo(NS_DC, "dc", "subject", sogg),
        campo(NS_LR, "lr", "hierarchicalSubject", fam),
        campo(NS_ARCHIVISTA, "archivista", "trovate", segno_trovate),
        campo(NS_ARCHIVISTA, "archivista", "messe", segno_messe),
        campo(NS_ARCHIVISTA, "archivista", "rifiutate", rifiutate),
    ])
}

/// Scrive nel sidecar della foto le parole trovate. La foto non si tocca; un sidecar illeggibile è un errore e resta com'è.
pub fn scrivi(d: &Dizionario, foto: &Path, ids: &[String]) -> std::io::Result<Aggiornamento> {
    let trovate = nomi(d, ids);
    aggiorna_con(foto, |xmp| campi(xmp, &trovate))
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::xmp::modifica;

    const VUOTO: &str = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Archivista"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about=""/></rdf:RDF></x:xmpmeta>"#;

    fn t(v: &[&str]) -> Vec<(String, String)> {
        v.iter().map(|r| (foglia(r).to_string(), r.to_string())).collect()
    }
    fn passa(xmp: &str, trovate: &[&str]) -> String {
        modifica(xmp, &campi(xmp, &t(trovate)).unwrap()).unwrap()
    }
    fn metti(xmp: &str, ns: &'static str, prefisso: &'static str, nome: &'static str, v: &[&str]) -> String {
        modifica(xmp, &[Campo { ns, prefisso, nome, valore: Some(Valore::Bag(v.iter().map(|s| s.to_string()).collect())) }]).unwrap()
    }
    fn sogg(xmp: &str, v: &[&str]) -> String {
        metti(xmp, NS_DC, "dc", "subject", v)
    }
    fn fam(xmp: &str, v: &[&str]) -> String {
        metti(xmp, NS_LR, "lr", "hierarchicalSubject", v)
    }
    /// soggetti, famiglie, rifiutate
    fn c(xmp: &str) -> [Vec<String>; 3] {
        [leggi_lista(xmp, NS_DC, "subject").unwrap(), leggi_lista(xmp, NS_LR, "hierarchicalSubject").unwrap(), leggi_lista(xmp, NS_ARCHIVISTA, "rifiutate").unwrap()]
    }

    #[test]
    fn rifare_lascia_il_file_identico_e_un_dizionario_nuovo_sostituisce_solo_le_nostre() {
        let a = passa(&fam(&sogg(VUOTO, &["Mario"]), &["Gente|Mario"]), &["natura|albero", "persona"]);
        assert_eq!(c(&a), [vec!["Mario", "albero", "persona"], vec!["Gente|Mario", "natura|albero", "persona"], vec![]]);
        assert_eq!(passa(&a, &["natura|albero", "persona"]), a);
        assert_eq!(passa(&a, &["persona", "natura|albero"]), a, "l'ordine di arrivo non conta");
        let b = passa(&a, &["natura|pianta|albero", "chiesa"]);
        assert_eq!(c(&b), [vec!["Mario", "albero", "chiesa"], vec!["Gente|Mario", "natura|pianta|albero", "chiesa"], vec![]]);
        assert_eq!(c(&passa(&b, &[])), [vec!["Mario"], vec!["Gente|Mario"], vec![]]);
    }

    #[test]
    fn una_parola_messa_a_mano_resta_anche_se_e_uguale_alla_nostra() {
        for mano in ["albero", "Albero"] {
            let a = passa(&sogg(VUOTO, &[mano]), &["natura|albero"]);
            assert_eq!(c(&a)[0], [mano], "nessun doppione");
            assert_eq!(c(&a)[1], ["natura|albero"]);
            assert_eq!(c(&passa(&a, &[])), [vec![mano.to_string()], vec!["natura|albero".to_string()], vec![]], "la famiglia di una parola a mano resta con lei");
        }
    }

    #[test]
    fn una_parola_mia_uguale_a_una_del_dizionario_resta() {
        let a = passa(VUOTO, &["natura|albero"]);
        let a = fam(&a, &["natura|albero", "Mie|albero"]);
        assert_eq!(c(&passa(&a, &[])), [vec!["albero"], vec!["Mie|albero"], vec![]]);
    }

    #[test]
    fn una_parola_tolta_altrove_non_torna() {
        let a = passa(VUOTO, &["natura|albero", "persona"]);
        // tolta da tutti e due i campi, o da uno solo: ciò che resta non si tocca e non si segna più come nostro
        for (s, f) in [(vec!["persona"], vec!["persona"]), (vec!["persona"], vec!["natura|albero", "persona"]), (vec!["albero", "persona"], vec!["persona"])] {
            let b = passa(&fam(&sogg(&a, &s), &f), &["natura|albero", "persona"]);
            assert_eq!(c(&b), [s.clone(), f.clone(), vec!["albero"]]);
            assert_eq!(passa(&b, &["natura|albero", "persona"]), b);
            assert_eq!(c(&passa(&b, &[]))[0], s.iter().filter(|x| **x != "persona").copied().collect::<Vec<_>>(), "«albero» rimasto non è più nostro");
        }
        // rimessa a mano dopo il rifiuto: resta
        let b = passa(&fam(&sogg(&a, &["persona"]), &["persona"]), &["persona"]);
        assert_eq!(c(&passa(&sogg(&b, &["persona", "albero"]), &[]))[0], ["albero"]);
    }

    #[test]
    fn una_parola_a_mano_tolta_non_torna() {
        // prima c'era a mano in un campo solo, o in tutti e due; poi l'utente la toglie da dove la vede
        for (s, f) in [(vec!["albero", "x"], vec![]), (vec!["Albero", "x"], vec![]), (vec!["x"], vec!["natura|albero", "x"]), (vec!["albero", "x"], vec!["natura|albero", "x"])] {
            let a = passa(&fam(&sogg(VUOTO, &s), &f), &["natura|albero"]);
            let b = passa(&sogg(&a, &["x"]), &["natura|albero"]);
            assert_eq!((&c(&b)[0], &c(&b)[2]), (&vec!["x".to_string()], &vec!["albero".to_string()]), "{s:?} {f:?}");
            assert_eq!(passa(&b, &["natura|albero"]), b);
            let b = passa(&fam(&a, &["x"]), &["natura|albero"]);
            assert_eq!((&c(&b)[1], &c(&b)[2]), (&vec!["x".to_string()], &vec!["albero".to_string()]), "{s:?} {f:?}");
        }
    }

    #[test]
    fn creare_la_gerarchia_non_nasconde_le_parole_a_mano_a_darktable() {
        let a = passa(&sogg(VUOTO, &["Mario", "albero"]), &["natura|albero", "persona"]);
        assert_eq!(c(&a), [vec!["Mario", "albero", "persona"], vec!["Mario", "natura|albero", "persona"], vec![]]);
        assert_eq!(c(&passa(&a, &[]))[1], ["Mario", "natura|albero"]);
    }

    #[test]
    fn accenti_scomposti_e_maiuscole() {
        let nfd = "citta\u{300}";
        let a = passa(VUOTO, &["città"]);
        assert_eq!(passa(&a, &[nfd]), a);
        let b = fam(&sogg(&a, &[nfd]), &[nfd]);
        assert_eq!(c(&passa(&b, &["città"]))[2], Vec::<String>::new(), "riscritta scomposta non è tolta");
        // la nostra corretta in maiuscolo diventa di chi l'ha corretta
        let b = passa(&fam(&sogg(&a, &["Città"]), &["Città"]), &["città"]);
        assert_eq!(c(&passa(&b, &[])), [vec!["Città"], vec!["Città"], vec![]]);
    }

    #[test]
    fn rifiutata_dall_app_si_toglie() {
        let a = metti(&passa(VUOTO, &["natura|albero", "persona"]), NS_ARCHIVISTA, "archivista", "rifiutate", &["albero"]);
        assert_eq!(c(&passa(&a, &["natura|albero", "persona"])), [vec!["persona"], vec!["persona"], vec!["albero"]]);
    }

    #[test]
    fn senza_i_nostri_segni_non_si_toglie_niente() {
        // un altro programma ha riscritto il sidecar e ha buttato via i campi `archivista:`
        let a = fam(&sogg(VUOTO, &["albero"]), &["natura|albero"]);
        assert_eq!(c(&passa(&a, &[])), [vec!["albero"], vec!["natura|albero"], vec![]]);
        assert_eq!(c(&passa(&a, &["natura|albero"])), [vec!["albero"], vec!["natura|albero"], vec![]]);
    }

    #[test]
    fn sul_disco_crea_ripete_e_non_tocca_foto_ne_sidecar_rotti() {
        let d = Dizionario::leggi(include_str!("../../../../Risorse/dizionario.json")).unwrap();
        let dir = std::env::temp_dir().join(format!("archivista-scrittura-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let (foto, sc) = (dir.join("1.jpg"), dir.join("1.jpg.xmp"));
        std::fs::write(&foto, "foto").unwrap();
        let ids = ["tree".to_string(), "church".to_string()];
        assert_eq!(scrivi(&d, &foto, &[]).unwrap(), Aggiornamento::Invariato);
        assert!(!sc.exists(), "senza parole non nasce un sidecar vuoto");
        assert_eq!(scrivi(&d, &foto, &ids).unwrap(), Aggiornamento::Creato);
        assert_eq!(c(&std::fs::read_to_string(&sc).unwrap())[0], ["albero", "chiesa"]);
        assert_eq!(scrivi(&d, &foto, &ids).unwrap(), Aggiornamento::Invariato);
        // «Scrivi» delle parole mie lascia le nostre, e viceversa
        crate::sidecar::scrivi(&foto, &["calma"], &["Mie|calma"]).unwrap();
        assert_eq!(c(&std::fs::read_to_string(&sc).unwrap())[0], ["albero", "chiesa", "calma"]);
        assert_eq!(scrivi(&d, &foto, &ids[..1]).unwrap(), Aggiornamento::Aggiornato);
        assert_eq!(c(&std::fs::read_to_string(&sc).unwrap())[0], ["albero", "calma"]);
        crate::sidecar::scrivi(&foto, &[], &[]).unwrap();
        assert_eq!(c(&std::fs::read_to_string(&sc).unwrap())[0], ["albero"]);
        // una parola mia uguale a una dell'Analisi, anche con l'accento scomposto: tolta la mia, l'altra resta
        let ids = ["coffee".to_string()];
        assert_eq!(nomi(&d, &ids)[0].0, "caffè");
        scrivi(&d, &foto, &ids).unwrap();
        crate::sidecar::scrivi(&foto, &["caffe\u{300}"], &["Mie|caffe\u{300}"]).unwrap();
        crate::sidecar::scrivi(&foto, &[], &[]).unwrap();
        scrivi(&d, &foto, &ids).unwrap();
        assert_eq!((nfc(&c(&std::fs::read_to_string(&sc).unwrap())[0][0]), c(&std::fs::read_to_string(&sc).unwrap())[2].len()), ("caffè".to_string(), 0));
        let ids = ["tree".to_string(), "church".to_string()];
        std::fs::write(&sc, "<x:xmpmeta x:xmptk=\"Archivista\"><rotto").unwrap();
        assert!(scrivi(&d, &foto, &ids).is_err());
        assert_eq!(std::fs::read_to_string(&sc).unwrap(), "<x:xmpmeta x:xmptk=\"Archivista\"><rotto");
        assert_eq!((std::fs::read_to_string(&foto).unwrap().as_str(), std::fs::read_dir(&dir).unwrap().count()), ("foto", 2));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
