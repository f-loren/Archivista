//! Analisi dell'archivio (SPEC §4.9): trova le foto sviluppate e convertite, dà loro le parole del dizionario, le tiene nel
//! database e, se richiesto, le scrive nei sidecar (`scrittura.rs`). Il processo a parte (D153) sta in `aiutante.rs`.
use crate::db::Db;
use crate::dizionario::{normale, Dizionario};
use crate::interprete::Regole;
use crate::parole;
use crate::scrittura::foglia;
use crate::siglip::Siglip;
use crate::sidecar::{self, Scrittura};
use crate::specialisti::Specialisti;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

const DIZIONARIO: &str = include_str!("../../../../Risorse/dizionario.json");

/// La probabilità sotto cui una parola non si dà (scelta il 24/12 su 100 foto controllate a mano).
pub const SOGLIA: f32 = 0.01;

pub fn dizionario() -> Result<Dizionario, String> {
    Dizionario::leggi(DIZIONARIO)
}

/// Cartelle che non contengono foto sviluppate (D63, SPEC §5): i RAW e le scansioni dei negativi.
const SALTA: [&str; 2] = ["raw", "scansione"];

/// Cartelle che sul Mac si presentano come un file solo: dentro ci sono le copie interne di Foto, Aperture, Lightroom e Capture One.
const PACCHETTI: [&str; 5] = [".photoslibrary", ".migratedphotolibrary", ".aplibrary", ".lrdata", ".cocatalog"];

/// Le foto da analizzare sotto `radice`, in ordine di percorso, e le cartelle che non si sono lette.
/// Salta file e cartelle nascosti, le cartelle `raw` e `scansione`, le librerie di altri programmi, i collegamenti simbolici e i formati che `apri` non legge.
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
        for e in voci {
            // un errore del disco a metà elenco si dice: se no mancherebbero foto in silenzio
            let (e, tipo) = match e.and_then(|e| e.file_type().map(|t| (e, t))) {
                Ok(x) => x,
                Err(x) => {
                    errori.push(format!("{}: {x}", c.display()));
                    continue;
                }
            };
            let nome = e.file_name().to_string_lossy().to_lowercase();
            if nome.starts_with('.') {
                continue;
            }
            if tipo.is_dir() && !SALTA.contains(&nome.as_str()) && !PACCHETTI.iter().any(|p| nome.ends_with(p)) {
                coda.push(e.path());
            } else if tipo.is_file() && crate::e_foto_aperta(&e.path()) {
                foto.push(e.path());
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
    dizionario: Dizionario,
    frasi: Vec<(String, Vec<f32>)>,
    soglia: f32,
}

impl Riconoscitore {
    /// `modelli` contiene i file di `modelli::DELL_APP`.
    pub fn carica(modelli: &Path, soglia: f32) -> Result<Self, String> {
        let siglip = Siglip::solo_vista(modelli)?;
        let specialisti = Specialisti::carica(modelli)?;
        let (dizionario, regole) = (dizionario()?, Regole::leggi(DIZIONARIO)?);
        let frasi = parole::frasi_codificate(&dizionario)?;
        Ok(Riconoscitore { siglip, specialisti, regole, dizionario, frasi, soglia })
    }

    /// Gli id delle voci per la foto, come Archivista server (`/foto`): SigLIP (al massimo 8) più gli specialisti.
    /// Insieme, l'impronta SigLIP: serve anche alla passata e a Trova simili.
    pub fn parole(&mut self, img: &image::DynamicImage) -> Result<(Vec<String>, Vec<f32>), String> {
        let misure = self.specialisti.misura(img);
        if misure.volti.is_none() || misure.persone.is_none() || misure.places365.is_none() || misure.oiv7.is_none() {
            return Err("uno specialista non ha risposto: la foto resta da rifare".into()); // il motivo è su stderr
        }
        let impronta = self.siglip.immagine(img)?;
        let fr: Vec<(&str, &[f32])> = self.frasi.iter().map(|(i, v)| (i.as_str(), v.as_slice())).collect();
        let prob = parole::probabilita_per_voce(&fr, &impronta);
        // le regole siglip le sceglie già `scegli`: all'interprete vanno solo gli specialisti
        let accese = self.regole.interprete(&misure, &HashMap::new(), self.soglia);
        let diz = &self.dizionario;
        let scelte = parole::componi(parole::scegli(&prob, self.soglia), &accese, &prob, self.soglia, |id| diz.voce(id).is_some_and(|v| v.scrivi));
        Ok((scelte.into_iter().map(|(id, _)| id).collect(), impronta))
    }
}

/// Cambia col dizionario o con la soglia: una foto analizzata con un'altra versione si rianalizza.
pub fn versione(d: &Dizionario, soglia: f32) -> String {
    format!("{}|{soglia}", d.versione)
}

/// Carica i modelli e restituisce la funzione che dà gli id delle voci di una foto. Le impronte SigLIP restano in `cache`.
pub fn riconosci(modelli: &Path, soglia: f32, cache: Option<PathBuf>) -> Result<impl FnMut(&Path) -> Result<Vec<String>, String>, String> {
    let mut r = Riconoscitore::carica(modelli, soglia)?;
    Ok(move |f: &Path| {
        // un decoder che va in panico davanti a un file strano non ferma l'analisi
        let esito = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::apri(f).map_err(|e| e.to_string()).and_then(|img| r.parole(&img))));
        let (ids, impronta) = esito.unwrap_or_else(|_| Err("errore interno leggendo la foto".into()))?;
        if let Some(c) = &cache {
            crate::siglip::salva_impronta(f, c, &impronta).ok(); // è solo una cache: se manca si ricalcola
        }
        Ok(ids)
    })
}

