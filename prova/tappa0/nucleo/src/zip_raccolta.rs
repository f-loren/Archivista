//! «Crea zip» (SPEC §4.8, D144): le foto di una raccolta, nel loro ordine, in uno zip senza compressione (le foto lo sono già).
use crate::db::{sql, Db};
use std::fs::File;
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use zip::{write::SimpleFileOptions, CompressionMethod, DateTime, ZipWriter};

impl Db {
    /// Un file che esiste per ogni foto della raccolta, nell'ordine dell'utente. Se ne manca anche uno solo è un errore:
    /// uno zip con meno foto della raccolta non si noterebbe (D157: con il disco staccato si aspetta il disco).
    // shortcut: come in `registra`, un file riscritto con lo stesso nome è la stessa foto (nuova esportazione), quindi anche una foto
    // diversa messa a quel posto; se capita, confrontare qui l'impronta.
    pub fn file_raccolta(&self, id: i64) -> Result<Vec<PathBuf>, String> {
        let foto = self.foto_raccolta(id)?;
        let mut file = vec![];
        for t in &foto {
            file.extend(self.percorsi_di(&t.impronta)?.into_iter().map(PathBuf::from).find(|p| p.is_file()));
        }
        match foto.len() - file.len() {
            0 if file.is_empty() => Err("La raccolta è vuota".into()),
            0 => Ok(file),
            n => Err(format!("Zip non creato, foto non raggiungibili: {n}. Collega il disco o toglile dalla raccolta")),
        }
    }
}

/// Il nome della raccolta come nome di file: i segni che un sistema non accetta diventano «-».
fn nome_file(raccolta: &str) -> String {
    let s: String = raccolta.chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    let s = s.trim_matches(['.', ' ']);
    if s.is_empty() { "Raccolta".into() } else { s.into() }
}

/// Un file nuovo «nome.zip», «nome 2.zip»…: un file già presente non si sovrascrive.
fn file_nuovo(cartella: &Path, nome: &str, estensione: &str) -> io::Result<(File, PathBuf)> {
    let mut n = 1;
    loop {
        let p = cartella.join(if n == 1 { format!("{nome}.{estensione}") } else { format!("{nome} {n}.{estensione}") });
        match File::create_new(&p) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => n += 1,
            r => return r.map(|f| (f, p)),
        }
    }
}

/// Crea lo zip in `cartella` e ne restituisce il percorso. Davanti a ogni nome il numero d'ordine (`01_`, `02_`…, con più
/// cifre da 100 foto in su); i byte sono quelli degli originali. `avanzamento`: foto fatte e totale.
/// Si scrive in un «.zip.part», che si toglie se qualcosa fallisce: il nome vero lo prende solo uno zip finito, anche se l'app si chiude a metà.
pub fn crea(raccolta: &str, foto: &[PathBuf], cartella: &Path, mut avanzamento: impl FnMut(usize, usize)) -> Result<PathBuf, String> {
    let nella_cartella = |e: io::Error| format!("{}: {e}", cartella.display());
    let nome = nome_file(raccolta);
    let (file, parte) = file_nuovo(cartella, &nome, "zip.part").map_err(nella_cartella)?;
    let cifre = foto.len().to_string().len().max(2);
    let r = (|| {
        let nello_zip = |e: &dyn std::fmt::Display| format!("{}: {e}", parte.display());
        let orologio = rusqlite::Connection::open_in_memory().map_err(sql)?;
        let mut zip = ZipWriter::new(BufWriter::new(file));
        for (i, f) in foto.iter().enumerate() {
            let della_foto = |e: io::Error| format!("{}: {e}", f.display());
            avanzamento(i, foto.len());
            let mut originale = File::open(f).map_err(della_foto)?;
            let dati = originale.metadata().map_err(della_foto)?;
            let opzioni = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Stored)
                .large_file(dati.len() >= u32::MAX as u64)
                .unix_permissions(0o644)
                .last_modified_time(ora_locale(&orologio, &dati).unwrap_or_default());
            let nome = f.file_name().unwrap_or_default().to_string_lossy();
            zip.start_file(format!("{:0cifre$}_{nome}", i + 1), opzioni).map_err(|e| nello_zip(&e))?;
            io::copy(&mut originale, &mut zip).map_err(|e| format!("{} nello zip: {e}", f.display()))?;
        }
        // into_inner svuota il buffer e dice se il disco è pieno; lasciato al drop, l'errore si perderebbe
        drop(zip.finish().map_err(|e| nello_zip(&e))?.into_inner().map_err(|e| nello_zip(&e))?);
        // il file vuoto tiene il posto: rename sostituisce lui, mai un file di altri
        let (_, percorso) = file_nuovo(cartella, &nome, "zip").map_err(nella_cartella)?;
        std::fs::rename(&parte, &percorso).map_err(|e| {
            std::fs::remove_file(&percorso).ok();
            nello_zip(&e)
        })?;
        Ok(percorso)
    })();
    if r.is_err() {
        std::fs::remove_file(&parte).ok();
    }
    r
}

/// La data di modifica nell'ora del computer, come la vuole lo zip (la libreria standard non conosce i fusi, SQLite sì).
/// `None` fuori dagli anni 1980-2107.
fn ora_locale(orologio: &rusqlite::Connection, dati: &std::fs::Metadata) -> Option<DateTime> {
    let s = dati.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    let t: String = orologio.query_row("SELECT strftime('%Y %m %d %H %M %S', ?1, 'unixepoch', 'localtime')", [s], |r| r.get(0)).ok()?;
    let v: Vec<u16> = t.split(' ').filter_map(|x| x.parse().ok()).collect();
    let [anno, mese, giorno, ore, minuti, secondi] = v[..] else { return None };
    DateTime::from_date_and_time(anno, mese as u8, giorno as u8, ore as u8, minuti as u8, secondi as u8).ok()
}

