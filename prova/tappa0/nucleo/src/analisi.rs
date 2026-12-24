//! Analisi dell'archivio (SPEC §4.9): trova le foto sviluppate e convertite, dà loro le parole del dizionario e le scrive
//! nel sidecar. Le foto non si toccano; si scrivono solo i sidecar (D99) e, nel database, che cosa Archivista ha scritto
//! (`scritte`, che Cerca legge) e quali foto sono già analizzate (`analizzate`), così un'analisi interrotta riprende.
use crate::db::{sql, Db};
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

/// Scrive le parole nel sidecar della foto, unite a quelle che ci sono (`xmp::unisci`): restano le parole di altri
/// programmi e quelle messe a mano; le parole che Archivista aveva scritto prima per questa foto si sostituiscono.
/// Poi ricorda nel database che cosa ha scritto. Un sidecar illeggibile resta com'è ed è un errore.
pub fn scrivi(db: &mut Db, d: &Dizionario, foto: &Path, impronta: &str, ids: &[String]) -> Result<Aggiornamento, String> {
    let (soggetti, famiglie) = nomi(d, ids);
    let sc = crate::sidecar::percorso(foto);
    let testo = match std::fs::read_to_string(&sc) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", sc.display())),
    };
    let mut campi = vec![];
    for (ns, prefisso, nome, valori) in [(NS_DC, "dc", "subject", &soggetti), (NS_LR, "lr", "hierarchicalSubject", &famiglie)] {
        let esistenti = match &testo {
            Some(t) => xmp::leggi_lista(t, ns, nome).map_err(|e| format!("{}: {e}", sc.display()))?,
            None => vec![],
        };
        let gia = db.scritte(impronta, &format!("{prefisso}:{nome}"))?;
        campi.push(Campo { ns, prefisso, nome, valore: Some(Valore::Bag(xmp::unisci(&esistenti, &gia, valori))) });
    }
    let esito = xmp::aggiorna(foto, &campi).map_err(|e| e.to_string())?;
    db.imposta_scritte(impronta, "dc:subject", &soggetti)?;
    db.imposta_scritte(impronta, "lr:hierarchicalSubject", &famiglie)?;
    Ok(esito)
}

impl Db {
    /// La foto è già stata analizzata con questa versione di dizionario e soglia.
    pub fn analizzata(&self, impronta: &str, versione: &str) -> Result<bool, String> {
        self.conn
            .query_row("SELECT EXISTS (SELECT 1 FROM analizzate WHERE impronta = ?1 AND versione = ?2)", (impronta, versione), |r| r.get(0))
            .map_err(sql)
    }

    pub fn segna_analizzata(&mut self, impronta: &str, versione: &str) -> Result<(), String> {
        let ora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        self.conn
            .execute("INSERT INTO analizzate (impronta, versione, quando) VALUES (?1, ?2, ?3) ON CONFLICT(impronta) DO UPDATE SET versione = ?2, quando = ?3", (impronta, versione, ora))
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

        assert_eq!(scrivi(&mut db, &d, &foto, &imp, &ids).unwrap(), Aggiornamento::Creato);
        let t = std::fs::read_to_string(crate::sidecar::percorso(&foto)).unwrap();
        assert_eq!(xmp::leggi_lista(&t, NS_DC, "subject").unwrap(), soggetti);
        assert_eq!(xmp::leggi_lista(&t, NS_LR, "hierarchicalSubject").unwrap(), famiglie);
        assert_eq!(db.scritte(&imp, "dc:subject").unwrap().len(), 2);
        assert_eq!(std::fs::read_to_string(&foto).unwrap(), "x", "la foto non si tocca");

        // una seconda analisi con una parola sola: quella vecchia di Archivista esce, nessun doppione
        assert_eq!(scrivi(&mut db, &d, &foto, &imp, &ids[..1]).unwrap(), Aggiornamento::Aggiornato);
        let t = std::fs::read_to_string(crate::sidecar::percorso(&foto)).unwrap();
        assert_eq!(xmp::leggi_lista(&t, NS_DC, "subject").unwrap(), soggetti[..1]);
        assert_eq!(scrivi(&mut db, &d, &foto, &imp, &ids[..1]).unwrap(), Aggiornamento::Invariato);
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
        scrivi(&mut db, &d, &foto, &imp, &ids).unwrap();
        let t = std::fs::read_to_string(crate::sidecar::percorso(&foto)).unwrap();
        let mut attese = vec!["mia".to_string()];
        attese.extend(nomi(&d, &ids).0);
        assert_eq!(xmp::leggi_lista(&t, NS_DC, "subject").unwrap(), attese);
        assert!(t.contains("darktable:xmp_version=\"5\""), "il resto del sidecar resta");
    }

    #[test]
    fn analizzata_dipende_dalla_versione() {
        let mut db = Db::in_memoria().unwrap();
        assert!(!db.analizzata("i1", "v1").unwrap());
        db.segna_analizzata("i1", "v1").unwrap();
        assert!(db.analizzata("i1", "v1").unwrap());
        assert!(!db.analizzata("i1", "v2").unwrap(), "dizionario o soglia cambiati: si rifà");
        db.segna_analizzata("i1", "v2").unwrap();
        assert!(db.analizzata("i1", "v2").unwrap());
    }
}