/// Che cosa succede durante l'analisi, nell'ordine; fra i processi viaggia in JSON, uno per riga.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq)]
pub enum Messaggio {
    /// Si caricano i modelli: la prima volta sul Mac possono volerci minuti.
    Caricamento,
    /// Comincia il riconoscimento della prossima foto: se il processo cade adesso, la causa è lei.
    Riconosce,
    Fatta { foto: String, parole: Vec<String>, sidecar: Sidecar },
    NonLetta { foto: String, motivo: String },
    /// L'analisi non può continuare (disco staccato, modelli mancanti, database).
    Errore(String),
    Fine,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq)]
pub enum Sidecar {
    Creato,
    Aggiornato,
    /// Già a posto, o niente da scrivere.
    Invariato,
    /// Il motivo si legge dopo «le foto…».
    Saltata(String),
    Errore(String),
}

/// Riconosce le foto nell'ordine dato, salva le parole nel database e con `scrivi` le mette nei sidecar. Una foto già
/// analizzata con questa versione non si rifà (così riprende da dove era): si ricontrolla solo il suo sidecar.
/// `carica` parte alla prima foto da riconoscere. Un errore su una foto si dice e si va avanti; `Err` ferma tutto.
pub fn analizza<R: FnMut(&Path) -> Result<Vec<String>, String>>(
    foto: &[PathBuf],
    radice: &Path,
    db: &mut Db,
    (diz, versione): (&Dizionario, &str),
    scrivi: bool,
    carica: impl FnOnce() -> Result<R, String>,
    ferma: &dyn Fn() -> bool,
    di: &mut dyn FnMut(Messaggio),
) -> Result<(), String> {
    let (mut carica, mut modelli) = (Some(carica), None);
    for f in foto {
        if ferma() {
            return Ok(());
        }
        let nome = f.display().to_string();
        let mut una = || -> Result<Result<Messaggio, String>, String> {
            let impronta = match db.registra(f) {
                Ok(i) => i,
                Err(e) => return Ok(Err(e)),
            };
            let prima = db.riconosciute(&impronta, versione)?;
            let mut voci = match &prima {
                Some(v) => v.clone(),
                // con un dizionario nuovo le parole tolte dall'utente restano tolte, anche quelle che stavolta non si riconoscono
                None => {
                    if let Some(c) = carica.take() {
                        di(Messaggio::Caricamento);
                        modelli = Some(c()?);
                    }
                    di(Messaggio::Riconosce);
                    match modelli.as_mut().unwrap()(f) {
                        Ok(ids) => {
                            let mut tolte = db.rifiutate(&impronta)?;
                            let mut v: Vec<_> = ids.into_iter().map(|id| (id.clone(), tolte.contains(&id))).collect();
                            tolte.retain(|t| !v.iter().any(|(id, _)| id == t));
                            v.extend(tolte.into_iter().map(|t| (t, true)));
                            v
                        }
                        Err(e) => return Ok(Err(e)),
                    }
                }
            };
            let tenute = |v: &[(String, bool)]| v.iter().filter(|(_, rifiutata)| !rifiutata).map(|(id, _)| id.clone()).collect::<Vec<_>>();
            let sidecar = match scrivi.then(|| crate::scrittura::scrivi(diz, f, &tenute(&voci))) {
                None | Some(Ok(Scrittura::Invariato)) => Sidecar::Invariato,
                Some(Ok(Scrittura::Creato)) => Sidecar::Creato,
                Some(Ok(Scrittura::Aggiornato)) => Sidecar::Aggiornato,
                Some(Ok(Scrittura::Saltato(m))) => Sidecar::Saltata(m.into()),
                Some(Err(e)) => Sidecar::Errore(e.to_string()),
            };
            segna_rifiutate(diz, f, &mut voci);
            if prima.as_ref() != Some(&voci) {
                db.imposta_riconosciute(&impronta, versione, &voci)?;
            }
            let parole = tenute(&voci).iter().filter_map(|id| diz.voce(id)).map(|v| v.it.clone()).collect();
            Ok(Ok(Messaggio::Fatta { foto: nome.clone(), parole, sidecar }))
        };
        let m = una()?.unwrap_or_else(|motivo| Messaggio::NonLetta { foto: nome, motivo });
        // col disco staccato fallirebbero tutte: ci si ferma, e la prossima volta si riprende da qui
        if matches!(m, Messaggio::NonLetta { .. } | Messaggio::Fatta { sidecar: Sidecar::Errore(_), .. }) && !radice.is_dir() {
            return Err(format!("{}: la cartella non è più raggiungibile", radice.display()));
        }
        di(m);
    }
    Ok(())
}

