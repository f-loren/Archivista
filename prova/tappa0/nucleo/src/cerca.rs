//! Cerca per tema, i blocchi dei risultati e le raccolte (SPEC §4.6-4.8). Le parole di una foto sono quelle che
//! Archivista ha scritto nel suo sidecar (`scritte`, campo `dc:subject`) e quelle riconosciute dall'Analisi (`riconosciute`),
//! anche per le foto accanto a cui non si scrive, tranne le parole che l'utente ha tolto.
use crate::db::{sql, Db};
use crate::dizionario::{normale, Dizionario, Ricerca};
use crate::gusto::Risposta;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(serde::Serialize, Debug, Clone, PartialEq)]
pub struct Trovata {
    pub impronta: String,
    /// `None`: la foto non è più a nessun percorso noto (spostata fuori dall'archivio o cancellata).
    pub percorso: Option<String>,
}

#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Raccolta {
    pub id: i64,
    pub nome: String,
    pub foto: i64,
    pub creata: i64,
    pub ricerca: Option<String>,
}

/// Una ricerca con dentro parole mie: ognuna trova le foto col suo sì (SPEC §4.12) e, se è anche una voce del dizionario,
/// quelle che ce l'hanno.
#[derive(Debug, PartialEq)]
pub struct Domanda<'a> {
    pub ricerca: Ricerca<'a>,
    pub mie: Vec<(String, HashSet<&'a str>)>,
}

impl<'a> Domanda<'a> {
    /// `testo` è «a, b, c»: le parole confermate e quella che si sta scrivendo. Una parola mia vale intera, da sola fra le
    /// virgole («da stampare») o come unica parola fuori dal dizionario («mare calma»).
    pub fn leggi(diz: &'a Dizionario, testo: &str, parole_mie: &[String]) -> Domanda<'a> {
        let mia = |t: &str| parole_mie.iter().find(|p| normale(p) == normale(t)).cloned();
        let voci = |t: &str| {
            let mut r = diz.cerca(t);
            if r.libere.is_empty() && r.termini.len() == 1 { r.termini.remove(0) } else { HashSet::new() }
        };
        let pezzi: Vec<&str> = if mia(testo).is_some() { vec![testo] } else { testo.split(',').collect() };
        let (mut mie, mut resto): (Vec<(String, HashSet<&str>)>, Vec<&str>) = (vec![], vec![]);
        for t in pezzi {
            match mia(t) {
                Some(p) => mie.push((p, voci(t))),
                None => resto.push(t),
            }
        }
        let mut ricerca = diz.cerca(&resto.join(" "));
        ricerca.libere.retain(|l| mia(l).map(|p| mie.push((p, HashSet::new()))).is_none());
        mie.sort_by(|a, b| a.0.cmp(&b.0));
        mie.dedup_by(|a, b| a.0 == b.0);
        Domanda { ricerca, mie }
    }

    /// La parola mia, se si cerca solo quella: è il momento in cui si può rispondere e mostrare «Forse».
    pub fn sola_mia(&self) -> Option<&str> {
        match (&self.mie[..], self.ricerca.termini.len() + self.ricerca.libere.len()) {
            ([(p, _)], 0) => Some(p),
            _ => None,
        }
    }
}

/// Le parole di ogni foto (impronta): il suo primo percorso e le parole normalizzate.
type ParolePerFoto = BTreeMap<String, (Option<String>, Vec<String>)>;

/// I nomi (italiano e inglese) delle voci, scritti come nel sidecar e normalizzati.
fn nomi(diz: &Dizionario, voci: &HashSet<&str>) -> HashSet<String> {
    voci.iter().filter_map(|id| diz.voce(id)).flat_map(|v| [normale(&v.it), normale(&v.en)]).collect()
}

/// Un ramo dell'albero delle parole (D136): una famiglia con le sue voci che hanno foto, da quella che ne ha di più.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Ramo {
    pub nome: String,
    pub foto: usize,
    pub voci: Vec<(String, usize)>,
}

/// Le sottocartelle di un blocco (SPEC §5): una foto lì dentro appartiene alla cartella sopra.
const SOTTO: [&str; 4] = ["raw", "sviluppate", "scansione", "conversione"];

/// La cartella del blocco di una foto: quella che la contiene, saltando `raw/`, `sviluppate/`, `scansione/`, `conversione/`.
pub fn blocco_di(foto: &Path) -> PathBuf {
    let mut c = foto.parent().unwrap_or(Path::new("")).to_path_buf();
    while c.file_name().is_some_and(|n| SOTTO.contains(&n.to_string_lossy().to_lowercase().as_str())) {
        c.pop();
    }
    c
}

