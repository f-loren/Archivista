//! Analisi dell'archivio (SPEC §4.9): trova le foto sviluppate e convertite, dà loro le parole del dizionario e le scrive
//! nel sidecar. Le foto non si toccano; si scrivono solo i sidecar (D99) e, nel database, che cosa Archivista ha scritto
//! (`scritte`, che Cerca legge) e quali foto sono già analizzate (`analizzate`), così un'analisi interrotta riprende.
use crate::db::{chiave, sql, Db};
use crate::dizionario::Dizionario;
use crate::interprete::Regole;
use crate::parole;
use crate::siglip::Siglip;
use crate::specialisti::Specialisti;
use crate::xmp::{self, Aggiornamento, Campo, Valore, NS_DC, NS_LR};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const DIZIONARIO: &str = include_str!("../../../../Risorse/dizionario.json");

/// Cartelle che non contengono foto sviluppate (D63, SPEC §5): i RAW e le scansioni dei negativi.
const SALTA: [&str; 2] = ["raw", "scansione"];

/// Le foto da analizzare sotto `radice`, in ordine di percorso, e le cartelle che non si sono lette.
/// Salta file e cartelle nascosti, le cartelle `raw` e `scansione`, i collegamenti simbolici e i formati che `apri` non legge.
// shortcut: le scansioni dei negativi dell'archivio vecchio, fuori da `scansione/`, entrano; i profili (D54) e lo scanner nell'EXIF (D137) le distingueranno.
pub fn foto_da_analizzare(radice: &Path) -> (Vec<PathBuf>, Vec<String>) {
    let (mut foto, mut errori, mut coda) = (vec![], vec![], vec![radice.to_path_buf()]);
    while let Some(c) = coda.pop() {
        let voci = match std::fs::read_dir(&c) {
            Ok(v) => v,
            Err(e) => {
                errori.push(format!("{}: {e}", c.display()));
                continue;
            }
        };
        for e in voci.flatten() {
            let nome = e.file_name().to_string_lossy().to_lowercase();
            if nome.starts_with('.') {
                continue;
            }
            match e.file_type() {
                Ok(t) if t.is_dir() && !SALTA.contains(&nome.as_str()) => coda.push(e.path()),
                Ok(t) if t.is_file() && crate::e_foto_aperta(&e.path()) => foto.push(e.path()),
                _ => {}
            }
        }
    }
    foto.sort();
    (foto, errori)
}

/// I modelli e il dizionario caricati una volta, per tutte le foto.
pub struct Riconoscitore {
    siglip: Siglip,
    specialisti: Specialisti,
    regole: Regole,
    pub dizionario: Dizionario,
    frasi: Vec<(String, Vec<f32>)>,
    soglia: f32,
}

impl Riconoscitore {
    /// `modelli` contiene SigLIP (vista, testo, tokenizer) e i quattro specialisti.
    pub fn carica(modelli: &Path, soglia: f32) -> Result<Self, String> {
        let mut siglip = Siglip::carica(modelli)?;
        let specialisti = Specialisti::carica(modelli)?;
        let (dizionario, regole) = (Dizionario::leggi(DIZIONARIO)?, Regole::leggi(DIZIONARIO)?);
        let frasi = parole::codifica_frasi(&mut siglip, &dizionario, modelli)?;
        Ok(Riconoscitore { siglip, specialisti, regole, dizionario, frasi, soglia })
    }

    /// Cambia col dizionario o con la soglia: una foto analizzata con un'altra versione si rianalizza.
    pub fn versione(&self) -> String {
        versione(&self.dizionario, self.soglia)
    }

    /// Gli id delle voci per la foto, come Archivista server (`/foto`): SigLIP (al massimo 8) più gli specialisti.
    pub fn parole(&mut self, img: &image::DynamicImage) -> Result<Vec<String>, String> {
        let misure = self.specialisti.misura(img);
        let impronta = self.siglip.immagine(img)?;
        let fr: Vec<(&str, &[f32])> = self.frasi.iter().map(|(i, v)| (i.as_str(), v.as_slice())).collect();
        let prob = parole::probabilita_per_voce(&fr, &impronta);
        // le regole siglip le sceglie già `scegli`: all'interprete vanno solo gli specialisti
        let accese = self.regole.interprete(&misure, &HashMap::new(), self.soglia);
        let diz = &self.dizionario;
        let scelte = parole::componi(parole::scegli(&prob, self.soglia), &accese, &prob, self.soglia, |id| diz.voce(id).is_some_and(|v| v.scrivi));
        Ok(scelte.into_iter().map(|(id, _)| id).collect())
    }
}