/// Le parole che l'utente ha tolto dal nostro sidecar non valgono nemmeno per Cerca; se le ha rimesse, sì. Vale anche se il
/// sidecar l'ha riscritto un altro programma (darktable): i segni `archivista:` restano, e una parola trovata che ora manca l'ha
/// tolta qualcuno. Senza i nostri segni resta il rifiuto di prima: una copia della stessa foto non le fa tornare.
fn segna_rifiutate(diz: &Dizionario, foto: &Path, voci: &mut [(String, bool)]) {
    let Ok(x) = std::fs::read_to_string(sidecar::percorso(foto)) else { return };
    let lista = |ns, nome| sidecar::leggi_lista(&x, ns, nome).unwrap_or_default();
    let normali = |v: Vec<String>| v.iter().map(|p| normale(p)).collect::<Vec<_>>();
    let (trovate, rifiutate) = (lista(sidecar::NS_ARCHIVISTA, "trovate"), normali(lista(sidecar::NS_ARCHIVISTA, "rifiutate")));
    if trovate.is_empty() && rifiutate.is_empty() && !sidecar::e_nostro(&x) {
        return;
    }
    let (ci_sono, famiglie) = (normali(lista(sidecar::NS_DC, "subject")), normali(lista(sidecar::NS_LR, "hierarchicalSubject")));
    // darktable, se per lui vale il catalogo, riscrive il file senza nessuna delle nostre parole: non le ha tolte l'utente
    if !sidecar::e_nostro(&x) && !trovate.is_empty() && !trovate.iter().any(|r| ci_sono.contains(&normale(foglia(r)))) {
        return;
    }
    for (id, segno) in voci {
        let Some(p) = diz.voce(id).map(|v| normale(&v.it)) else { continue };
        *segno = match trovate.iter().find(|r| normale(foglia(r)) == p) {
            Some(ramo) => !ci_sono.contains(&p) || !famiglie.contains(&normale(ramo)),
            None => !ci_sono.contains(&p) && (*segno || rifiutate.contains(&p)),
        };
    }
}

/// Che cosa farebbe l'analisi di una cartella (D152): si mostra prima di partire.
#[derive(serde::Serialize, Default, Debug, PartialEq)]
pub struct Resoconto {
    pub foto: usize,
    pub da_analizzare: usize,
    pub gia_analizzate: usize,
    /// Al massimo quanti sidecar nuovi: una foto senza parole non ne ha.
    pub nuovi: usize,
    /// Motivo → quante foto non avranno il sidecar.
    pub saltate: BTreeMap<&'static str, usize>,
    /// Cartelle e foto che non si leggono.
    pub errori: Vec<String>,
}