/// Le foto di un blocco (RAW, JPG, TIFF, anche nelle sottocartelle), in ordine di percorso.
pub fn foto_del_blocco(cartella: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut v = vec![];
    crate::importa::file_in(cartella, &mut v)?;
    v.retain(|p| crate::importa::e_raw(p) || matches!(crate::importa::estensione(p).as_str(), "jpg" | "jpeg" | "tif" | "tiff"));
    v.sort();
    Ok(v)
}

fn ora() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Un nome di raccolta finisce nel sidecar come `Serie|nome` (D103): niente `|` né virgole, che spezzerebbero la famiglia.
pub fn nome_raccolta(s: &str) -> Result<String, String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("Dai un nome alla raccolta".into());
    }
    if s.contains(['|', ',']) || s.chars().any(char::is_control) {
        return Err(format!("«{s}»: il nome di una raccolta non può avere | o virgole"));
    }
    if s.chars().count() > 100 {
        return Err("Il nome è troppo lungo: al massimo 100 caratteri".into());
    }
    Ok(s.to_string())
}

impl Db {
    /// Le foto che hanno una voce di ogni termine (o una voce sotto) e ogni parola libera, in ordine di percorso.
    /// Una ricerca vuota non trova niente.
    pub fn cerca(&self, diz: &Dizionario, d: &Domanda) -> Result<Vec<Trovata>, String> {
        let r = &d.ricerca;
        if r.termini.is_empty() && r.libere.is_empty() && d.mie.is_empty() {
            return Ok(vec![]);
        }
        let termini: Vec<HashSet<String>> = r.termini.iter().map(|t| nomi(diz, t)).collect();
        let mut mie = vec![]; // per ogni parola mia: le foto col sì e i nomi della voce omonima
        for (p, voci) in &d.mie {
            let si: HashSet<String> = self.risposte_di(p)?.into_iter().filter(|(_, r)| *r == Risposta::Si).map(|(i, _)| i).collect();
            mie.push((si, nomi(diz, voci)));
        }
        let mut per_foto = self.parole_per_foto(diz)?;
        for imp in mie.iter().flat_map(|(si, _)| si) {
            if !per_foto.contains_key(imp) {
                per_foto.insert(imp.clone(), (self.percorsi_di(imp)?.into_iter().next(), vec![]));
            }
        }
        let mut v: Vec<Trovata> = per_foto
            .into_iter()
            .filter(|(imp, (_, ha))| {
                termini.iter().all(|t| ha.iter().any(|p| t.contains(p)))
                    && r.libere.iter().all(|l| ha.iter().any(|p| p.split(' ').any(|w| w == l)))
                    && mie.iter().all(|(si, voce)| si.contains(imp) || ha.iter().any(|p| voce.contains(p)))
            })
            .map(|(impronta, (percorso, _))| Trovata { impronta, percorso })
            .collect();
        // una cartella spostata o rinominata lascia nel database anche i percorsi vecchi: si mostra il primo che esiste
        for t in &mut v {
            let percorsi = self.percorsi_di(&t.impronta)?;
            if percorsi.len() > 1 {
                t.percorso = percorsi.iter().find(|p| Path::new(p).exists()).or(percorsi.first()).cloned();
            }
        }
        v.sort_by(|a, b| a.percorso.cmp(&b.percorso));
        Ok(v)
    }

    /// L'albero delle parole (D136): solo i rami con foto. Il numero di una voce è quello che troverebbe cercandola.
    pub fn albero(&self, diz: &Dizionario) -> Result<Vec<Ramo>, String> {
        let mut foto_con: HashMap<String, HashSet<usize>> = HashMap::new(); // parola → quali foto
        for (i, (_, ha)) in self.parole_per_foto(diz)?.into_values().enumerate() {
            for p in ha {
                foto_con.entry(p).or_default().insert(i);
            }
        }
        let conta = |nome: &str| -> usize {
            let r = diz.cerca(nome);
            let nomi: HashSet<String> = r.termini.iter().flat_map(|t| nomi(diz, t)).collect();
            nomi.iter().filter_map(|n| foto_con.get(n)).flatten().collect::<HashSet<_>>().len()
        };
        let mut rami = vec![];
        for capo in diz.voci().iter().filter(|v| v.scrivi && v.padre.is_none()) {
            // le voci che nessuna foto ha si saltano; una sopra («pianta») si trova cercando quelle sotto
            let mut voci: Vec<(String, usize)> = diz
                .voci()
                .iter()
                .filter(|v| v.scrivi && v.id != capo.id && diz.sotto(&v.id, &capo.id))
                .filter(|v| [&v.it, &v.en].iter().any(|n| foto_con.contains_key(&normale(n))))
                .map(|v| (v.it.clone(), conta(&v.it)))
                .collect();
            voci.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            let foto = conta(&capo.it);
            if foto > 0 {
                rami.push(Ramo { nome: capo.it.clone(), foto, voci });
            }
        }
        rami.sort_by(|a, b| b.foto.cmp(&a.foto).then(a.nome.cmp(&b.nome)));
        Ok(rami)
    }