fn versione(d: &Dizionario, soglia: f32) -> String {
    format!("{}|{soglia}", d.versione)
}

/// Le parole da scrivere per gli id: i nomi italiani in `dc:subject`, le famiglie in `lr:hierarchicalSubject` (D121).
pub fn nomi(d: &Dizionario, ids: &[String]) -> (Vec<String>, Vec<String>) {
    let voci = ids.iter().filter_map(|id| d.voce(id)).filter(|v| v.scrivi);
    (voci.map(|v| v.it.clone()).collect(), ids.iter().filter_map(|id| d.famiglia(id, "it")).collect())
}

/// Le parole di `nuove` che nel sidecar non ci sono già per mano d'altri: solo queste sono di Archivista.
fn aggiunte(esistenti: &[String], gia: &[String], nuove: &[String]) -> Vec<String> {
    let altrui: Vec<String> = xmp::unisci(esistenti, gia, &[]).iter().map(|s| xmp::nfc(s)).collect();
    nuove.iter().filter(|n| !altrui.contains(&xmp::nfc(n))).cloned().collect()
}

/// Scrive le parole nel sidecar della foto, unite a quelle che ci sono (`xmp::unisci`): restano le parole di altri
/// programmi e quelle messe a mano; quelle che Archivista aveva aggiunto a questo sidecar si sostituiscono.
/// Prima di toccare il file segna nel database che cosa sta per aggiungere: se si ferma a metà, al giro dopo le
/// riconosce come sue. Un sidecar illeggibile resta com'è ed è un errore, salvo uno di Archivista rimasto troncato.
pub fn scrivi(db: &mut Db, d: &Dizionario, foto: &Path, impronta: &str, ids: &[String], versione: &str) -> Result<Aggiornamento, String> {
    let (soggetti, famiglie) = nomi(d, ids);
    let sc = crate::sidecar::percorso(foto);
    let testo = match std::fs::read_to_string(&sc) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", sc.display())),
    };
    let troncato = testo.as_ref().is_some_and(|t| roxmltree::Document::parse(t).is_err()) && crate::sidecar::nostro(&sc);
    let leggi = |ns, nome| match &testo {
        Some(t) if !troncato => xmp::leggi_lista(t, ns, nome).map_err(|e| format!("{}: {e}", sc.display())),
        _ => Ok(vec![]),
    };
    let (ci_sono, ci_sono_f) = (leggi(NS_DC, "subject")?, leggi(NS_LR, "hierarchicalSubject")?);
    let (gia, gia_f) = db.aggiunte_da_noi(foto, impronta)?;
    let (mie, mie_f) = (aggiunte(&ci_sono, &gia, &soggetti), aggiunte(&ci_sono_f, &gia_f, &famiglie));

    db.segna(foto, impronta, "", &xmp::unisci(&gia, &[], &mie), &xmp::unisci(&gia_f, &[], &mie_f))?;
    let esito = if troncato {
        let (s, f): (Vec<&str>, Vec<&str>) = (soggetti.iter().map(String::as_str).collect(), famiglie.iter().map(String::as_str).collect());
        crate::sidecar::scrivi(foto, &s, &f).map(|_| Aggiornamento::Aggiornato)
    } else {
        let campo = |ns, prefisso, nome, v| Campo { ns, prefisso, nome, valore: Some(Valore::Bag(v)) };
        let campi = [
            campo(NS_DC, "dc", "subject", xmp::unisci(&ci_sono, &gia, &soggetti)),
            campo(NS_LR, "lr", "hierarchicalSubject", xmp::unisci(&ci_sono_f, &gia_f, &famiglie)),
        ];
        xmp::aggiorna(foto, &campi)
    }
    .map_err(|e| e.to_string())?;
    db.imposta_scritte(impronta, "dc:subject", &soggetti)?;
    db.imposta_scritte(impronta, "lr:hierarchicalSubject", &famiglie)?;
    db.segna(foto, impronta, versione, &mie, &mie_f)?; // per ultima: finché manca, la foto si rifà
    Ok(esito)
}

