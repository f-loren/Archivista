//! Database locale (SQLite), SPEC §7. Qui c'è solo il nucleo: il meccanismo di versioni e le tabelle di identità
//! (`foto`) e di sidecar (`scritte`). Le tabelle delle singole funzioni (raccolte, parole_mie, passate, ...)
//! le aggiunge ciascuna funzione con una migrazione propria in fondo a `MIGRAZIONI`.
//! Le foto si riconoscono per impronta (`crate::impronta`), non per percorso: l'impronta sopravvive a spostamenti
//! e cambi di nome (D156, D157), il percorso no.
use rusqlite::{Connection, ErrorCode, OptionalExtension, TransactionBehavior};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Ogni voce è una migrazione, in ordine; `user_version` dice quante ne sono già state fatte.
/// Non si modifica mai una migrazione già uscita: se ne aggiunge una nuova in fondo.
const MIGRAZIONI: &[&str] = &[
    // 1: identità delle foto e parole scritte nei sidecar
    "CREATE TABLE foto (
        id INTEGER PRIMARY KEY,
        percorso TEXT NOT NULL UNIQUE,
        impronta TEXT NOT NULL,
        dimensione INTEGER NOT NULL,
        mtime_ns INTEGER NOT NULL,
        sidecar_mtime_ns INTEGER NULL
    );
    CREATE INDEX foto_impronta ON foto(impronta);
    CREATE TABLE scritte (
        impronta TEXT NOT NULL,
        campo TEXT NOT NULL,
        valore TEXT NOT NULL,
        PRIMARY KEY (impronta, campo, valore)
    );",
    // 2: registro del gusto (D123, `crate::gusto`): ogni risposta è un evento, non si modifica e non si cancella.
    // `impronte` ricorda tutte quelle già viste: distingue un file riscritto da una foto nota che ha cambiato nome.
    "CREATE TABLE impronte (impronta TEXT PRIMARY KEY);
    INSERT INTO impronte SELECT DISTINCT impronta FROM foto;
    CREATE TABLE risposte (
        id INTEGER PRIMARY KEY,
        impronta TEXT NOT NULL,
        parola TEXT NOT NULL,
        risposta TEXT NOT NULL CHECK (risposta IN ('si', 'no', 'dubbio', 'tolto')),
        quando INTEGER NOT NULL
    );
    CREATE INDEX risposte_foto ON risposte(impronta, parola);
    CREATE TABLE passate (
        id INTEGER PRIMARY KEY,
        cartella TEXT NOT NULL,
        parola TEXT NOT NULL,
        data TEXT NOT NULL,
        viste INTEGER NOT NULL,
        si INTEGER NOT NULL,
        no INTEGER NOT NULL,
        proposte_giudicate INTEGER NOT NULL,
        proposte_si INTEGER NOT NULL,
        interrotta INTEGER NOT NULL
    );",
    // 3: raccolte (SPEC §4.8, `crate::cerca`): puntano alle foto per impronta, l'ordine è quello che dà l'utente (D144).
    "CREATE TABLE raccolte (
        id INTEGER PRIMARY KEY,
        nome TEXT NOT NULL UNIQUE COLLATE NOCASE,
        creata INTEGER NOT NULL,
        ricerca TEXT NULL
    );
    CREATE TABLE raccolta_foto (
        raccolta INTEGER NOT NULL REFERENCES raccolte(id) ON DELETE CASCADE,
        impronta TEXT NOT NULL,
        ordine INTEGER NOT NULL,
        PRIMARY KEY (raccolta, impronta)
    );",
    // 4: ciò che ha riconosciuto l'Analisi (SPEC §4.9), anche per le foto accanto a cui non si scrive. `versione` = dizionario e
    // soglia: con un'altra la foto si rifà. `rifiutata`: l'utente l'ha tolta dal sidecar, Cerca non la usa.
    "CREATE TABLE analizzate (impronta TEXT PRIMARY KEY, versione TEXT NOT NULL);
    CREATE TABLE riconosciute (
        impronta TEXT NOT NULL,
        voce TEXT NOT NULL,
        rifiutata INTEGER NOT NULL,
        PRIMARY KEY (impronta, voce)
    );",
    // 5: il gruppo di ogni parola mia (D168, `crate::gusto`); chi non c'è è «Da assegnare».
    "CREATE TABLE parole_mie (parola TEXT PRIMARY KEY, gruppo TEXT NOT NULL);",
];

#[derive(Debug)]
pub struct Db {
    pub(crate) conn: Connection,
}

/// Le risposte della vecchia impronta valgono anche per la nuova: si copiano (con la loro data), non si spostano (D123).
/// Una parola che la nuova ha già non si tocca: le copie, arrivando dopo, vincerebbero sulle risposte più recenti.
pub(crate) fn copia_risposte(conn: &Connection, vecchia: &str, nuova: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO risposte (impronta, parola, risposta, quando)
         SELECT ?2, v.parola, v.risposta, v.quando FROM risposte v WHERE v.impronta = ?1
         AND NOT EXISTS (SELECT 1 FROM risposte n WHERE n.impronta = ?2 AND n.parola = v.parola)
         ORDER BY v.id",
        (vecchia, nuova),
    )
    .map_err(sql)?;
    Ok(())
}

pub(crate) fn sql(e: rusqlite::Error) -> String {
    format!("database: {e}")
}

/// Il percorso come testo: se non è UTF-8 è un errore, perché `to_string_lossy` farebbe diventare uguali due file diversi.
fn testo(percorso: &Path) -> Result<&str, String> {
    percorso.to_str().ok_or_else(|| format!("percorso non UTF-8, non si può registrare: {}", percorso.display()))
}

/// La chiave con cui un file sta nella colonna `percorso`: il percorso assoluto, senza `.` e `..`, scritto come l'ha dato
/// chi scansiona. Il disco non si consulta: la chiave è la stessa con il disco collegato e staccato (D157), i link
/// simbolici non la cambiano (la foto di `preferiti/` resta in `preferiti/`) e un vecchio nome non diventa quello nuovo
/// dopo una rinomina di sole maiuscole.
// shortcut: lo stesso file passato con grafie diverse (maiuscole, accenti NFC/NFD, alias o link a una cartella) ha righe diverse;
// l'app passa i percorsi come li elenca il disco o come li restituisce `percorsi_di`. `sub/../x` si semplifica sul testo, anche se `sub` è un link.
pub fn chiave(percorso: &Path) -> Result<String, String> {
    testo(percorso)?;
    let assoluto = std::path::absolute(percorso).map_err(|e| format!("{}: {e}", percorso.display()))?;
    let mut k = PathBuf::new();
    for c in assoluto.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                k.pop();
            }
            c => k.push(c),
        }
    }
    testo(&k).map(str::to_string)
}

