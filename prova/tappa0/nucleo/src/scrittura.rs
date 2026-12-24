//! Le parole dell'Analisi nel sidecar (SPEC §4.9 e §6, D99, D121, D151). Quali parole ha messo Archivista sta scritto nel
//! sidecar stesso (`archivista:soggetti`, `archivista:famiglie`), non nel database: così vale anche se la foto si sposta,
//! si copia, si riesporta, o se il database si perde. Nel dubbio una parola è di chi usa il file, e resta.
use crate::dizionario::Dizionario;
use crate::xmp::{aggiorna_con, leggi_lista, nfc, Aggiornamento, Campo, Valore, NS_ARCHIVISTA, NS_DC, NS_LR};
use std::collections::BTreeSet;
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
/// - Una parola non segnata come nostra non si toglie mai.
/// - Una nostra che qualcuno ha tolto, anche da uno solo dei due campi, è rifiutata: non torna, e ciò che ne resta non si tocca.
/// - Una nostra che la foto non ha più (dizionario nuovo) si toglie, salvo che un altro ramo («Mie|albero») la usi.
fn campi(xmp: &str, trovate: &[(String, String)]) -> Result<Vec<Campo<'static>>, String> {
    let (mut sogg, mut fam) = (leggi_lista(xmp, NS_DC, "subject")?, leggi_lista(xmp, NS_LR, "hierarchicalSubject")?);
    let (nostri_s, nostre_f) = (leggi_lista(xmp, NS_ARCHIVISTA, "soggetti")?, leggi_lista(xmp, NS_ARCHIVISTA, "famiglie")?);
    let mut rifiutate = leggi_lista(xmp, NS_ARCHIVISTA, "rifiutate")?;
    let (mut segna_s, mut segna_f) = (vec![], vec![]);

    let nostre: BTreeSet<String> = nostri_s.iter().map(String::as_str).chain(nostre_f.iter().map(|f| foglia(f))).map(nfc).collect();
    for p in &nostre {
        let (s, f): (Vec<_>, Vec<_>) = (nostri_s.iter().filter(|x| nfc(x) == *p).collect(), nostre_f.iter().filter(|x| nfc(foglia(x)) == *p).collect());
        if !s.iter().all(|x| ha(&sogg, x)) || !f.iter().all(|x| ha(&fam, x)) {
            if !ha(&rifiutate, p) {
                rifiutate.push(p.clone());
            }
            continue;
        }
        let ramo = trovate.iter().find(|(t, _)| nfc(t) == *p && !ha_simile(&rifiutate, p)).map(|(_, r)| r);
        for x in f {
            if ramo.is_some_and(|r| nfc(r) == nfc(x)) {
                segna_f.push(x.clone());
            } else {
                fam.retain(|y| nfc(y) != nfc(x));
            }
        }
        if ramo.is_some() {
            segna_s.extend(s.into_iter().cloned());
        } else if !s.is_empty() && !fam.iter().any(|y| nfc(foglia(y)) == *p) {
            sogg.retain(|y| nfc(y) != *p);
        }
    }
    for (p, ramo) in trovate.iter().filter(|(p, _)| !ha_simile(&rifiutate, p)) {
        if !ha_simile(&sogg, p) {
            sogg.push(p.clone());
            segna_s.push(p.clone());
        }
        if !ha_simile(&fam, ramo) {
            fam.push(ramo.clone());
            segna_f.push(ramo.clone());
        }
    }
    // l'ordine dei segni è quello del campo, così rifare l'analisi lascia il file identico
    let come = |lista: &[String], segni: Vec<String>| lista.iter().filter(|x| ha(&segni, x)).cloned().collect::<Vec<_>>();
    let (segna_s, segna_f) = (come(&sogg, segna_s), come(&fam, segna_f));
    let campo = |ns, prefisso, nome, v| Campo { ns, prefisso, nome, valore: Some(Valore::Bag(v)) };
    Ok(vec![
        campo(NS_DC, "dc", "subject", sogg),
        campo(NS_LR, "lr", "hierarchicalSubject", fam),
        campo(NS_ARCHIVISTA, "archivista", "soggetti", segna_s),
        campo(NS_ARCHIVISTA, "archivista", "famiglie", segna_f),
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
            assert_eq!(c(&passa(&a, &[])), [vec![mano.to_string()], vec![], vec![]]);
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
        std::fs::write(&sc, "<x:xmpmeta x:xmptk=\"Archivista\"><rotto").unwrap();
        assert!(scrivi(&d, &foto, &ids).is_err());
        assert_eq!(std::fs::read_to_string(&sc).unwrap(), "<x:xmpmeta x:xmptk=\"Archivista\"><rotto");
        assert_eq!((std::fs::read_to_string(&foto).unwrap().as_str(), std::fs::read_dir(&dir).unwrap().count()), ("foto", 2));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