#[cfg(test)]
mod test {
    use super::*;
    use std::io::Read;

    fn cartella(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("archivista-zip-{nome}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn leggi(zip: &Path) -> Vec<(String, Vec<u8>)> {
        let mut z = zip::ZipArchive::new(File::open(zip).unwrap()).unwrap();
        (0..z.len())
            .map(|i| {
                let mut f = z.by_index(i).unwrap();
                let mut b = vec![];
                f.read_to_end(&mut b).unwrap(); // controlla anche il CRC
                (f.name().unwrap().to_string(), b)
            })
            .collect()
    }

    /// Criterio 16: 12 foto, nell'ordine della raccolta, coi numeri davanti e byte identici; gli originali non cambiano.
    #[test]
    fn dodici_foto_in_ordine_e_identiche() {
        let d = cartella("dodici");
        let mut db = Db::in_memoria().unwrap();
        let mut foto = vec![];
        for i in 0..12u8 {
            // due rullini con gli stessi nomi: nello zip li distingue il numero
            let p = d.join(format!("rullino {}", i / 6)).join(format!("è {}.jpg", i % 6));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, vec![i; 1000 + i as usize]).unwrap();
            foto.push((db.registra(&p).unwrap(), p));
        }
        foto.reverse();
        let id = db.crea_raccolta("Mare: 1/2").unwrap();
        db.aggiungi_a_raccolta(id, &foto.iter().map(|f| f.0.clone()).collect::<Vec<_>>(), None).unwrap();
        let mut passi = vec![];
        let z = crea("Mare: 1/2", &db.file_raccolta(id).unwrap(), &d, |n, t| {
            assert!(!d.join("Mare- 1-2.zip").exists()); // finché non è finito il nome vero non c'è
            passi.push((n, t));
        }).unwrap();
        assert_eq!(z, d.join("Mare- 1-2.zip"));
        let dentro = leggi(&z);
        assert_eq!(dentro.len(), 12);
        for (i, ((nome, byte), (_, p))) in dentro.iter().zip(&foto).enumerate() {
            assert_eq!(*nome, format!("{:02}_{}", i + 1, p.file_name().unwrap().to_str().unwrap()));
            assert_eq!(*byte, vec![11 - i as u8; 1011 - i]);
            assert_eq!(*byte, std::fs::read(p).unwrap());
        }
        assert_eq!((passi[0], passi[11]), ((0, 12), (11, 12)));
        // di nuovo: il primo zip resta com'è
        let prima = std::fs::read(&z).unwrap();
        assert_eq!(crea("Mare: 1/2", &db.file_raccolta(id).unwrap(), &d, |_, _| ()).unwrap(), d.join("Mare- 1-2 2.zip"));
        assert_eq!(std::fs::read(&z).unwrap(), prima);
        assert!(std::fs::read_dir(&d).unwrap().all(|f| !f.unwrap().file_name().to_string_lossy().ends_with(".part")));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn una_foto_che_manca_ferma_lo_zip_una_copia_la_sostituisce() {
        let d = cartella("manca");
        let mut db = Db::in_memoria().unwrap();
        let (a, copia) = (d.join("a.jpg"), d.join("copia.jpg"));
        std::fs::write(&a, b"foto").unwrap();
        std::fs::write(&copia, b"foto").unwrap();
        let imp = db.registra(&a).unwrap();
        assert_eq!(db.registra(&copia).unwrap(), imp);
        let id = db.crea_raccolta("R").unwrap();
        assert_eq!(db.file_raccolta(id).unwrap_err(), "La raccolta è vuota");
        db.aggiungi_a_raccolta(id, &[imp], None).unwrap();
        std::fs::remove_file(&a).unwrap();
        assert_eq!(db.file_raccolta(id).unwrap(), std::slice::from_ref(&copia)); // la copia di sicurezza ha la stessa foto
        std::fs::remove_file(&copia).unwrap();
        assert!(db.file_raccolta(id).unwrap_err().contains("non raggiungibili: 1"));
        // sparita dopo il controllo: errore, e nessuno zip a metà
        assert!(crea("R", &[a], &d, |_, _| ()).is_err());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn numeri_a_tre_cifre_e_data_di_modifica() {
        let d = cartella("cento");
        let f = d.join("x.jpg");
        std::fs::write(&f, b"x").unwrap();
        // mezzogiorno UTC del 15/6/2020: lo stesso giorno in quasi ogni fuso
        File::options().write(true).open(&f).unwrap().set_modified(UNIX_EPOCH + std::time::Duration::from_secs(1_592_222_400)).unwrap();
        let z = crea("...", &vec![f; 100], &d, |_, _| ()).unwrap();
        assert_eq!(z, d.join("Raccolta.zip"));
        let dentro = leggi(&z);
        assert_eq!((dentro[0].0.as_str(), dentro[99].0.as_str()), ("001_x.jpg", "100_x.jpg"));
        let mut a = zip::ZipArchive::new(File::open(&z).unwrap()).unwrap();
        let t = a.by_index(0).unwrap().last_modified().unwrap();
        assert_eq!((t.year(), t.month(), t.day()), (2020, 6, 15));
        std::fs::remove_dir_all(&d).ok();
    }
}