/// Nanosecondi dall'epoca (negativi prima del 1970). Una data oltre i limiti di i64 (circa 1677-2262, per esempio il
/// FILETIME 0 del 1601 che arriva da copie fatte da Windows) si porta al limite: l'impronta non dipende dalla data.
// shortcut: due date diverse fuori dai limiti hanno lo stesso valore, quindi il controllo «stessa data» di `registra` le vede uguali.
fn nanosecondi(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_nanos()).unwrap_or(i64::MAX),
        Err(e) => i64::try_from(e.duration().as_nanos()).map_or(i64::MIN, |n| -n),
    }
}

impl Db {
    /// Apre (o crea) il database in `file`, creando le cartelle che mancano, e porta lo schema all'ultima versione.
    pub fn apri(file: &Path) -> Result<Db, String> {
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        let conn = Connection::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
        Self::prepara(conn, true).map_err(|e| format!("{}: {e}", file.display()))
    }

    /// Database in memoria, per i test.
    pub fn in_memoria() -> Result<Db, String> {
        Self::prepara(Connection::open_in_memory().map_err(sql)?, false)
    }

    fn prepara(mut conn: Connection, wal: bool) -> Result<Db, String> {
        conn.busy_timeout(Duration::from_millis(5000)).map_err(sql)?; // l'app e altri processi possono usare lo stesso file
        // Prima si legge la versione: un file che non è SQLite dà errore qui, uno più nuovo o di un altro programma si
        // rifiuta prima di qualsiasi scrittura (anche solo il passaggio a WAL cambia il file). Una sola istruzione: un solo istante.
        let (versione, tabelle): (i64, i64) = conn
            .query_row("SELECT (SELECT user_version FROM pragma_user_version), (SELECT COUNT(*) FROM sqlite_master)", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(sql)?;
        let versione = usize::try_from(versione).unwrap_or(usize::MAX);
        if versione > MIGRAZIONI.len() {
            return Err(format!(
                "database scritto da una versione più nuova di Archivista (versione {versione}, questa arriva a {}): non si apre. Aggiorna l'app",
                MIGRAZIONI.len()
            ));
        }
        if versione == 0 && tabelle > 0 {
            // Per esempio il database di FotoTag: ha già `foto`, con altre colonne. Importarlo è una scelta da fare (SPEC §7), non una migrazione.
            return Err("il file ha già delle tabelle e non è di Archivista: non si apre".to_string());
        }
        conn.pragma_update(None, "foreign_keys", true).map_err(sql)?;
        if wal {
            // Il passaggio a WAL, se un altro processo sta aprendo lo stesso file, risponde «locked» subito senza aspettare: si ritenta.
            let fine = Instant::now() + Duration::from_millis(5000);
            loop {
                match conn.pragma_update(None, "journal_mode", "WAL") {
                    Err(rusqlite::Error::SqliteFailure(e, _)) if matches!(e.code, ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) && Instant::now() < fine => {
                        std::thread::sleep(Duration::from_millis(10))
                    }
                    r => break r.map_err(sql)?,
                }
            }
        }
        for (i, script) in MIGRAZIONI.iter().enumerate().skip(versione) {
            // IMMEDIATE e versione riletta dentro: chi arriva secondo aspetta il primo e poi trova la migrazione già fatta.
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).map_err(sql)?;
            let gia: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0)).map_err(sql)?;
            if gia > i as i64 {
                continue;
            }
            tx.execute_batch(script).map_err(|e| format!("migrazione {}: {e}", i + 1))?;
            tx.pragma_update(None, "user_version", (i + 1) as i64).map_err(sql)?; // dentro la transazione: sale solo se tutto riesce
            tx.commit().map_err(sql)?;
        }
        Ok(Db { conn })
    }

    /// Impronta della foto. Se il percorso è già registrato con la stessa dimensione e la stessa data di modifica
    /// si restituisce quella salvata senza aprire il file (la seconda scansione di un archivio costa solo uno stat).
    /// Il percorso si salva come lo dà chi chiama, reso assoluto e senza `.` e `..` (`chiave`).
    /// Se a un percorso noto il file è stato riscritto (ritocco, nuova esportazione con lo stesso nome), le risposte
    /// del gusto valgono anche per il file nuovo. «Riscritto» = impronta mai vista: una foto nota che prende il nome
    /// di un'altra (rinumerazione, scambio) tiene le sue.
    // shortcut: anche una foto mai vista messa al posto di un'altra con lo stesso nome le eredita (si tolgono con un clic).
    // shortcut: dimensione e data uguali = file uguale; un file riscritto con lo stesso mtime non si vede, quando serve si rifà l'impronta a mano.
    pub fn registra(&mut self, percorso: &Path) -> Result<String, String> {
        let p = testo(percorso)?;
        let k = chiave(percorso)?;
        // Lo stat viene prima della lettura: se il file cambia nel mezzo, la data salvata è più vecchia e al giro dopo si rifà.
        let meta = std::fs::metadata(percorso).map_err(|e| format!("{p}: {e}"))?;
        let dimensione = i64::try_from(meta.len()).map_err(|_| format!("{p}: file troppo grande"))?;
        let mtime = nanosecondi(meta.modified().map_err(|e| format!("{p}: {e}"))?);
        let nota = self.nota(&k)?;
        if let Some((impronta, d, m)) = &nota {
            if *d == dimensione && *m == mtime {
                return Ok(impronta.clone());
            }
        }
        let impronta = crate::impronta::impronta(percorso).map_err(|e| format!("{p}: {e}"))?;
        // riga e risposte insieme: se la copia fallisce resta tutto com'era e al giro dopo si ritenta
        let tx = self.conn.transaction().map_err(sql)?;
        let mai_vista = tx.execute("INSERT OR IGNORE INTO impronte (impronta) VALUES (?1)", [&impronta]).map_err(sql)? == 1;
        tx.execute(
            "INSERT INTO foto (percorso, impronta, dimensione, mtime_ns) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(percorso) DO UPDATE SET impronta = excluded.impronta, dimensione = excluded.dimensione, mtime_ns = excluded.mtime_ns",
            (&k, &impronta, dimensione, mtime),
        )
        .map_err(sql)?;
        if let Some((prima, ..)) = nota.filter(|_| mai_vista) {
            copia_risposte(&tx, &prima, &impronta)?;
        }
        tx.commit().map_err(sql)?;
        Ok(impronta)
    }

    /// Impronta, dimensione e data dell'ultima registrazione di un percorso (già passato da `chiave`).
    fn nota(&self, chiave: &str) -> Result<Option<(String, i64, i64)>, String> {
        self.conn
            .query_row("SELECT impronta, dimensione, mtime_ns FROM foto WHERE percorso = ?1", [chiave], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()
            .map_err(sql)
    }

    /// Prima i percorsi già noti, il resto com'è: è l'ordine in cui registrare più foto (vedi `registra_tutte`).
    pub fn noti_prima(&self, percorsi: &mut [PathBuf]) {
        percorsi.sort_by_cached_key(|p| !matches!(self.impronta_di(p), Ok(Some(_))));
    }

    /// Registra le foto di una cartella e restituisce gli errori, uno per foto. Prima i percorsi già noti: una copia di
    /// un file appena riscritto, vista per prima, farebbe sembrare già nota la sua impronta e le risposte non passerebbero.
    // shortcut: se la copia sta in un'altra cartella aperta prima di quella dell'originale succede lo stesso (le risposte
    // restano nel database sotto la vecchia impronta); se capita, ricontrollare qui tutti i percorsi noti.
    pub fn registra_tutte(&mut self, percorsi: &[PathBuf]) -> Vec<String> {
        let mut in_ordine = percorsi.to_vec();
        self.noti_prima(&mut in_ordine);
        in_ordine.iter().filter_map(|p| self.registra(p).err()).collect()
    }

    pub fn impronta_di(&self, percorso: &Path) -> Result<Option<String>, String> {
        let p = chiave(percorso)?;
        self.conn.query_row("SELECT impronta FROM foto WHERE percorso = ?1", [p], |r| r.get(0)).optional().map_err(sql)
    }

    /// I percorsi registrati con questa impronta, in ordine (archivio e copia di sicurezza hanno la stessa foto, D49).
    pub fn percorsi_di(&self, impronta: &str) -> Result<Vec<String>, String> {
        let mut st = self.conn.prepare("SELECT percorso FROM foto WHERE impronta = ?1 ORDER BY percorso").map_err(sql)?;
        let v = st.query_map([impronta], |r| r.get(0)).map_err(sql)?.collect::<Result<Vec<String>, _>>().map_err(sql)?;
        Ok(v)
    }

    /// Toglie la riga del percorso. Non tocca `scritte`: la foto può riapparire altrove con la stessa impronta.
    pub fn dimentica(&mut self, percorso: &Path) -> Result<(), String> {
        let p = chiave(percorso)?;
        self.conn.execute("DELETE FROM foto WHERE percorso = ?1", [p]).map_err(sql)?;
        Ok(())
    }

    /// Le voci riconosciute in una foto, ciascuna col segno «rifiutata»; `None` se non è stata analizzata con questa versione.
    pub fn riconosciute(&self, impronta: &str, versione: &str) -> Result<Option<Vec<(String, bool)>>, String> {
        let fatta: bool = self
            .conn
            .query_row("SELECT EXISTS (SELECT 1 FROM analizzate WHERE impronta = ?1 AND versione = ?2)", (impronta, versione), |r| r.get(0))
            .map_err(sql)?;
        if !fatta {
            return Ok(None);
        }
        let mut st = self.conn.prepare("SELECT voce, rifiutata FROM riconosciute WHERE impronta = ?1 ORDER BY rowid").map_err(sql)?;
        let v = st.query_map([impronta], |r| Ok((r.get(0)?, r.get(1)?))).map_err(sql)?.collect::<Result<_, _>>().map_err(sql)?;
        Ok(Some(v))
    }

    /// Le voci che l'utente ha tolto da questa foto, con qualunque versione sia stata analizzata.
    pub fn rifiutate(&self, impronta: &str) -> Result<Vec<String>, String> {
        let mut st = self.conn.prepare("SELECT voce FROM riconosciute WHERE impronta = ?1 AND rifiutata ORDER BY rowid").map_err(sql)?;
        let v = st.query_map([impronta], |r| r.get(0)).map_err(sql)?.collect::<Result<_, _>>().map_err(sql)?;
        Ok(v)
    }

    /// Mette le voci riconosciute al posto di quelle di prima. Tutto o niente: una foto a metà si rifà.
    pub fn imposta_riconosciute(&mut self, impronta: &str, versione: &str, voci: &[(String, bool)]) -> Result<(), String> {
        let tx = self.conn.transaction().map_err(sql)?;
        tx.execute("INSERT INTO analizzate (impronta, versione) VALUES (?1, ?2) ON CONFLICT(impronta) DO UPDATE SET versione = excluded.versione", (impronta, versione)).map_err(sql)?;
        tx.execute("DELETE FROM riconosciute WHERE impronta = ?1", [impronta]).map_err(sql)?;
        {
            let mut ins = tx.prepare("INSERT OR IGNORE INTO riconosciute (impronta, voce, rifiutata) VALUES (?1, ?2, ?3)").map_err(sql)?;
            for (voce, rifiutata) in voci {
                ins.execute((impronta, voce, rifiutata)).map_err(sql)?;
            }
        }
        tx.commit().map_err(sql)
    }

    /// Quante parole ha una foto già analizzata con questa versione, se da allora il file non è cambiato; se no `None`.
    /// Non apre il file: guarda dimensione e data.
    pub fn gia_analizzata(&self, percorso: &Path, m: &std::fs::Metadata, versione: &str) -> Result<Option<usize>, String> {
        let data = m.modified().map_err(|e| format!("{}: {e}", percorso.display()))?;
        match self.nota(&chiave(percorso)?)? {
            Some((impronta, d, mtime)) if d as u64 == m.len() && mtime == nanosecondi(data) => {
                Ok(self.riconosciute(&impronta, versione)?.map(|v| v.iter().filter(|(_, rifiutata)| !rifiutata).count()))
            }
            _ => Ok(None),
        }
    }

    /// Le parole che Archivista ha scritto in quel campo del sidecar della foto, in ordine.
    pub fn scritte(&self, impronta: &str, campo: &str) -> Result<Vec<String>, String> {
        let mut st = self.conn.prepare("SELECT valore FROM scritte WHERE impronta = ?1 AND campo = ?2 ORDER BY valore").map_err(sql)?;
        let v = st.query_map((impronta, campo), |r| r.get(0)).map_err(sql)?.collect::<Result<Vec<String>, _>>().map_err(sql)?;
        Ok(v)
    }

    /// Sostituisce l'insieme delle parole scritte in quel campo, in una transazione: o c'è tutto il nuovo o resta il vecchio.
    /// Un valore ripetuto nell'elenco conta una volta sola.
    pub fn imposta_scritte(&mut self, impronta: &str, campo: &str, valori: &[String]) -> Result<(), String> {
        let tx = self.conn.transaction().map_err(sql)?;
        tx.execute("DELETE FROM scritte WHERE impronta = ?1 AND campo = ?2", (impronta, campo)).map_err(sql)?;
        {
            let mut ins = tx.prepare("INSERT OR IGNORE INTO scritte (impronta, campo, valore) VALUES (?1, ?2, ?3)").map_err(sql)?;
            for v in valori {
                ins.execute((impronta, campo, v)).map_err(sql)?;
            }
        }
        tx.commit().map_err(sql)
    }

    /// Data di modifica del sidecar come l'app l'ha vista l'ultima volta (D151). `None` se la foto non è registrata
    /// o il sidecar non è mai stato visto.
    pub fn sidecar_visto(&self, percorso: &Path) -> Result<Option<i64>, String> {
        let p = chiave(percorso)?;
        let r: Option<Option<i64>> = self.conn.query_row("SELECT sidecar_mtime_ns FROM foto WHERE percorso = ?1", [p], |r| r.get(0)).optional().map_err(sql)?;
        Ok(r.flatten())
    }

    /// Salva la data del sidecar (`None` = sidecar non c'è o da rivedere). La foto deve essere già registrata:
    /// in silenzio non si perde niente, si dà errore.
    pub fn imposta_sidecar_visto(&mut self, percorso: &Path, mtime_ns: Option<i64>) -> Result<(), String> {
        let p = chiave(percorso)?;
        let n = self.conn.execute("UPDATE foto SET sidecar_mtime_ns = ?2 WHERE percorso = ?1", (&p, mtime_ns)).map_err(sql)?;
        if n == 0 {
            return Err(format!("foto non registrata: {p}"));
        }
        Ok(())
    }

    /// Quando una foto viene riscritta (D4 «Scrivi nei file») la sua impronta cambia: la riga di quel `percorso` passa
    /// dalla vecchia alla nuova, e le parole di `scritte` si uniscono a quelle già presenti con la nuova, in una sola
    /// transazione. Le altre righe con la vecchia impronta (la copia di sicurezza, D49) sono file non riscritti: restano
    /// com'erano, e con loro le parole della vecchia impronta, che si tolgono solo quando non ne resta nessuna.
    /// Le risposte del gusto si copiano sulla nuova impronta e restano anche sulla vecchia: non si cancellano mai.
    /// Va chiamata PRIMA di `registra` del file riscritto (`registra` poi aggiorna dimensione e data). È idempotente: se
    /// il percorso non è registrato con la vecchia impronta (già spostato, o mai registrato) non fa niente, così una
    /// ripetizione non fa tornare parole che l'utente ha tolto nel frattempo.
    /// ATTENZIONE: ogni tabella futura con una colonna `impronta` va aggiunta qui sotto; il test
    /// `tabelle_con_impronta_sono_tutte_gestite` fallisce finché non lo si fa.
    pub fn cambia_impronta(&mut self, percorso: &Path, vecchia: &str, nuova: &str) -> Result<(), String> {
        if vecchia == nuova {
            return Ok(()); // altrimenti il DELETE di `scritte` qui sotto toglierebbe tutto
        }
        let p = chiave(percorso)?;
        let tx = self.conn.transaction().map_err(sql)?;
        if tx.execute("UPDATE foto SET impronta = ?3 WHERE percorso = ?1 AND impronta = ?2", (&p, vecchia, nuova)).map_err(sql)? == 0 {
            return Ok(());
        }
        tx.execute("INSERT OR IGNORE INTO scritte (impronta, campo, valore) SELECT ?2, campo, valore FROM scritte WHERE impronta = ?1", (vecchia, nuova)).map_err(sql)?;
        tx.execute("DELETE FROM scritte WHERE impronta = ?1 AND NOT EXISTS (SELECT 1 FROM foto WHERE impronta = ?1)", [vecchia]).map_err(sql)?;
        tx.execute("INSERT OR IGNORE INTO impronte (impronta) VALUES (?1)", [nuova]).map_err(sql)?;
        copia_risposte(&tx, vecchia, nuova)?;
        // le parole riconosciute seguono la foto, se la nuova impronta non ha già le sue
        if tx.execute("INSERT OR IGNORE INTO analizzate (impronta, versione) SELECT ?2, versione FROM analizzate WHERE impronta = ?1", (vecchia, nuova)).map_err(sql)? == 1 {
            tx.execute("INSERT INTO riconosciute (impronta, voce, rifiutata) SELECT ?2, voce, rifiutata FROM riconosciute WHERE impronta = ?1 ORDER BY rowid", (vecchia, nuova)).map_err(sql)?;
        }
        for t in ["analizzate", "riconosciute"] {
            tx.execute(&format!("DELETE FROM {t} WHERE impronta = ?1 AND NOT EXISTS (SELECT 1 FROM foto WHERE impronta = ?1)"), [vecchia]).map_err(sql)?;
        }
        // le raccolte seguono la foto, allo stesso posto; la vecchia impronta esce solo quando nessun file la porta più
        tx.execute("INSERT OR IGNORE INTO raccolta_foto (raccolta, impronta, ordine) SELECT raccolta, ?2, ordine FROM raccolta_foto WHERE impronta = ?1", (vecchia, nuova)).map_err(sql)?;
        tx.execute("DELETE FROM raccolta_foto WHERE impronta = ?1 AND NOT EXISTS (SELECT 1 FROM foto WHERE impronta = ?1)", [vecchia]).map_err(sql)?;
        tx.commit().map_err(sql)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Le tabelle con una colonna `impronta` che `cambia_impronta` sa spostare. Chi aggiunge una tabella con
    /// quella colonna deve aggiornare `cambia_impronta` e poi questo elenco.
    const TABELLE_CON_IMPRONTA: &[&str] = &["analizzate", "foto", "impronte", "raccolta_foto", "riconosciute", "risposte", "scritte"];

    fn cartella(nome: &str) -> std::path::PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!("archivista-db-{nome}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap() // su Mac /var è un link a /private/var: `percorsi_di` restituisce la forma canonica
    }

    fn versione(db: &Db) -> i64 {
        db.conn.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap()
    }

    fn conta(db: &Db, tabella: &str) -> i64 {
        db.conn.query_row(&format!("SELECT COUNT(*) FROM {tabella}"), [], |r| r.get(0)).unwrap()
    }

    fn v(parole: &[&str]) -> Vec<String> {
        parole.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn migrazioni_da_zero_e_riapertura() {
        let d = cartella("migra");
        let f = d.join("cartella nuova/archivista.db"); // la cartella non c'è: si crea
        let foto = d.join("a.nef");
        std::fs::write(&foto, b"contenuto della foto").unwrap();
        {
            let mut db = Db::apri(&f).unwrap();
            assert_eq!(versione(&db), MIGRAZIONI.len() as i64);
            db.registra(&foto).unwrap();
            db.imposta_scritte("i1", "dc:subject", &v(&["mare"])).unwrap();
        }
        let db = Db::apri(&f).unwrap(); // se ripetesse la migrazione 1, CREATE TABLE fallirebbe
        assert_eq!(versione(&db), MIGRAZIONI.len() as i64);
        assert_eq!((conta(&db, "foto"), conta(&db, "scritte")), (1, 1));
        let wal: String = db.conn.pragma_query_value(None, "journal_mode", |r| r.get(0)).unwrap();
        assert_eq!(wal, "wal");
        let attesa: i64 = db.conn.pragma_query_value(None, "busy_timeout", |r| r.get(0)).unwrap();
        let fk: i64 = db.conn.pragma_query_value(None, "foreign_keys", |r| r.get(0)).unwrap();
        assert_eq!((attesa, fk), (5000, 1));
        drop(db); // su Windows la cartella non si toglie con il database ancora aperto
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn in_memoria_ha_lo_schema() {
        let db = Db::in_memoria().unwrap();
        assert_eq!(versione(&db), MIGRAZIONI.len() as i64);
        assert_eq!(conta(&db, "foto"), 0);
    }

    #[test]
    fn le_parole_riconosciute_valgono_per_una_versione_e_seguono_la_foto_riscritta() {
        let d = cartella("riconosciute");
        let foto = d.join("a.jpg");
        std::fs::write(&foto, b"prima").unwrap();
        let mut db = Db::in_memoria().unwrap();
        let i = db.registra(&foto).unwrap();
        let voci = vec![("natura.albero".to_string(), false), ("persona".to_string(), true)];
        assert_eq!(db.riconosciute(&i, "v1").unwrap(), None);
        db.imposta_riconosciute(&i, "v1", &voci).unwrap();
        assert_eq!(db.riconosciute(&i, "v1").unwrap(), Some(voci.clone()));
        assert_eq!(db.riconosciute(&i, "v2").unwrap(), None, "un dizionario nuovo rifà la foto");
        assert_eq!(db.gia_analizzata(&foto, &std::fs::metadata(&foto).unwrap(), "v1").unwrap(), Some(1), "la rifiutata non conta");
        let altro = d.join("b.jpg");
        std::fs::write(&altro, b"ritoccata").unwrap();
        assert_eq!(db.gia_analizzata(&foto, &std::fs::metadata(&altro).unwrap(), "v1").unwrap(), None, "il file è cambiato");
        // senza parole è comunque analizzata
        db.imposta_riconosciute("vuota", "v1", &[]).unwrap();
        assert_eq!(db.riconosciute("vuota", "v1").unwrap(), Some(vec![]));

        db.cambia_impronta(&foto, &i, "nuova").unwrap();
        assert_eq!(db.riconosciute("nuova", "v1").unwrap(), Some(voci));
        assert_eq!(db.riconosciute(&i, "v1").unwrap(), None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn database_piu_nuovo_si_rifiuta_senza_toccarlo() {
        let d = cartella("nuovo");
        let f = d.join("nuovo.db");
        {
            let c = Connection::open(&f).unwrap();
            c.execute_batch("CREATE TABLE futura (x); PRAGMA user_version = 99;").unwrap();
        }
        let prima = std::fs::read(&f).unwrap();
        let err = Db::apri(&f).err().expect("deve rifiutare");
        assert!(err.contains("più nuova"), "{err}");
        assert!(err.contains("nuovo.db"), "il messaggio dice quale file: {err}");
        assert_eq!(std::fs::read(&f).unwrap(), prima, "il file non si modifica");
        assert!(!d.join("nuovo.db-wal").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn file_non_sqlite_e_un_errore_e_non_si_sovrascrive() {
        let d = cartella("nonsql");
        let f = d.join("finto.db");
        let contenuto = "Questo non è un database SQLite: è un testo qualunque, abbastanza lungo da non sembrare un file vuoto o quasi. ".repeat(5);
        std::fs::write(&f, &contenuto).unwrap();
        let err = Db::apri(&f).err().expect("deve rifiutare");
        assert!(err.contains("finto.db"), "{err}");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), contenuto);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn registra_salta_la_rilettura_se_dimensione_e_data_sono_uguali() {
        let d = cartella("registra");
        let foto = d.join("a.nef");
        std::fs::write(&foto, vec![b'a'; 300]).unwrap();
        let mut db = Db::in_memoria().unwrap();
        let i1 = db.registra(&foto).unwrap();
        let t = std::fs::metadata(&foto).unwrap().modified().unwrap();
        let imposta_data = |t: SystemTime| std::fs::File::options().write(true).open(&foto).unwrap().set_modified(t).unwrap();

        // stesso peso, contenuto diverso, stessa data: la rilettura è saltata
        std::fs::write(&foto, vec![b'b'; 300]).unwrap();
        imposta_data(t);
        assert_ne!(crate::impronta::impronta(&foto).unwrap(), i1, "il file è davvero cambiato");
        assert_eq!(db.registra(&foto).unwrap(), i1);
        assert_eq!(db.impronta_di(&foto).unwrap(), Some(i1.clone()));

        // data cambiata: si ricalcola e la riga si aggiorna
        imposta_data(t + Duration::from_secs(1));
        let i2 = db.registra(&foto).unwrap();
        assert_ne!(i2, i1);
        assert_eq!(i2, crate::impronta::impronta(&foto).unwrap());
        assert_eq!(conta(&db, "foto"), 1, "una riga per file");

        // dimensione cambiata: si ricalcola anche con la stessa data
        std::fs::write(&foto, vec![b'b'; 301]).unwrap();
        imposta_data(t + Duration::from_secs(1));
        assert_ne!(db.registra(&foto).unwrap(), i2);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn registra_non_perde_la_data_del_sidecar() {
        let d = cartella("sidecar-registra");
        let foto = d.join("a.nef");
        std::fs::write(&foto, b"abc").unwrap();
        let mut db = Db::in_memoria().unwrap();
        assert!(db.imposta_sidecar_visto(&foto, Some(5)).is_err(), "foto non registrata");
        assert_eq!(db.sidecar_visto(&foto).unwrap(), None);
        db.registra(&foto).unwrap();
        assert_eq!(db.sidecar_visto(&foto).unwrap(), None, "registrata, sidecar mai visto");
        db.imposta_sidecar_visto(&foto, Some(1_234_567_890_123_456_789)).unwrap();
        std::fs::write(&foto, b"abcd").unwrap(); // cambia: l'impronta si rifà, la data del sidecar resta
        db.registra(&foto).unwrap();
        assert_eq!(db.sidecar_visto(&foto).unwrap(), Some(1_234_567_890_123_456_789));
        db.imposta_sidecar_visto(&foto, None).unwrap();
        assert_eq!(db.sidecar_visto(&foto).unwrap(), None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn spostata_stessa_impronta_copiata_due_percorsi() {
        let d = cartella("sposta");
        let contenuto: Vec<u8> = (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let (a, b, c) = (d.join("a.nef"), d.join("altra/b.NEF"), d.join("copia.nef"));
        std::fs::create_dir_all(d.join("altra")).unwrap();
        std::fs::write(&a, &contenuto).unwrap();
        let mut db = Db::in_memoria().unwrap();
        let i = db.registra(&a).unwrap();

        std::fs::rename(&a, &b).unwrap();
        assert_eq!(db.registra(&b).unwrap(), i, "spostata e rinominata: stessa foto");
        db.dimentica(&a).unwrap();
        assert_eq!(db.impronta_di(&a).unwrap(), None);
        assert_eq!(db.percorsi_di(&i).unwrap(), [b.to_str().unwrap()]);

        std::fs::copy(&b, &c).unwrap();
        assert_eq!(db.registra(&c).unwrap(), i);
        let mut attesi = vec![b.to_str().unwrap().to_string(), c.to_str().unwrap().to_string()];
        attesi.sort();
        assert_eq!(db.percorsi_di(&i).unwrap(), attesi);
        assert!(db.percorsi_di("altra-impronta").unwrap().is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn dimentica_non_tocca_le_scritte() {
        let d = cartella("dimentica");
        let a = d.join("a.nef");
        std::fs::write(&a, b"abc").unwrap();
        let mut db = Db::in_memoria().unwrap();
        let i = db.registra(&a).unwrap();
        db.imposta_scritte(&i, "dc:subject", &v(&["mare"])).unwrap();
        db.dimentica(&a).unwrap();
        db.dimentica(&a).unwrap(); // già tolta: non è un errore
        assert_eq!(db.scritte(&i, "dc:subject").unwrap(), ["mare"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn percorso_non_utf8_e_un_errore_chiaro() {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let p = std::path::Path::new(std::ffi::OsStr::from_bytes(b"/x/a\xffb.nef"));
            let mut db = Db::in_memoria().unwrap();
            assert!(db.registra(p).unwrap_err().contains("non UTF-8"));
            assert!(db.impronta_di(p).unwrap_err().contains("non UTF-8"));
            assert!(db.dimentica(p).is_err());
            assert_eq!(conta(&db, "foto"), 0);
        }
    }

    #[test]
    fn file_che_non_c_e_o_vuoto_e_un_errore_senza_riga() {
        let d = cartella("errori");
        let mut db = Db::in_memoria().unwrap();
        assert!(db.registra(&d.join("manca.nef")).unwrap_err().contains("manca.nef"));
        std::fs::write(d.join("vuoto.nef"), b"").unwrap();
        assert!(db.registra(&d.join("vuoto.nef")).is_err());
        assert_eq!(conta(&db, "foto"), 0);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn scritte_sostituite_e_lette() {
        let mut db = Db::in_memoria().unwrap();
        assert!(db.scritte("i1", "dc:subject").unwrap().is_empty());
        db.imposta_scritte("i1", "dc:subject", &v(&["mare", "barca", "alba"])).unwrap();
        db.imposta_scritte("i1", "lr:hierarchicalSubject", &v(&["luogo|mare"])).unwrap();
        db.imposta_scritte("i2", "dc:subject", &v(&["altro"])).unwrap();
        assert_eq!(db.scritte("i1", "dc:subject").unwrap(), ["alba", "barca", "mare"], "ordinate");
        db.imposta_scritte("i1", "dc:subject", &v(&["mare", "sole"])).unwrap();
        assert_eq!(db.scritte("i1", "dc:subject").unwrap(), ["mare", "sole"], "l'insieme si sostituisce");
        assert_eq!(db.scritte("i1", "lr:hierarchicalSubject").unwrap(), ["luogo|mare"], "altro campo intatto");
        assert_eq!(db.scritte("i2", "dc:subject").unwrap(), ["altro"], "altra foto intatta");
        db.imposta_scritte("i1", "dc:subject", &[]).unwrap();
        assert!(db.scritte("i1", "dc:subject").unwrap().is_empty());
    }

    #[test]
    fn scritte_con_valore_ripetuto_funziona_una_volta_sola() {
        let mut db = Db::in_memoria().unwrap();
        db.imposta_scritte("i1", "dc:subject", &v(&["mare", "mare", "alba"])).unwrap();
        assert_eq!(db.scritte("i1", "dc:subject").unwrap(), ["alba", "mare"]);
    }

    #[test]
    fn scritte_che_fallisce_a_meta_lascia_il_vecchio_insieme() {
        let mut db = Db::in_memoria().unwrap();
        db.imposta_scritte("i1", "dc:subject", &v(&["mare", "barca"])).unwrap();
        // un trigger fa fallire l'inserimento del valore «x», dopo che «a» è già dentro e il vecchio è già tolto
        db.conn.execute_batch("CREATE TRIGGER rifiuta BEFORE INSERT ON scritte WHEN NEW.valore = 'x' BEGIN SELECT RAISE(ABORT, 'no'); END;").unwrap();
        assert!(db.imposta_scritte("i1", "dc:subject", &v(&["a", "x", "b"])).is_err());
        assert_eq!(db.scritte("i1", "dc:subject").unwrap(), ["barca", "mare"], "nessuna modifica a metà");
    }

    #[test]
    fn cambia_impronta_sposta_il_file_riscritto_e_unisce() {
        let d = cartella("cambia");
        let (a, b) = (d.join("a.nef"), d.join("copia.nef"));
        std::fs::write(&a, b"abc").unwrap();
        std::fs::write(&b, b"abc").unwrap();
        let mut db = Db::in_memoria().unwrap();
        let vecchia = db.registra(&a).unwrap();
        assert_eq!(db.registra(&b).unwrap(), vecchia);
        db.imposta_scritte(&vecchia, "dc:subject", &v(&["x", "y"])).unwrap();
        db.imposta_scritte(&vecchia, "lr:hierarchicalSubject", &v(&["g|x"])).unwrap();
        db.imposta_scritte("nuova", "dc:subject", &v(&["y", "z"])).unwrap(); // ha già righe: si uniscono, senza errori di chiave
        db.imposta_scritte("altra", "dc:subject", &v(&["q"])).unwrap();
        let r = db.crea_raccolta("R").unwrap();
        db.aggiungi_a_raccolta(r, &v(&["altra", &vecchia]), None).unwrap();
        let in_raccolta = |db: &Db| db.foto_raccolta(r).unwrap().into_iter().map(|t| t.impronta).collect::<Vec<_>>();

        db.cambia_impronta(&a, &vecchia, "nuova").unwrap();
        assert_eq!(in_raccolta(&db), ["altra", &vecchia, "nuova"], "la copia resta, la riscritta entra allo stesso posto");
        assert_eq!(db.scritte("nuova", "dc:subject").unwrap(), ["x", "y", "z"]);
        assert_eq!(db.scritte("nuova", "lr:hierarchicalSubject").unwrap(), ["g|x"]);
        assert_eq!(db.scritte(&vecchia, "dc:subject").unwrap(), ["x", "y"], "la copia ha ancora la vecchia impronta e le sue parole");
        assert_eq!(db.scritte("altra", "dc:subject").unwrap(), ["q"], "le altre foto non si toccano");
        assert_eq!(db.percorsi_di(&vecchia).unwrap(), [b.to_str().unwrap()]);
        assert_eq!(db.percorsi_di("nuova").unwrap(), [a.to_str().unwrap()]);

        db.cambia_impronta(&b, &vecchia, "nuova").unwrap(); // riscritta anche la copia: non resta niente con la vecchia
        assert!(db.scritte(&vecchia, "dc:subject").unwrap().is_empty());
        assert!(db.scritte(&vecchia, "lr:hierarchicalSubject").unwrap().is_empty());
        assert!(db.percorsi_di(&vecchia).unwrap().is_empty());
        assert_eq!(db.percorsi_di("nuova").unwrap().len(), 2);
        assert_eq!(db.impronta_di(&a).unwrap().as_deref(), Some("nuova"));
        assert_eq!(in_raccolta(&db), ["altra", "nuova"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn cambia_impronta_uguale_non_fa_niente() {
        let mut db = Db::in_memoria().unwrap();
        db.imposta_scritte("i1", "dc:subject", &v(&["mare"])).unwrap();
        db.cambia_impronta(Path::new("/x/a.nef"), "i1", "i1").unwrap();
        assert_eq!(db.scritte("i1", "dc:subject").unwrap(), ["mare"]);
        db.cambia_impronta(Path::new("/x/a.nef"), "non-esiste", "i3").unwrap(); // niente da spostare: nessun errore
        assert_eq!(conta(&db, "scritte"), 1);
    }

    #[test]
    fn apertura_insieme_dello_stesso_file_nuovo_riesce_per_tutti() {
        let d = cartella("insieme");
        for giro in 0..30 {
            let f = d.join(format!("g{giro}.db"));
            let barriera = std::sync::Barrier::new(6);
            let esiti: Vec<Result<i64, String>> = std::thread::scope(|s| {
                let hs: Vec<_> = (0..6).map(|_| s.spawn(|| { barriera.wait(); Db::apri(&f).map(|db| versione(&db)) })).collect();
                hs.into_iter().map(|h| h.join().unwrap()).collect()
            });
            for e in esiti {
                assert_eq!(e.unwrap(), MIGRAZIONI.len() as i64, "giro {giro}");
            }
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn database_di_un_altro_programma_si_rifiuta_senza_toccarlo() {
        let d = cartella("fototag");
        let f = d.join("fototag.db");
        {
            // lo schema di FotoTag: `foto` esiste già con colonne diverse, user_version resta 0
            let c = Connection::open(&f).unwrap();
            c.execute_batch("CREATE TABLE cartelle (id INTEGER PRIMARY KEY, percorso TEXT); CREATE TABLE foto (id INTEGER PRIMARY KEY, cartella_id INTEGER, percorso TEXT UNIQUE, stato TEXT, impronta TEXT);").unwrap();
        }
        let prima = std::fs::read(&f).unwrap();
        let err = Db::apri(&f).err().expect("deve rifiutare");
        assert!(err.contains("non è di Archivista"), "messaggio chiaro, non «table foto already exists»: {err}");
        assert_eq!(std::fs::read(&f).unwrap(), prima, "il file non si modifica (nemmeno il passaggio a WAL)");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn cambia_impronta_lascia_la_copia_non_riscritta() {
        let d = cartella("cambia-copia");
        std::fs::create_dir_all(d.join("archivio")).unwrap();
        std::fs::create_dir_all(d.join("backup")).unwrap();
        let (a, bk) = (d.join("archivio/a.jpg"), d.join("backup/a.jpg"));
        let contenuto: Vec<u8> = (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect();
        std::fs::write(&a, &contenuto).unwrap();
        std::fs::write(&bk, &contenuto).unwrap();
        let mut db = Db::in_memoria().unwrap();
        let vecchia = db.registra(&a).unwrap();
        assert_eq!(db.registra(&bk).unwrap(), vecchia);
        db.imposta_scritte(&vecchia, "dc:subject", &v(&["mare"])).unwrap();

        // «Scrivi nei file» riscrive solo l'archivio
        let mut nuovo = contenuto.clone();
        nuovo[100] = 9;
        std::fs::write(&a, &nuovo).unwrap();
        std::fs::File::options().write(true).open(&a).unwrap().set_modified(SystemTime::now() + Duration::from_secs(5)).unwrap();
        let nuova = crate::impronta::impronta(&a).unwrap();
        assert_ne!(nuova, vecchia);
        db.cambia_impronta(&a, &vecchia, &nuova).unwrap();
        assert_eq!(db.registra(&a).unwrap(), nuova);

        assert_eq!(crate::impronta::impronta(&bk).unwrap(), vecchia);
        assert_eq!(db.registra(&bk).unwrap(), vecchia, "la copia non riscritta ha ancora la vecchia impronta");
        assert_eq!(db.percorsi_di(&vecchia).unwrap(), [bk.to_str().unwrap()]);
        assert_eq!(db.percorsi_di(&nuova).unwrap(), [a.to_str().unwrap()]);
        assert_eq!(db.scritte(&vecchia, "dc:subject").unwrap(), ["mare"], "la copia conserva le sue parole");
        assert_eq!(db.scritte(&nuova, "dc:subject").unwrap(), ["mare"]);
    }

    #[test]
    fn stesso_percorso_scritto_in_modi_diversi_e_una_riga_sola() {
        let d = cartella("grafie");
        let nfc = d.join("citt\u{e0}");
        std::fs::create_dir_all(nfc.join("sub")).unwrap();
        let x = nfc.join("x.jpg");
        std::fs::write(&x, b"contenuto della foto").unwrap();
        let mut db = Db::in_memoria().unwrap();
        let i = db.registra(&x).unwrap();
        // './' e '..' si semplificano sul testo; maiuscole e accenti scomposti sono nomi diversi per la chiave (vedi `chiave`)
        let grafie = vec![nfc.join("./x.jpg"), nfc.join("sub/../x.jpg"), nfc.join("sub/./../x.jpg")];
        for g in &grafie {
            assert_eq!(db.registra(g).unwrap(), i);
            assert_eq!(db.impronta_di(g).unwrap().as_deref(), Some(i.as_str()), "{}", g.display());
        }
        assert_eq!(conta(&db, "foto"), 1, "una riga per file");
        assert_eq!(db.percorsi_di(&i).unwrap().len(), 1, "nessuna copia fantasma");
        db.dimentica(grafie.last().unwrap()).unwrap();
        assert_eq!(conta(&db, "foto"), 0, "dimentica toglie il file, comunque sia scritto il percorso");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn dimentica_il_vecchio_nome_dopo_una_rinomina_solo_di_maiuscole() {
        let d = cartella("maiuscole");
        let (a, grande) = (d.join("a.jpg"), d.join("A.jpg"));
        std::fs::write(&a, b"contenuto della foto").unwrap();
        let mut db = Db::in_memoria().unwrap();
        let i = db.registra(&a).unwrap();
        std::fs::rename(&a, &grande).unwrap();
        db.registra(&grande).unwrap();
        db.dimentica(&a).unwrap(); // il vecchio nome non c'è più: tocca solo la sua riga
        assert_eq!(db.percorsi_di(&i).unwrap(), [grande.to_str().unwrap()]);
        assert_eq!(db.impronta_di(&grande).unwrap(), Some(i));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn la_chiave_non_dipende_dal_disco_ne_dai_link() {
        use std::os::unix::fs::symlink;
        let d = cartella("link");
        std::fs::create_dir_all(d.join("reale")).unwrap();
        std::fs::create_dir_all(d.join("orig")).unwrap();
        std::fs::create_dir_all(d.join("preferiti")).unwrap();
        symlink(d.join("reale"), d.join("link")).unwrap();
        std::fs::write(d.join("reale/x.jpg"), b"contenuto della foto").unwrap();
        std::fs::write(d.join("orig/a.jpg"), b"altra foto").unwrap();
        symlink(d.join("orig/a.jpg"), d.join("preferiti/a.jpg")).unwrap();
        let (x, a) = (d.join("link/x.jpg"), d.join("preferiti/a.jpg"));
        let mut db = Db::in_memoria().unwrap();
        let i = db.registra(&x).unwrap();
        let j = db.registra(&a).unwrap();
        // la riga porta il percorso come l'ha dato chi scansiona, non quello del bersaglio del link
        assert_eq!(db.percorsi_di(&i).unwrap(), [x.to_str().unwrap()]);
        assert_eq!(db.percorsi_di(&j).unwrap(), [a.to_str().unwrap()]);
        // disco staccato: la cartella dietro il link sparisce, il database risponde lo stesso (D157)
        std::fs::remove_dir_all(d.join("reale")).unwrap();
        assert_eq!(db.impronta_di(&x).unwrap(), Some(i.clone()));
        db.imposta_sidecar_visto(&x, Some(7)).unwrap();
        assert_eq!(db.sidecar_visto(&x).unwrap(), Some(7));
        db.dimentica(&x).unwrap();
        assert!(db.percorsi_di(&i).unwrap().is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn cambia_impronta_ripetuta_non_fa_tornare_le_parole_tolte() {
        let d = cartella("cambia-due-volte");
        let (a, b) = (d.join("a.jpg"), d.join("b.jpg"));
        std::fs::write(&a, b"abc").unwrap();
        std::fs::write(&b, b"abc").unwrap();
        let mut db = Db::in_memoria().unwrap();
        let vecchia = db.registra(&a).unwrap();
        db.registra(&b).unwrap();
        db.imposta_scritte(&vecchia, "dc:subject", &v(&["mare"])).unwrap();
        db.cambia_impronta(&a, &vecchia, "N").unwrap();
        db.imposta_scritte("N", "dc:subject", &[]).unwrap(); // l'utente toglie «mare»
        db.cambia_impronta(&a, &vecchia, "N").unwrap(); // stessa chiamata dopo un riavvio: `a` è già N
        assert!(db.scritte("N", "dc:subject").unwrap().is_empty());
        db.cambia_impronta(&d.join("sconosciuta.jpg"), &vecchia, "M").unwrap(); // percorso non registrato
        assert!(db.scritte("M", "dc:subject").unwrap().is_empty());
        assert_eq!(db.scritte(&vecchia, "dc:subject").unwrap(), ["mare"], "b ha ancora la vecchia");
        std::fs::remove_dir_all(&d).unwrap();
    }

    // solo unix: su Windows `set_modified` rifiuta la data 0 (1601), quindi lì il caso non si può preparare
    #[cfg(unix)]
    #[test]
    fn data_di_modifica_fuori_dai_limiti_non_ferma_la_registrazione() {
        let d = cartella("data-strana");
        let a = d.join("a.jpg");
        std::fs::write(&a, b"contenuto della foto").unwrap();
        let mut db = Db::in_memoria().unwrap();
        // 1601-01-01 è il FILETIME 0 che arriva da copie fatte da Windows
        let filetime_zero = UNIX_EPOCH - Duration::from_secs(11_644_473_600);
        std::fs::File::options().write(true).open(&a).unwrap().set_modified(filetime_zero).unwrap();
        let i = db.registra(&a).unwrap();
        assert_eq!(i, crate::impronta::impronta(&a).unwrap());
        assert_eq!(db.registra(&a).unwrap(), i, "la seconda volta salta la rilettura");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Promemoria per chi aggiunge una tabella: se ha una colonna `impronta`, `cambia_impronta` deve spostarne le righe.
    #[test]
    fn tabelle_con_impronta_sono_tutte_gestite() {
        let db = Db::in_memoria().unwrap();
        let mut st = db
            .conn
            .prepare("SELECT DISTINCT m.name FROM sqlite_master m, pragma_table_info(m.name) p WHERE m.type = 'table' AND p.name = 'impronta' ORDER BY m.name")
            .unwrap();
        let trovate: Vec<String> = st.query_map([], |r| r.get(0)).unwrap().collect::<Result<_, _>>().unwrap();
        let mut gestite: Vec<&str> = TABELLE_CON_IMPRONTA.to_vec();
        gestite.sort();
        assert_eq!(
            trovate, gestite,
            "una tabella ha la colonna `impronta`: aggiornala in Db::cambia_impronta e poi in TABELLE_CON_IMPRONTA (test di db.rs)"
        );
    }
}