/// `gia`: quante parole ha una foto già analizzata, `None` se è da analizzare (`Db::gia_analizzata`).
pub fn resoconto(radice: &Path, mut gia: impl FnMut(&Path, &std::fs::Metadata) -> Result<Option<usize>, String>, ferma: &dyn Fn() -> bool) -> Result<Resoconto, String> {
    if !radice.is_dir() {
        return Err(format!("{}: cartella non raggiungibile", radice.display()));
    }
    let (foto, errori) = foto_da_analizzare(radice);
    let mut r = Resoconto { foto: foto.len(), errori, ..Default::default() };
    for f in &foto {
        if ferma() {
            return Err("interrotto".into());
        }
        let parole = match f.metadata().map_err(|e| format!("{}: {e}", f.display())).and_then(|m| gia(f, &m)) {
            Ok(p) => p,
            Err(e) => {
                r.errori.push(e);
                continue;
            }
        };
        r.da_analizzare += parole.is_none() as usize;
        r.gia_analizzate += parole.is_some() as usize;
        match sidecar::motivo_per_saltare(f) {
            Ok(Some(motivo)) => *r.saltate.entry(motivo).or_default() += 1,
            Ok(None) => r.nuovi += (parole != Some(0) && !sidecar::percorso(f).exists()) as usize,
            Err(e) => r.errori.push(format!("{}: {e}", f.display())),
        }
    }
    Ok(r)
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

    #[test]
    fn trova_le_sviluppate_e_salta_raw_scansioni_e_nascosti() {
        let r = cartella();
        for f in ["a/1.jpg", "a/2.TIF", "a/raw/3.jpg", "a/scansione/4.tif", "a/conversione/5.tif", "a/.nascosta/6.jpg", "a/._7.jpg", "a/8.NEF", "a/9.jpg.xmp", "b/c/10.jpeg", "Foto.photoslibrary/originals/11.jpg"] {
            file(&r.join(f), "x");
        }
        let (foto, errori) = foto_da_analizzare(&r);
        let rel: Vec<_> = foto.iter().map(|p| p.strip_prefix(&r).unwrap().to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/")).collect();
        assert_eq!(rel, ["a/1.jpg", "a/2.TIF", "a/conversione/5.tif", "b/c/10.jpeg"]);
        assert!(errori.is_empty());
        let (_, errori) = foto_da_analizzare(&r.join("non-c-e"));
        assert_eq!(errori.len(), 1, "una cartella illeggibile si dice, non ferma");
    }

    /// Un JPEG vero, diverso per ogni `n`.
    fn jpeg(p: &Path, n: u8) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        image::RgbImage::from_pixel(16, 16, image::Rgb([n, 0, 0])).save(p).unwrap();
    }

    /// Un'analisi con riconoscimento finto: ogni foto ha `ids`, tranne quelle col nome «rotta».
    fn passa(db: &mut Db, radice: &Path, versione: &str, ids: &[&str], quante: usize) -> (Result<(), String>, Vec<Messaggio>) {
        let (d, mut v, viste) = (dizionario().unwrap(), vec![], std::cell::Cell::new(0));
        let foto = foto_da_analizzare(radice).0;
        let carica = || {
            Ok(|f: &Path| {
                viste.set(viste.get() + 1);
                if f.to_string_lossy().contains("rotta") { Err("illeggibile".into()) } else { Ok(ids.iter().map(|s| s.to_string()).collect()) }
            })
        };
        let r = analizza(&foto, radice, db, (&d, versione), true, carica, &|| viste.get() == quante, &mut |m| v.push(m));
        (r, v)
    }

    fn fatte(v: &[Messaggio]) -> Vec<(&str, Vec<&str>, &Sidecar)> {
        v.iter()
            .filter_map(|m| match m {
                Messaggio::Fatta { foto, parole, sidecar } => Some((foto.rsplit(['/', '\\']).next().unwrap(), parole.iter().map(String::as_str).collect(), sidecar)),
                _ => None,
            })
            .collect()
    }

    fn id(d: &Dizionario, it: &str) -> String {
        d.voci().iter().find(|v| v.scrivi && v.it == it).unwrap().id.clone()
    }

    #[test]
    fn si_ferma_riprende_e_la_seconda_volta_non_cambia_niente() {
        let r = cartella();
        for (i, n) in ["1.jpg", "2.jpg", "3-rotta.jpg", "4.jpg"].iter().enumerate() {
            jpeg(&r.join(n), i as u8 * 60);
        }
        file(&r.join("4.jpg.xmp"), "<x:xmpmeta x:xmptk=\"XMP Core\"/>"); // di un altro programma
        let d = dizionario().unwrap();
        let quercia = id(&d, "quercia");
        let mut db = Db::in_memoria().unwrap();
        let resoconto = |db: &Db| resoconto(&r, |f, m| db.gia_analizzata(f, m, "v1"), &|| false).unwrap();
        let prima = resoconto(&db);
        assert_eq!((prima.foto, prima.da_analizzare, prima.nuovi, prima.saltate.values().sum::<usize>()), (4, 4, 3, 1));

        let (esito, m) = passa(&mut db, &r, "v1", &[&quercia], 1);
        assert_eq!((esito, fatte(&m)), (Ok(()), vec![("1.jpg", vec!["quercia"], &Sidecar::Creato)]));
        assert_eq!(m[..2], [Messaggio::Caricamento, Messaggio::Riconosce]);

        let (_, m) = passa(&mut db, &r, "v1", &[&quercia], 99);
        let saltata = Sidecar::Saltata("hanno già un sidecar di un altro programma".into());
        assert_eq!(fatte(&m), [("1.jpg", vec!["quercia"], &Sidecar::Invariato), ("2.jpg", vec!["quercia"], &Sidecar::Creato), ("4.jpg", vec!["quercia"], &saltata)]);
        assert!(m.iter().any(|m| matches!(m, Messaggio::NonLetta { motivo, .. } if motivo == "illeggibile")));
        assert_eq!(db.cerca(&d, &crate::cerca::Domanda::leggi(&d, "quercia", &[])).unwrap().len(), 3, "anche la saltata si trova");
        let dopo = resoconto(&db);
        assert_eq!((dopo.da_analizzare, dopo.gia_analizzate, dopo.nuovi), (1, 3, 1), "resta quella non letta");

        std::fs::remove_file(r.join("3-rotta.jpg")).unwrap();
        let xmp = std::fs::read(r.join("1.jpg.xmp")).unwrap();
        let (_, m) = passa(&mut db, &r, "v1", &[], 99);
        assert!(!m.contains(&Messaggio::Caricamento), "già fatte tutte: i modelli non servono");
        assert_eq!(std::fs::read(r.join("1.jpg.xmp")).unwrap(), xmp);
        assert_eq!(std::fs::read_to_string(r.join("4.jpg.xmp")).unwrap(), "<x:xmpmeta x:xmptk=\"XMP Core\"/>");

        // dizionario nuovo: si rifà, e senza parole il nostro sidecar si svuota
        let (_, m) = passa(&mut db, &r, "v2", &[], 99);
        assert_eq!(fatte(&m)[0], ("1.jpg", vec![], &Sidecar::Aggiornato));
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn una_parola_tolta_a_mano_sparisce_anche_da_cerca() {
        let r = cartella();
        jpeg(&r.join("a/1.jpg"), 9);
        let d = dizionario().unwrap();
        let ids = [id(&d, "quercia"), id(&d, "mare")];
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let mut db = Db::in_memoria().unwrap();
        assert_eq!(passa(&mut db, &r, "v", &ids, 99).0, Ok(()));
        let s = r.join("a/1.jpg.xmp");
        let x = std::fs::read_to_string(&s).unwrap();
        // tolta dai due campi che si vedono negli altri programmi, non dai segni di Archivista
        let campi = |ns, prefisso, nome| {
            let v = sidecar::leggi_lista(&x, ns, nome).unwrap().into_iter().filter(|p| !p.ends_with("mare")).collect();
            sidecar::Campo { ns, prefisso, nome, valore: Some(sidecar::Valore::Bag(v)) }
        };
        let senza = sidecar::modifica(&x, &[campi(sidecar::NS_DC, "dc", "subject"), campi(sidecar::NS_LR, "lr", "hierarchicalSubject")]).unwrap();
        std::fs::write(&s, &senza).unwrap();
        let (_, m) = passa(&mut db, &r, "v", &ids, 99);
        assert_eq!(fatte(&m)[0].1, ["quercia"]);
        assert!(db.cerca(&d, &crate::cerca::Domanda::leggi(&d, "mare", &[])).unwrap().is_empty());
        // una copia della stessa foto non la fa tornare
        std::fs::create_dir_all(r.join("b")).unwrap();
        std::fs::copy(r.join("a/1.jpg"), r.join("b/1.jpg")).unwrap();
        let (_, m) = passa(&mut db, &r, "v", &ids, 99);
        assert_eq!(fatte(&m)[1], ("1.jpg", vec!["quercia"], &Sidecar::Creato));
        // nemmeno un dizionario nuovo, anche passando per una versione che non la riconosce
        assert_eq!(passa(&mut db, &r, "v2", &ids[..1], 99).0, Ok(()));
        std::fs::remove_dir_all(r.join("a")).unwrap();
        std::fs::remove_file(r.join("b/1.jpg.xmp")).unwrap();
        let (_, m) = passa(&mut db, &r, "v3", &ids, 99);
        assert_eq!(fatte(&m), [("1.jpg", vec!["quercia"], &Sidecar::Creato)]);
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn una_parola_tolta_da_un_programma_che_riscrive_il_file_sparisce_da_cerca() {
        let r = cartella();
        jpeg(&r.join("1.jpg"), 9);
        let d = dizionario().unwrap();
        let ids = [id(&d, "quercia"), id(&d, "mare")];
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let mut db = Db::in_memoria().unwrap();
        assert_eq!(passa(&mut db, &r, "v", &ids, 99).0, Ok(()));
        let s = r.join("1.jpg.xmp");
        let x = std::fs::read_to_string(&s).unwrap().replace("x:xmptk=\"Archivista\"", "x:xmptk=\"XMP Core 4.4.0-Exiv2\"");
        assert!(!sidecar::e_nostro(&x));
        std::fs::write(&s, &x).unwrap();
        let (_, m) = passa(&mut db, &r, "v", &ids, 99);
        assert!(matches!(fatte(&m)[..], [(_, _, Sidecar::Saltata(_))]));
        assert_eq!(db.cerca(&d, &crate::cerca::Domanda::leggi(&d, "mare", &[])).unwrap().len(), 1, "riscritto senza togliere niente");
        let soggetti = |v: &[&str]| sidecar::Campo { ns: sidecar::NS_DC, prefisso: "dc", nome: "subject", valore: Some(sidecar::Valore::Bag(v.iter().map(|s| s.to_string()).collect())) };
        std::fs::write(&s, sidecar::modifica(&x, &[soggetti(&["Mario"])]).unwrap()).unwrap();
        passa(&mut db, &r, "v", &ids, 99).0.unwrap();
        assert_eq!(db.cerca(&d, &crate::cerca::Domanda::leggi(&d, "mare quercia", &[])).unwrap().len(), 1, "riscritto dal catalogo di darktable: sparite tutte, non tolte");
        let senza = sidecar::modifica(&x, &[soggetti(&["quercia"])]).unwrap();
        std::fs::write(&s, &senza).unwrap();
        passa(&mut db, &r, "v", &ids, 99).0.unwrap();
        assert!(db.cerca(&d, &crate::cerca::Domanda::leggi(&d, "mare", &[])).unwrap().is_empty());
        assert_eq!(db.cerca(&d, &crate::cerca::Domanda::leggi(&d, "quercia", &[])).unwrap().len(), 1);
        assert_eq!(std::fs::read_to_string(&s).unwrap(), senza, "il file dell'altro programma non si tocca");
        // spostata: Cerca mostra il percorso di adesso, non quello vecchio
        std::fs::create_dir_all(r.join("z")).unwrap();
        std::fs::rename(r.join("1.jpg"), r.join("z/1.jpg")).unwrap();
        passa(&mut db, &r, "v", &ids, 99).0.unwrap();
        let nuovo = r.join("z/1.jpg").display().to_string();
        assert_eq!(db.cerca(&d, &crate::cerca::Domanda::leggi(&d, "quercia", &[])).unwrap()[0].percorso.as_deref(), Some(nuovo.as_str()));
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn col_disco_staccato_si_ferma() {
        let r = cartella();
        jpeg(&r.join("1.jpg"), 1);
        let foto = foto_da_analizzare(&r).0;
        std::fs::remove_dir_all(&r).unwrap();
        let (d, mut n) = (dizionario().unwrap(), 0);
        let carica = || Ok(|_: &Path| Ok(vec![]));
        let e = analizza(&foto, &r, &mut Db::in_memoria().unwrap(), (&d, "v"), true, carica, &|| false, &mut |_| n += 1);
        assert!(e.unwrap_err().contains("raggiungibile"));
        assert_eq!(n, 0, "la foto non risulta illeggibile");
    }
}