    // shortcut: legge tutte le parole scritte a ogni ricerca; se sopra le 80.000 foto supera i 2 s del criterio 20, un indice per parola.
    fn parole_per_foto(&self, diz: &Dizionario) -> Result<ParolePerFoto, String> {
        let mut st = self
            .conn
            .prepare(
                "SELECT s.impronta, s.valore, (SELECT MIN(f.percorso) FROM foto f WHERE f.impronta = s.impronta)
                 FROM scritte s WHERE s.campo = 'dc:subject'",
            )
            .map_err(sql)?;
        let mut per_foto = ParolePerFoto::new();
        for riga in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?))).map_err(sql)? {
            let (imp, valore, percorso) = riga.map_err(sql)?;
            let e = per_foto.entry(imp).or_insert((percorso, vec![]));
            e.1.push(normale(&valore));
        }
        // le riconosciute di un file che non c'è più (ritoccato, quindi con un'altra impronta) non sono una foto da mostrare
        let mut st = self
            .conn
            .prepare(
                "SELECT r.impronta, r.voce, f.percorso FROM riconosciute r
                 JOIN (SELECT impronta, MIN(percorso) AS percorso FROM foto GROUP BY impronta) f ON f.impronta = r.impronta
                 WHERE NOT r.rifiutata",
            )
            .map_err(sql)?;
        for riga in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))).map_err(sql)? {
            let (imp, voce, percorso) = riga.map_err(sql)?;
            if let Some(v) = diz.voce(&voce) {
                per_foto.entry(imp).or_insert((Some(percorso), vec![])).1.push(normale(&v.it));
            }
        }
        Ok(per_foto)
    }

    /// Le raccolte, dalla più recente.
    pub fn raccolte(&self) -> Result<Vec<Raccolta>, String> {
        let mut st = self
            .conn
            .prepare(
                "SELECT r.id, r.nome, (SELECT COUNT(*) FROM raccolta_foto f WHERE f.raccolta = r.id), r.creata, r.ricerca
                 FROM raccolte r ORDER BY r.creata DESC, r.id DESC",
            )
            .map_err(sql)?;
        let v = st
            .query_map([], |r| Ok(Raccolta { id: r.get(0)?, nome: r.get(1)?, foto: r.get(2)?, creata: r.get(3)?, ricerca: r.get(4)? }))
            .map_err(sql)?
            .collect::<Result<_, _>>()
            .map_err(sql)?;
        Ok(v)
    }

    pub fn raccolta(&self, id: i64) -> Result<Raccolta, String> {
        self.raccolte()?.into_iter().find(|r| r.id == id).ok_or_else(|| "la raccolta non c'è più".to_string())
    }

    /// Maiuscole e minuscole non contano, anche accentate (NOCASE di SQLite conosce solo l'ASCII).
    fn nome_libero(&self, nome: &str, tranne: i64) -> Result<(), String> {
        let mut st = self.conn.prepare("SELECT nome FROM raccolte WHERE id != ?1").map_err(sql)?;
        let altri = st.query_map([tranne], |r| r.get::<_, String>(0)).map_err(sql)?.collect::<Result<Vec<_>, _>>().map_err(sql)?;
        match altri.iter().any(|a| a.to_lowercase() == nome.to_lowercase()) {
            true => Err(format!("C'è già una raccolta «{nome}»")),
            false => Ok(()),
        }
    }

    pub fn crea_raccolta(&mut self, nome: &str) -> Result<i64, String> {
        let nome = nome_raccolta(nome)?;
        self.nome_libero(&nome, -1)?;
        self.conn.execute("INSERT INTO raccolte (nome, creata) VALUES (?1, ?2)", (&nome, ora())).map_err(sql)?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Aggiunge in fondo le foto che non ci sono già; restituisce quante sono entrate. `ricerca`: il testo della
    /// ricerca per tema da cui vengono; la raccolta tiene la prima (SPEC §4.8).
    pub fn aggiungi_a_raccolta(&mut self, id: i64, impronte: &[String], ricerca: Option<&str>) -> Result<usize, String> {
        let tx = self.conn.transaction().map_err(sql)?;
        if tx.execute("UPDATE raccolte SET ricerca = COALESCE(ricerca, ?2) WHERE id = ?1", (id, ricerca.filter(|r| !r.trim().is_empty()))).map_err(sql)? == 0 {
            return Err("la raccolta non c'è più".into());
        }
        let mut n = 0;
        {
            let mut ins = tx
                .prepare(
                    "INSERT OR IGNORE INTO raccolta_foto (raccolta, impronta, ordine)
                     VALUES (?1, ?2, (SELECT COALESCE(MAX(ordine), 0) + 1 FROM raccolta_foto WHERE raccolta = ?1))",
                )
                .map_err(sql)?;
            for i in impronte {
                n += ins.execute((id, i)).map_err(sql)?;
            }
        }
        tx.commit().map_err(sql)?;
        Ok(n)
    }

    /// Le foto della raccolta nell'ordine dato dall'utente.
    pub fn foto_raccolta(&self, id: i64) -> Result<Vec<Trovata>, String> {
        let mut st = self
            .conn
            .prepare(
                "SELECT r.impronta, (SELECT MIN(f.percorso) FROM foto f WHERE f.impronta = r.impronta)
                 FROM raccolta_foto r WHERE r.raccolta = ?1 ORDER BY r.ordine",
            )
            .map_err(sql)?;
        let v = st.query_map([id], |r| Ok(Trovata { impronta: r.get(0)?, percorso: r.get(1)? })).map_err(sql)?.collect::<Result<_, _>>().map_err(sql)?;
        Ok(v)
    }

    /// Il nuovo ordine: le stesse foto della raccolta, nessuna in più né in meno.
    pub fn ordina_raccolta(&mut self, id: i64, impronte: &[String]) -> Result<(), String> {
        let ora: HashSet<String> = self.foto_raccolta(id)?.into_iter().map(|t| t.impronta).collect();
        let nuovo: HashSet<String> = impronte.iter().cloned().collect();
        if ora != nuovo || nuovo.len() != impronte.len() {
            return Err("la raccolta è cambiata intanto: riaprila e rifai l'ordine".into());
        }
        let tx = self.conn.transaction().map_err(sql)?;
        for (i, imp) in impronte.iter().enumerate() {
            tx.execute("UPDATE raccolta_foto SET ordine = ?3 WHERE raccolta = ?1 AND impronta = ?2", (id, imp, i as i64 + 1)).map_err(sql)?;
        }
        tx.commit().map_err(sql)
    }

    /// Toglie le foto dalla raccolta; le foto restano dove sono.
    pub fn togli_da_raccolta(&mut self, id: i64, impronte: &[String]) -> Result<(), String> {
        let tx = self.conn.transaction().map_err(sql)?;
        for i in impronte {
            tx.execute("DELETE FROM raccolta_foto WHERE raccolta = ?1 AND impronta = ?2", (id, i)).map_err(sql)?;
        }
        tx.commit().map_err(sql)
    }

    pub fn rinomina_raccolta(&mut self, id: i64, nome: &str) -> Result<(), String> {
        let nome = nome_raccolta(nome)?;
        self.nome_libero(&nome, id)?;
        match self.conn.execute("UPDATE raccolte SET nome = ?2 WHERE id = ?1", (id, &nome)).map_err(sql)? {
            0 => Err("la raccolta non c'è più".into()),
            _ => Ok(()),
        }
    }

    /// Elimina la raccolta, non le foto.
    pub fn elimina_raccolta(&mut self, id: i64) -> Result<(), String> {
        self.conn.execute("DELETE FROM raccolte WHERE id = ?1", [id]).map_err(sql)?;
        Ok(())
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn diz() -> Dizionario {
        Dizionario::leggi(include_str!("../../../../Risorse/dizionario.json")).unwrap()
    }

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    /// Tre foto con parole già scritte; una non ha percorso (non registrata).
    fn db() -> Db {
        let mut db = Db::in_memoria().unwrap();
        for (imp, percorso, parole) in [
            ("i1", Some("/a/2025-01-02 Bosco/sviluppate/1.jpg"), &["bianco e nero", "quercia"][..]),
            ("i2", Some("/a/2025-03-04 Mare/sviluppate/2.jpg"), &["mare", "barca", "Mia parola"][..]),
            ("i3", None, &["quercia"][..]),
        ] {
            if let Some(p) = percorso {
                db.conn.execute("INSERT INTO foto (percorso, impronta, dimensione, mtime_ns) VALUES (?1, ?2, 1, 1)", (p, imp)).unwrap();
            }
            db.imposta_scritte(imp, "dc:subject", &v(parole)).unwrap();
        }
        db
    }

    fn trova(db: &Db, testo: &str) -> Vec<String> {
        let d = diz();
        let mie: Vec<String> = db.parole_mie().unwrap().into_iter().map(|p| p.parola).collect();
        db.cerca(&d, &Domanda::leggi(&d, testo, &mie)).unwrap().into_iter().map(|t| t.impronta).collect()
    }

    #[test]
    fn tutte_le_parole_famiglie_e_lingue() {
        let db = db();
        assert_eq!(trova(&db, "quercia"), ["i3", "i1"]); // senza percorso in testa: None viene prima
        assert_eq!(trova(&db, "bianco e nero natura"), ["i1"]); // la quercia sta sotto natura
        assert_eq!(trova(&db, "bianco e nero mare"), Vec::<String>::new());
        assert_eq!(trova(&db, "sea"), ["i2"]); // l'inglese della stessa voce
        assert_eq!(trova(&db, "mia"), ["i2"]); // parola fuori dal dizionario: cerca fra le parole scritte (parole mie)
        assert_eq!(trova(&db, ""), Vec::<String>::new());
    }

    #[test]
    fn una_parola_mia_trova_le_foto_col_si() {
        let (mut db, d) = (db(), diz());
        db.conn.execute("INSERT INTO foto (percorso, impronta, dimensione, mtime_ns) VALUES ('/a/5.jpg', 'i5', 1, 1)", []).unwrap();
        let si = |db: &mut Db, p: &str, i: &str, r| db.rispondi(p, &[(i.to_string(), Some(r))]).unwrap();
        si(&mut db, "Da stampare", "i2", Risposta::Si);
        si(&mut db, "Da stampare", "i1", Risposta::Dubbio);
        si(&mut db, "Da stampare", "i5", Risposta::Si); // senza altre parole
        si(&mut db, "calma", "i2", Risposta::Si);
        si(&mut db, "mare", "i5", Risposta::Si); // anche nel dizionario: si sommano
        assert_eq!(trova(&db, "da stampare"), ["i2", "i5"]);
        assert_eq!(trova(&db, "calma, da stampare"), ["i2"]);
        assert_eq!(trova(&db, "barca, da stampare"), ["i2"]);
        assert_eq!(trova(&db, "barca calma"), ["i2"], "anche senza virgola");
        assert_eq!(trova(&db, "mare"), ["i2", "i5"]);
        assert_eq!(trova(&db, "quercia, calma"), Vec::<String>::new());
        let mie = v(&["Da stampare", "calma", "mare"]);
        let sola = |t: &str| Domanda::leggi(&d, t, &mie).sola_mia().map(str::to_string);
        assert_eq!(sola("dà STAMPARE,").as_deref(), Some("Da stampare"));
        assert_eq!(sola("calma").as_deref(), Some("calma"));
        assert_eq!(sola("mare").as_deref(), Some("mare"));
        assert_eq!((sola("calma, barca"), sola("calma, mare"), sola("barca"), sola("")), (None, None, None, None));
    }

    #[test]
    fn l_albero_ha_solo_i_rami_con_foto_e_conta_come_la_ricerca() {
        let db = db();
        let rami = db.albero(&diz()).unwrap();
        let natura = rami.iter().find(|r| r.nome == "natura").unwrap();
        assert_eq!(natura.foto, trova(&db, "natura").len());
        assert!(natura.voci.contains(&("quercia".into(), 2)), "{natura:?}");
        assert!(natura.voci.iter().all(|(p, n)| *n == trova(&db, p).len()), "{natura:?}");
        assert!(rami.iter().all(|r| r.nome != "cibo"), "{rami:?}");
    }

    #[test]
    fn trova_le_riconosciute_ma_non_le_rifiutate() {
        let (mut db, d) = (db(), diz());
        let id = |it: &str| d.voci().iter().find(|v| v.scrivi && v.it == it).unwrap().id.clone();
        db.conn.execute("INSERT INTO foto (percorso, impronta, dimensione, mtime_ns) VALUES ('/a/4.jpg', 'i4', 1, 1)", []).unwrap();
        db.imposta_riconosciute("i4", "v", &[(id("quercia"), false), (id("mare"), true), ("voce tolta dal dizionario".into(), false)]).unwrap();
        db.imposta_riconosciute("i2", "v", &[(id("quercia"), false)]).unwrap(); // si somma alle scritte
        db.imposta_riconosciute("senza file", "v", &[(id("quercia"), false)]).unwrap();
        assert_eq!(trova(&db, "quercia"), ["i3", "i1", "i2", "i4"]);
        assert_eq!(trova(&db, "natura"), trova(&db, "quercia"));
        assert_eq!(trova(&db, "mare"), ["i2"]);
        assert_eq!(trova(&db, "mare quercia"), ["i2"]);
    }

    #[test]
    fn percorso_mancante_resta_none() {
        let d = diz();
        let t = db().cerca(&d, &Domanda::leggi(&d, "quercia", &[])).unwrap();
        assert_eq!(t[0], Trovata { impronta: "i3".into(), percorso: None });
        assert_eq!(t[1].percorso.as_deref(), Some("/a/2025-01-02 Bosco/sviluppate/1.jpg"));
    }

    #[test]
    fn blocco_salta_le_sottocartelle() {
        assert_eq!(blocco_di(Path::new("/a/2025-01-02 Bosco/sviluppate/1.jpg")), Path::new("/a/2025-01-02 Bosco"));
        assert_eq!(blocco_di(Path::new("/a/2025-01-02 Bosco/1.jpg")), Path::new("/a/2025-01-02 Bosco"));
        assert_eq!(blocco_di(Path::new("/a/B/scansione/x/conversione/1.tif")), Path::new("/a/B/scansione/x"));
    }

    #[test]
    fn raccolta_dall_inizio_alla_fine() {
        let mut db = db();
        let id = db.crea_raccolta("  Boschi ").unwrap();
        assert_eq!(db.crea_raccolta("boschi").unwrap_err(), "C'è già una raccolta «boschi»");
        assert!(db.crea_raccolta("a|b").is_err());
        assert_eq!(db.aggiungi_a_raccolta(id, &v(&["i1", "i2"]), Some("quercia")).unwrap(), 2);
        assert_eq!(db.aggiungi_a_raccolta(id, &v(&["i2", "i3"]), Some("mare")).unwrap(), 1); // i2 c'è già
        let r = db.raccolta(id).unwrap();
        assert_eq!((r.nome.as_str(), r.foto, r.ricerca.as_deref()), ("Boschi", 3, Some("quercia"))); // tiene la prima ricerca
        let ordine = |db: &Db| db.foto_raccolta(id).unwrap().into_iter().map(|t| t.impronta).collect::<Vec<_>>();
        assert_eq!(ordine(&db), ["i1", "i2", "i3"]);
        db.ordina_raccolta(id, &v(&["i3", "i1", "i2"])).unwrap();
        assert_eq!(ordine(&db), ["i3", "i1", "i2"]);
        assert!(db.ordina_raccolta(id, &v(&["i3", "i1"])).is_err()); // ne manca una
        assert!(db.ordina_raccolta(id, &v(&["i3", "i1", "i1"])).is_err());
        db.togli_da_raccolta(id, &v(&["i1"])).unwrap();
        assert_eq!(ordine(&db), ["i3", "i2"]);
        db.aggiungi_a_raccolta(id, &v(&["i1"]), None).unwrap();
        assert_eq!(ordine(&db), ["i3", "i2", "i1"]); // rientra in fondo
        let altra = db.crea_raccolta("Mare").unwrap();
        assert!(db.rinomina_raccolta(id, "MARE").is_err());
        db.rinomina_raccolta(id, "Boschi d'inverno").unwrap();
        db.rinomina_raccolta(id, "boschi d'inverno").unwrap(); // solo maiuscole: è la stessa
        let citta = db.crea_raccolta("Città").unwrap();
        assert!(db.crea_raccolta("CITTÀ").is_err()); // anche con l'accento
        db.elimina_raccolta(citta).unwrap();
        assert_eq!(db.raccolte().unwrap().iter().map(|r| r.id).collect::<Vec<_>>(), [altra, id]);
        db.elimina_raccolta(id).unwrap();
        assert!(db.foto_raccolta(id).unwrap().is_empty());
        assert!(db.aggiungi_a_raccolta(id, &v(&["i1"]), None).is_err());
    }
}