type Parole = (Vec<String>, Vec<String>);

impl Db {
    /// Il sidecar di questo percorso ha già le parole di questa foto, con questa versione di dizionario e soglia.
    pub fn analizzata(&self, foto: &Path, impronta: &str, versione: &str) -> Result<bool, String> {
        self.conn
            .query_row("SELECT EXISTS (SELECT 1 FROM analizzate WHERE percorso = ?1 AND impronta = ?2 AND versione = ?3)", (chiave(foto)?, impronta, versione), |r| r.get(0))
            .map_err(sql)
    }

    /// Le parole (soggetti, famiglie) che Archivista ha aggiunto al sidecar di questa foto, anche se poi il file è stato
    /// riesportato. Un percorso mai visto le prende da un file uguale che non c'è più: la foto è stata spostata col suo sidecar.
    fn aggiunte_da_noi(&self, foto: &Path, impronta: &str) -> Result<Parole, String> {
        let k = chiave(foto)?;
        let mut st = self.conn.prepare("SELECT percorso, soggetti, famiglie FROM analizzate WHERE percorso = ?1 OR impronta = ?2 ORDER BY percorso <> ?1").map_err(sql)?;
        let righe = st.query_map((&k, impronta), |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(sql)?.collect::<Result<Vec<(String, String, String)>, _>>().map_err(sql)?;
        let json = |s: &str| serde_json::from_str(s).map_err(|e| format!("{k}: parole aggiunte illeggibili: {e}"));
        match righe.iter().find(|(p, ..)| *p == k || !Path::new(p).exists()) {
            Some((_, s, f)) => Ok((json(s)?, json(f)?)),
            None => Ok(Default::default()),
        }
    }

    fn segna(&mut self, foto: &Path, impronta: &str, versione: &str, soggetti: &[String], famiglie: &[String]) -> Result<(), String> {
        let ora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let json = |v: &[String]| serde_json::to_string(v).map_err(|e| e.to_string());
        self.conn
            .execute(
                "INSERT OR REPLACE INTO analizzate (percorso, impronta, versione, soggetti, famiglie, quando) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                (chiave(foto)?, impronta, versione, json(soggetti)?, json(famiglie)?, ora),
            )
            .map(|_| ())
            .map_err(sql)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn cartella() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!("archivista-analisi-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    fn file(p: &Path, testo: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, testo).unwrap();
    }

    fn diz() -> Dizionario {
        Dizionario::leggi(DIZIONARIO).unwrap()
    }

    /// Due voci che si scrivono, prese dal dizionario vero.
    fn due_voci(d: &Dizionario) -> Vec<String> {
        d.voci().iter().filter(|v| v.scrivi && d.famiglia(&v.id, "it").is_some()).take(2).map(|v| v.id.clone()).collect()
    }

    #[test]
    fn trova_le_sviluppate_e_salta_raw_scansioni_e_nascosti() {
        let r = cartella();
        for f in ["a/1.jpg", "a/2.TIF", "a/raw/3.jpg", "a/scansione/4.tif", "a/conversione/5.tif", "a/.nascosta/6.jpg", "a/._7.jpg", "a/8.NEF", "a/9.jpg.xmp", "b/c/10.jpeg"] {
            file(&r.join(f), "x");
        }
        let (foto, errori) = foto_da_analizzare(&r);
        let rel: Vec<_> = foto.iter().map(|p| p.strip_prefix(&r).unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(rel, ["a/1.jpg", "a/2.TIF", "a/conversione/5.tif", "b/c/10.jpeg"]);
        assert!(errori.is_empty());
        let (_, errori) = foto_da_analizzare(&r.join("non-c-e"));
        assert_eq!(errori.len(), 1, "una cartella illeggibile si dice, non ferma");
    }

    #[test]
    fn scrive_unisce_e_ripete_senza_doppioni() {
        let (r, d) = (cartella(), diz());
        let foto = r.join("1.jpg");
        file(&foto, "x");
        let mut db = Db::in_memoria().unwrap();
        let imp = db.registra(&foto).unwrap();
        let ids = due_voci(&d);
        let (soggetti, famiglie) = nomi(&d, &ids);
        assert_eq!((soggetti.len(), famiglie.len()), (2, 2));

        assert_eq!(scrivi(&mut db, &d, &foto, &imp, &ids, "v1").unwrap(), Aggiornamento::Creato);
        let t = std::fs::read_to_string(crate::sidecar::percorso(&foto)).unwrap();
        assert_eq!(xmp::leggi_lista(&t, NS_DC, "subject").unwrap(), soggetti);
        assert_eq!(xmp::leggi_lista(&t, NS_LR, "hierarchicalSubject").unwrap(), famiglie);
        assert_eq!(db.scritte(&imp, "dc:subject").unwrap().len(), 2);
        assert_eq!(std::fs::read_to_string(&foto).unwrap(), "x", "la foto non si tocca");

        // una seconda analisi con una parola sola: quella vecchia di Archivista esce, nessun doppione
        assert_eq!(scrivi(&mut db, &d, &foto, &imp, &ids[..1], "v2").unwrap(), Aggiornamento::Aggiornato);
        let t = std::fs::read_to_string(crate::sidecar::percorso(&foto)).unwrap();
        assert_eq!(xmp::leggi_lista(&t, NS_DC, "subject").unwrap(), soggetti[..1]);
        assert_eq!(scrivi(&mut db, &d, &foto, &imp, &ids[..1], "v2").unwrap(), Aggiornamento::Invariato);
    }

    #[test]
    fn le_parole_di_altri_programmi_restano() {
        let (r, d) = (cartella(), diz());
        let foto = r.join("1.jpg");
        file(&foto, "x");
        let altro = "<?xml version=\"1.0\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"XMP Core 4.4.0-Exiv2\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:darktable=\"http://darktable.sf.net/\" darktable:xmp_version=\"5\">\n   <dc:subject><rdf:Bag><rdf:li>mia</rdf:li></rdf:Bag></dc:subject>\n  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n";
        file(&crate::sidecar::percorso(&foto), altro);
        let mut db = Db::in_memoria().unwrap();
        let imp = db.registra(&foto).unwrap();
        let ids = due_voci(&d);
        scrivi(&mut db, &d, &foto, &imp, &ids, "v1").unwrap();
        let t = std::fs::read_to_string(crate::sidecar::percorso(&foto)).unwrap();
        let mut attese = vec!["mia".to_string()];
        attese.extend(nomi(&d, &ids).0);
        assert_eq!(xmp::leggi_lista(&t, NS_DC, "subject").unwrap(), attese);
        assert!(t.contains("darktable:xmp_version=\"5\""), "il resto del sidecar resta");
    }

    fn soggetti_di(foto: &Path) -> Vec<String> {
        xmp::leggi_lista(&std::fs::read_to_string(crate::sidecar::percorso(foto)).unwrap(), NS_DC, "subject").unwrap()
    }

    #[test]
    fn due_copie_della_stessa_foto_hanno_ognuna_il_suo_sidecar() {
        let (r, d) = (cartella(), diz());
        let (a, b) = (r.join("a/1.jpg"), r.join("b/1.jpg"));
        file(&a, "x");
        file(&b, "x");
        let mut db = Db::in_memoria().unwrap();
        let imp = db.registra(&a).unwrap();
        assert_eq!(db.registra(&b).unwrap(), imp);
        let ids = due_voci(&d);
        scrivi(&mut db, &d, &a, &imp, &ids, "v1").unwrap();
        assert!(db.analizzata(&a, &imp, "v1").unwrap());
        assert!(!db.analizzata(&a, &imp, "v2").unwrap(), "dizionario o soglia cambiati: si rifà");
        assert!(!db.analizzata(&b, &imp, "v1").unwrap());
        scrivi(&mut db, &d, &b, &imp, &ids, "v1").unwrap();
        assert_eq!(soggetti_di(&b), soggetti_di(&a));
    }

    #[test]
    fn una_parola_messa_a_mano_resta_anche_se_archivista_la_sceglie_e_poi_no() {
        let (r, d) = (cartella(), diz());
        let foto = r.join("1.jpg");
        file(&foto, "x");
        let ids = due_voci(&d);
        let s = nomi(&d, &ids).0;
        crate::sidecar::crea(&foto, &[&s[0]], &[]).unwrap();
        let mut db = Db::in_memoria().unwrap();
        let imp = db.registra(&foto).unwrap();
        scrivi(&mut db, &d, &foto, &imp, &ids, "v1").unwrap();
        assert_eq!(db.scritte(&imp, "dc:subject").unwrap().len(), 2, "Cerca le trova tutte e due");
        scrivi(&mut db, &d, &foto, &imp, &[], "v2").unwrap();
        assert_eq!(soggetti_di(&foto), s[..1]);
    }

    #[test]
    fn riesportata_o_spostata_perde_solo_le_parole_vecchie_di_archivista() {
        let (r, d) = (cartella(), diz());
        let foto = r.join("1.jpg");
        file(&foto, "x");
        let mut db = Db::in_memoria().unwrap();
        let ids = due_voci(&d);
        let s = nomi(&d, &ids).0;
        let imp = db.registra(&foto).unwrap();
        scrivi(&mut db, &d, &foto, &imp, &ids[..1], "v1").unwrap();
        file(&foto, "riesportata");
        let imp = db.registra(&foto).unwrap();
        assert!(!db.analizzata(&foto, &imp, "v1").unwrap());
        scrivi(&mut db, &d, &foto, &imp, &ids[1..], "v1").unwrap();
        assert_eq!(soggetti_di(&foto), s[1..]);

        let altrove = r.join("altrove.jpg");
        std::fs::rename(&foto, &altrove).unwrap();
        std::fs::rename(crate::sidecar::percorso(&foto), crate::sidecar::percorso(&altrove)).unwrap();
        let imp = db.registra(&altrove).unwrap();
        scrivi(&mut db, &d, &altrove, &imp, &ids[..1], "v2").unwrap();
        assert_eq!(soggetti_di(&altrove), s[..1]);
    }

    #[test]
    fn interrotta_a_meta_riconosce_le_sue_parole_e_ripara_un_sidecar_nostro_troncato() {
        let (r, d) = (cartella(), diz());
        let foto = r.join("1.jpg");
        file(&foto, "x");
        let mut db = Db::in_memoria().unwrap();
        let imp = db.registra(&foto).unwrap();
        let ids = due_voci(&d);
        let (s, f) = nomi(&d, &ids);
        // fermata dopo il sidecar e prima dell'ultima riga nel database
        scrivi(&mut db, &d, &foto, &imp, &ids[..1], "v1").unwrap();
        db.segna(&foto, &imp, "", &s[..1], &f[..1]).unwrap();
        assert!(!db.analizzata(&foto, &imp, "v1").unwrap());
        scrivi(&mut db, &d, &foto, &imp, &ids[1..], "v2").unwrap();
        assert_eq!(soggetti_di(&foto), s[1..]);

        let sc = crate::sidecar::percorso(&foto);
        let intero = std::fs::read_to_string(&sc).unwrap();
        std::fs::write(&sc, &intero[..intero.len() - 20]).unwrap();
        scrivi(&mut db, &d, &foto, &imp, &ids, "v3").unwrap();
        assert_eq!(soggetti_di(&foto), s);
        file(&sc, "<rotto di un altro programma");
        assert!(scrivi(&mut db, &d, &foto, &imp, &ids, "v4").is_err());
        assert_eq!(std::fs::read_to_string(&sc).unwrap(), "<rotto di un altro programma");
    }

    #[test]
    fn scrivere_nel_file_non_fa_rifare_l_analisi() {
        let (r, d) = (cartella(), diz());
        let foto = r.join("1.jpg");
        file(&foto, "x");
        let mut db = Db::in_memoria().unwrap();
        let imp = db.registra(&foto).unwrap();
        scrivi(&mut db, &d, &foto, &imp, &due_voci(&d), "v1").unwrap();
        db.cambia_impronta(&foto, &imp, "nuova").unwrap();
        assert!(db.analizzata(&foto, "nuova", "v1").unwrap());
    }
}
