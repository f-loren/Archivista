//! Le parole dell'Analisi nel sidecar (SPEC §4.9 e §6, D99, D121, D151). Quali parole ha messo Archivista sta scritto nel
//! sidecar stesso (`archivista:trovate`, `archivista:messe`), non nel database: così vale anche se la foto si sposta,
//! si copia, si riesporta, o se il database si perde. Nel dubbio una parola è di chi usa il file, e resta.
use crate::dizionario::Dizionario;
use crate::xmp::{aggiorna_con_stato, modifica, leggi_lista, nfc, Aggiornamento, Campo, Valore, NS_ARCHIVISTA, NS_DC, NS_LR};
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
/// - Una parola trovata in una passata qualunque (`trovate`) che ora manca, anche da uno solo dei due campi, l'ha tolta qualcuno: è
///   rifiutata, non torna, e ciò che ne resta non si tocca. Vale anche per le parole che c'erano già a mano.
// shortcut: se un altro programma butta via i campi `archivista:`, i rifiuti si perdono e le parole tolte tornano; da tenere
// anche nel database quando l'app rileggerà i sidecar cambiati fuori (D151). Lo stesso per una parola a mano tolta prima che
// una passata l'abbia mai trovata: nel file non ne resta traccia.
fn campi(xmp: &str, trovate: &[(String, String)]) -> Result<Vec<Campo<'static>>, String> {
    let (mut sogg, mut fam) = (leggi_lista(xmp, NS_DC, "subject")?, leggi_lista(xmp, NS_LR, "hierarchicalSubject")?);
    if fam.is_empty() && !sogg.is_empty() {
        // darktable, se c'è la gerarchia, ignora `dc:subject`: creandola, le parole che stanno solo lì gli sparirebbero.
        // shortcut: questi sidecar si saltano (nell'archivio provato non ce n'è); se capitano, copiare quelle parole nella gerarchia.
        return Err("ha parole solo in dc:subject, senza gerarchia: non lo tocco".into());
    }
    let mut rifiutate = leggi_lista(xmp, NS_ARCHIVISTA, "rifiutate")?;
    let mut viste = leggi_lista(xmp, NS_ARCHIVISTA, "trovate")?;
    for r in &viste {
        let p = foglia(r);
        if !(ha_simile(&sogg, p) && ha_simile(&fam, r)) && !ha_simile(&rifiutate, p) {
            rifiutate.push(p.to_string());
        }
    }
    let trovate: Vec<_> = trovate.iter().filter(|(p, _)| !ha_simile(&rifiutate, p)).collect();

    viste.retain(|r| !ha_simile(&rifiutate, foglia(r)));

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
        if !fam.iter().any(|x| nfc(foglia(x)).to_lowercase() == nfc(p).to_lowercase()) {
            sogg.retain(|x| nfc(x) != nfc(p)); // se no la usa un altro ramo («Mie|albero»)
        }
    }
    for (p, ramo) in &trovate {
        let (c_e, c_e_ramo) = (ha_simile(&sogg, p), ha_simile(&fam, ramo));
        if !c_e_ramo {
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
    viste.extend(trovate.iter().map(|(_, r)| r.clone()));
    let segno_trovate = fam.iter().filter(|x| ha_simile(&viste, x) && ha_simile(&sogg, foglia(x))).cloned().collect();
    // qui il confronto è esatto: «Natura|Albero» messo a mano accanto al nostro non diventa nostro
    let segno_messe = fam.iter().filter(|x| ha(&messe, x)).cloned().collect();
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
    aggiorna_con_stato(foto, |xmp, nuovo| {
        if !nuovo || trovate.is_empty() {
            return campi(xmp, &trovate);
        }
        let (soggetti, gerarchie) = crate::incorporate::leggi(foto)?;
        let iniziale = modifica(xmp, &[
            Campo { ns: NS_DC, prefisso: "dc", nome: "subject", valore: Some(Valore::Bag(soggetti)) },
            Campo { ns: NS_LR, prefisso: "lr", nome: "hierarchicalSubject", valore: Some(Valore::Bag(gerarchie)) },
        ])?;
        // Prima della passata, le parole incorporate sono già dell'utente:
        // non diventano mai «messe» dall'Analisi, anche se il dizionario le trova.
        campi(&iniziale, &trovate)
    })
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
            let a = passa(&fam(&sogg(VUOTO, &[mano]), &["Mie|cosa"]), &["natura|albero"]);
            assert_eq!(c(&a)[0], [mano], "nessun doppione");
            assert_eq!(c(&a)[1], ["Mie|cosa", "natura|albero"]);
            assert_eq!(c(&passa(&a, &[])), [vec![mano.to_string()], vec!["Mie|cosa".to_string(), "natura|albero".to_string()], vec![]], "la famiglia di una parola a mano resta con lei");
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
        for (s, f) in [(vec!["albero", "x"], vec!["x"]), (vec!["Albero", "x"], vec!["x"]), (vec!["x"], vec!["natura|albero", "x"]), (vec!["albero", "x"], vec!["natura|albero", "x"])] {
            let a = passa(&fam(&sogg(VUOTO, &s), &f), &["natura|albero"]);
            let b = passa(&sogg(&a, &["x"]), &["natura|albero"]);
            assert_eq!((&c(&b)[0], &c(&b)[2]), (&vec!["x".to_string()], &vec!["albero".to_string()]), "{s:?} {f:?}");
            assert_eq!(passa(&b, &["natura|albero"]), b);
            let b = passa(&fam(&a, &["x"]), &["natura|albero"]);
            assert_eq!((&c(&b)[1], &c(&b)[2]), (&vec!["x".to_string()], &vec!["albero".to_string()]), "{s:?} {f:?}");
        }
    }

    #[test]
    fn parole_solo_in_dc_subject_il_file_si_salta() {
        assert!(campi(&sogg(VUOTO, &["Mario"]), &t(&["natura|albero"])).is_err());
    }

    #[test]
    fn una_parola_a_mano_tolta_dopo_una_passata_che_non_la_trova_non_torna() {
        let a = passa(&passa(&fam(&sogg(VUOTO, &["albero"]), &["natura|albero"]), &["natura|albero"]), &["persona"]);
        let b = passa(&fam(&sogg(&a, &["persona"]), &["persona"]), &["natura|albero", "persona"]);
        assert_eq!(c(&b), [vec!["persona"], vec!["persona"], vec!["albero"]]);
    }

    #[test]
    fn una_voce_strutturata_e_un_errore_non_si_svuota() {
        for v in [
            r#"<rdf:Bag><rdf:li rdf:parseType="Resource"><rdf:value>Mario</rdf:value></rdf:li></rdf:Bag>"#,
            r#"<rdf:Bag><rdf:li rdf:value="Mario"/></rdf:Bag>"#,
            r#"<rdf:Description><rdf:value><rdf:Bag><rdf:li>Mario</rdf:li></rdf:Bag></rdf:value></rdf:Description>"#,
        ] {
            let x = VUOTO.replace(r#"rdf:about=""/>"#, &format!(r#"rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:subject>{v}</dc:subject></rdf:Description>"#));
            assert!(leggi_lista(&x, NS_DC, "subject").is_err_and(|e| e.contains("semplici parole")), "{v}");
        }
    }

    /// Sequenze a caso di passate, parole messe a mano (anche in maiuscolo, in uno o due campi) e tolte.
    #[test]
    fn a_caso_niente_a_mano_si_perde_e_niente_di_tolto_torna() {
        // l'ultima è fuori dal dizionario: solo a mano; «natura|pianta|fiore» è lo stesso «fiore» con un dizionario nuovo
        let voc = ["natura|albero", "natura|fiore", "persona", "luogo|chiesa", "Gente|mario"];
        let mut s: u64 = 42;
        let mut r = |n: usize| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s % n as u64) as usize
        };
        for _ in 0..1000 {
            let (mut x, mut diario) = (fam(&sogg(VUOTO, &["base"]), &["base"]), vec![]);
            let (mut mano, mut tolte): (Vec<(usize, String)>, Vec<String>) = (vec![], vec![]);
            for _ in 0..7 {
                let [mut a, mut b, _] = c(&x);
                let ramo = voc[r(5)];
                let p = foglia(ramo);
                match r(3) {
                    0 => {
                        let nuovo = r(2) == 0;
                        let v: Vec<&str> = voc[..4].iter().map(|x| if nuovo && *x == "natura|fiore" { "natura|pianta|fiore" } else { x }).filter(|_| r(2) == 0).collect();
                        diario.push(format!("passa {v:?}"));
                        x = passa(&x, &v);
                        assert_eq!(passa(&x, &v), x, "ripetuta cambia: {diario:?}");
                        let [a, b, _] = c(&x);
                        assert!(ha(&a, "base") && ha(&b, "base"), "{diario:?}");
                        mano.iter().for_each(|(k, m)| assert!(ha([&a, &b][*k], m), "{m} persa: {diario:?}"));
                        tolte.iter().for_each(|p| assert!(!ha_simile(&a, p) && !b.iter().any(|f| foglia(f).to_lowercase() == *p), "{p} tornata: {diario:?}"));
                        continue;
                    }
                    1 if !tolte.iter().any(|t| t == p) => {
                        let w = if r(2) == 0 { ramo.to_uppercase() } else { ramo.to_string() };
                        let dove = r(3); // 0 solo soggetto, 1 solo gerarchia, 2 tutti e due
                        for (k, v, campo) in [(0, foglia(&w).to_string(), &mut a), (1, w.clone(), &mut b)] {
                            if dove != 1 - k && !ha(campo, &v) {
                                campo.push(v.clone());
                                mano.push((k, v));
                            }
                        }
                        diario.push(format!("+{w} {dove}"));
                    }
                    2 if leggi_lista(&x, NS_ARCHIVISTA, "trovate").unwrap().iter().any(|t| foglia(t).to_lowercase() == p) => {
                        a.retain(|z| z.to_lowercase() != p);
                        b.retain(|z| foglia(z).to_lowercase() != p);
                        mano.retain(|(_, m)| foglia(m).to_lowercase() != p);
                        tolte.push(p.to_string());
                        diario.push(format!("-{ramo}"));
                    }
                    _ => continue,
                }
                let v = |l: &[String]| l.to_vec();
                x = modifica(&x, &[(NS_DC, "dc", "subject", v(&a)), (NS_LR, "lr", "hierarchicalSubject", v(&b))].map(|(ns, prefisso, nome, l)| Campo { ns, prefisso, nome, valore: Some(Valore::Bag(l)) })).unwrap();
            }
        }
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
    fn nuovo_sidecar_conserva_parole_incorporate_jpeg_e_tiff() {
        let d = Dizionario::leggi(include_str!("../../../../Risorse/dizionario.json")).unwrap();
        let dir = std::env::temp_dir().join(format!("archivista-embedded-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cases: &[(&str, &[u8], &str, &str)] = &[
            ("flat.jpg", include_bytes!("../tests/fixtures/xmp/flat_before.jpg"), "SYNTH_EMBEDDED_FLAT", "SYNTH_EMBEDDED_FLAT"),
            ("flat.tif", include_bytes!("../tests/fixtures/xmp/flat_before.tif"), "SYNTH_EMBEDDED_FLAT", "SYNTH_EMBEDDED_FLAT"),
            ("hier.jpg", include_bytes!("../tests/fixtures/xmp/hierarchy_before.jpg"), "SYNTH_EMBEDDED_HIER_LEAF", "SYNTH_EMBEDDED_HIER|SYNTH_EMBEDDED_HIER_LEAF"),
            ("hier.tif", include_bytes!("../tests/fixtures/xmp/hierarchy_before.tif"), "SYNTH_EMBEDDED_HIER_LEAF", "SYNTH_EMBEDDED_HIER|SYNTH_EMBEDDED_HIER_LEAF"),
            ("iptc.jpg", include_bytes!("../tests/fixtures/xmp/iptc_before.jpg"), "SYNTH_EMBEDDED_IPTC", "SYNTH_EMBEDDED_IPTC"),
            ("iptc.tif", include_bytes!("../tests/fixtures/xmp/iptc_before.tif"), "SYNTH_EMBEDDED_IPTC", "SYNTH_EMBEDDED_IPTC"),
        ];
        for (nome, bytes, parola, ramo) in cases {
            let foto = dir.join(nome);
            let sc = crate::sidecar::percorso(&foto);
            std::fs::write(&foto, bytes).unwrap();
            let ids = ["tree".to_string()];
            assert_eq!(scrivi(&d, &foto, &ids).unwrap(), Aggiornamento::Creato, "{nome}");
            let a = std::fs::read_to_string(&sc).unwrap();
            let [dc, lr, _] = c(&a);
            assert!(dc.contains(&parola.to_string()), "{nome}: dc:subject {dc:?}");
            assert!(lr.contains(&ramo.to_string()), "{nome}: lr:hierarchicalSubject {lr:?}");
            assert_eq!(leggi_lista(&a, NS_ARCHIVISTA, "messe").unwrap(), [nomi(&d, &ids)[0].1.clone()]);
            assert_eq!(scrivi(&d, &foto, &ids).unwrap(), Aggiornamento::Invariato);
            assert_eq!(std::fs::read_to_string(&sc).unwrap(), a);
            scrivi(&d, &foto, &[]).unwrap();
            let a = std::fs::read_to_string(&sc).unwrap();
            assert!(c(&a)[0].contains(&parola.to_string()));
            assert!(c(&a)[1].contains(&ramo.to_string()));
            assert_eq!(std::fs::read(&foto).unwrap(), *bytes);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn incorporata_uguale_al_dizionario_resta_dell_utente_e_se_tolta_non_torna() {
        let d = Dizionario::leggi(include_str!("../../../../Risorse/dizionario.json")).unwrap();
        let dir = std::env::temp_dir().join(format!("archivista-embedded-rifiuto-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let foto = dir.join("albero.jpg");
        let sc = crate::sidecar::percorso(&foto);
        std::fs::write(&foto, include_bytes!("../tests/fixtures/xmp/owned_albero.jpg")).unwrap();
        let ids = ["tree".to_string(), "church".to_string()];
        scrivi(&d, &foto, &ids).unwrap();
        let a = std::fs::read_to_string(&sc).unwrap();
        let ramo = nomi(&d, &ids)[0].1.clone();
        assert!(!leggi_lista(&a, NS_ARCHIVISTA, "messe").unwrap().contains(&ramo));
        assert!(c(&a)[0].contains(&"albero".to_string()));
        let a = fam(&sogg(&a, &["chiesa"]), &[&nomi(&d,&ids)[1].1]);
        std::fs::write(&sc, a).unwrap();
        scrivi(&d, &foto, &ids).unwrap();
        let b = std::fs::read_to_string(&sc).unwrap();
        assert_eq!(c(&b)[0], ["chiesa"]);
        assert_eq!(c(&b)[2], ["albero"]);
        assert_eq!(scrivi(&d, &foto, &ids).unwrap(), Aggiornamento::Invariato);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn parole_iptc_utf8_frasi_e_tiff_big_endian() {
        let d = Dizionario::leggi(include_str!("../../../../Risorse/dizionario.json")).unwrap();
        let dir = std::env::temp_dir().join(format!("archivista-embedded-utf8-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cases: &[(&str, &[u8])] = &[
            ("utf8.jpg", include_bytes!("../tests/fixtures/xmp/iptc_utf8.jpg")),
            ("utf8.tif", include_bytes!("../tests/fixtures/xmp/iptc_be.tif")),
        ];
        for (nome, bytes) in cases {
            let foto = dir.join(nome);
            std::fs::write(&foto, bytes).unwrap();
            scrivi(&d, &foto, &["tree".to_string()]).unwrap();
            let x = std::fs::read_to_string(crate::sidecar::percorso(&foto)).unwrap();
            assert!(c(&x)[0].contains(&"Firenze città".to_string()), "{nome}");
            assert!(c(&x)[1].contains(&"Firenze città".to_string()), "{nome}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn xmp_esteso_e_iptc_malformato_non_creano_sidecar() {
        let d = Dizionario::leggi(include_str!("../../../../Risorse/dizionario.json")).unwrap();
        let dir = std::env::temp_dir().join(format!("archivista-embedded-unsafe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let base = include_bytes!("../tests/fixtures/xmp/empty.jpg");
        let cases: &[(&str, u8, &[u8])] = &[
            ("esteso.jpg", 0xe1, b"http://ns.adobe.com/xmp/extension/\0bad"),
            ("rotto.jpg", 0xed, b"Photoshop 3.0\0bad"),
            ("xml.jpg", 0xe1, b"http://ns.adobe.com/xap/1.0/\0<broken"),
        ];
        for (nome, marker, payload) in cases {
            let foto = dir.join(nome);
            let mut bytes = base[..2].to_vec();
            bytes.extend_from_slice(&[0xff, *marker]);
            bytes.extend_from_slice(&((payload.len()+2) as u16).to_be_bytes());
            bytes.extend_from_slice(payload);
            bytes.extend_from_slice(&base[2..]);
            std::fs::write(&foto, &bytes).unwrap();
            assert!(scrivi(&d, &foto, &["tree".to_string()]).is_err(), "{nome}");
            assert!(!crate::sidecar::percorso(&foto).exists());
            assert_eq!(std::fs::read(&foto).unwrap(), bytes);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn foto_illeggibile_non_crea_sidecar() {
        let d = Dizionario::leggi(include_str!("../../../../Risorse/dizionario.json")).unwrap();
        let dir = std::env::temp_dir().join(format!("archivista-embedded-rotto-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let foto = dir.join("rotto.jpg");
        std::fs::write(&foto, b"not a jpeg").unwrap();
        assert!(scrivi(&d, &foto, &["tree".to_string()]).is_err());
        assert!(!crate::sidecar::percorso(&foto).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sul_disco_crea_ripete_e_non_tocca_foto_ne_sidecar_rotti() {
        let d = Dizionario::leggi(include_str!("../../../../Risorse/dizionario.json")).unwrap();
        let dir = std::env::temp_dir().join(format!("archivista-scrittura-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let (foto, sc) = (dir.join("1.jpg"), dir.join("1.jpg.xmp"));
        let bytes = include_bytes!("../tests/fixtures/xmp/empty.jpg");
        std::fs::write(&foto, bytes).unwrap();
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
        // e anche con un'altra maiuscola
        std::fs::remove_file(&sc).unwrap();
        crate::sidecar::scrivi(&foto, &["Caffè"], &["Mie|Caffè"]).unwrap();
        scrivi(&d, &foto, &ids).unwrap();
        crate::sidecar::scrivi(&foto, &[], &[]).unwrap();
        scrivi(&d, &foto, &ids).unwrap();
        let t = c(&std::fs::read_to_string(&sc).unwrap());
        assert_eq!((t[0].len(), t[2].len()), (1, 0), "{t:?}");
        let ids = ["tree".to_string(), "church".to_string()];
        std::fs::write(&sc, "<x:xmpmeta x:xmptk=\"Archivista\"><rotto").unwrap();
        assert!(scrivi(&d, &foto, &ids).is_err());
        assert_eq!(std::fs::read_to_string(&sc).unwrap(), "<x:xmpmeta x:xmptk=\"Archivista\"><rotto");
        assert_eq!((std::fs::read(&foto).unwrap().as_slice(), std::fs::read_dir(&dir).unwrap().count()), (bytes.as_slice(), 2));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
