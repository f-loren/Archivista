//! Parole mie e passata (SPEC §4.12, D112-D116): l'app impara il gusto dell'utente dagli esempi col sì e col no.
//! Le impronte di `ordina` sono i vettori SigLIP già normalizzati; niente modello in più, niente rete (D2).
//! Le risposte stanno nel database, legate all'impronta del file (`crate::impronta`): seguono la foto spostata o rinominata.
use crate::db::{chiave, sql, Db};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Da quanti sì partono le proposte (D115).
pub const SI_MINIMI: usize = 3;

fn media(v: &[&[f32]]) -> Option<Vec<f32>> {
    let n = v.first()?.len();
    let mut m = vec![0f32; n];
    for x in v {
        m.iter_mut().zip(x.iter()).for_each(|(a, b)| *a += b);
    }
    Some(m)
}

fn coseno(a: &[f32], b: &[f32]) -> f32 {
    let n = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() / (n(a) * n(b))
}

/// Punteggio di ogni candidata: somiglianza alla media dei sì meno somiglianza alla media dei no (D115).
/// Restituisce gli indici delle candidate dal più alto al più basso; vuoto se i sì sono meno di SI_MINIMI.
pub fn ordina(candidate: &[&[f32]], si: &[&[f32]], no: &[&[f32]]) -> Vec<(usize, f32)> {
    if si.len() < SI_MINIMI {
        return vec![];
    }
    let ms = media(si).unwrap();
    let mn = media(no);
    let mut r: Vec<(usize, f32)> = candidate
        .iter()
        .enumerate()
        .map(|(i, v)| (i, coseno(v, &ms) - mn.as_ref().map_or(0.0, |m| coseno(v, m))))
        .collect();
    r.sort_by(|a, b| b.1.total_cmp(&a.1));
    r
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Passata {
    pub cartella: String,
    pub parola: String,
    pub data: String,
    pub viste: usize,
    pub si: usize,
    pub no: usize,
    /// Quante foto ricevono un sì o un no mentre erano fra le proposte, e quante di queste il sì (criterio 23).
    pub proposte_giudicate: usize,
    pub proposte_si: usize,
    pub interrotta: bool,
}

/// Il dubbio si registra ma non insegna (D126).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Risposta { Si, No, Dubbio }

/// Lo stato di oggi, come lo legge la schermata: per parola, percorso della foto → risposta.
#[derive(Serialize, Default, Debug)]
pub struct Registro {
    pub esempi: BTreeMap<String, BTreeMap<String, Risposta>>,
    pub passate: Vec<Passata>,
}

/// Cosa scrivere nei sidecar: le foto giudicate che ci sono, con le loro parole col sì (vuote = nessuna più),
/// e gli errori (foto col sì che non si trovano, file che non si leggono).
#[derive(Debug, Default, PartialEq)]
pub struct DaScrivere {
    pub foto: BTreeMap<PathBuf, Vec<String>>,
    pub errori: Vec<String>,
}

/// L'ultima risposta di ogni coppia (foto, parola): l'ultima arrivata, anche se l'orologio nel frattempo è tornato indietro.
const ULTIME: &str = "SELECT impronta, parola, risposta FROM risposte WHERE id IN (SELECT MAX(id) FROM risposte GROUP BY impronta, parola)";

impl Db {
    /// Un giudizio sulla foto per la parola: sì, no, dubbio, o None per toglierlo. Si aggiunge un evento datato (D123).
    pub fn giudica(&mut self, parola: &str, foto: &Path, valore: Option<Risposta>) -> Result<(), String> {
        let impronta = self.registra(foto)?;
        let risposta = match valore {
            Some(Risposta::Si) => "si",
            Some(Risposta::No) => "no",
            Some(Risposta::Dubbio) => "dubbio",
            None => "tolto",
        };
        let ora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        self.conn
            .execute("INSERT INTO risposte (impronta, parola, risposta, quando) VALUES (?1, ?2, ?3, ?4)", (impronta, parola, risposta, ora))
            .map_err(sql)?;
        Ok(())
    }

    pub fn chiudi_passata(&mut self, p: &Passata) -> Result<(), String> {
        let n = |x: usize| x as i64;
        self.conn
            .execute(
                "INSERT INTO passate (cartella, parola, data, viste, si, no, proposte_giudicate, proposte_si, interrotta)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                (&p.cartella, &p.parola, &p.data, n(p.viste), n(p.si), n(p.no), n(p.proposte_giudicate), n(p.proposte_si), p.interrotta),
            )
            .map_err(sql)?;
        Ok(())
    }

    /// Righe (impronta, parola, risposta, percorso noto); il percorso manca se la foto non ha più nessuna riga.
    fn stato(&self) -> Result<Vec<(String, String, String, Option<String>)>, String> {
        let q = format!("SELECT r.impronta, r.parola, r.risposta, f.percorso FROM ({ULTIME}) r LEFT JOIN foto f ON f.impronta = r.impronta");
        let mut st = self.conn.prepare(&q).map_err(sql)?;
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map_err(sql)?.collect::<Result<_, _>>().map_err(sql)?;
        Ok(v)
    }

    pub fn gusto(&self) -> Result<Registro, String> {
        let mut r = Registro::default();
        for (_, parola, risposta, percorso) in self.stato()? {
            let es = r.esempi.entry(parola).or_default(); // la parola resta nell'elenco anche senza foto giudicate
            let valore = match risposta.as_str() {
                "si" => Risposta::Si,
                "no" => Risposta::No,
                "dubbio" => Risposta::Dubbio,
                _ => continue, // «tolto»
            };
            if let Some(p) = percorso {
                es.insert(p, valore);
            }
        }
        let mut st = self.conn.prepare("SELECT cartella, parola, data, viste, si, no, proposte_giudicate, proposte_si, interrotta FROM passate ORDER BY id").map_err(sql)?;
        let n = |x: i64| x as usize;
        r.passate = st
            .query_map([], |x| {
                Ok(Passata { cartella: x.get(0)?, parola: x.get(1)?, data: x.get(2)?, viste: n(x.get(3)?), si: n(x.get(4)?), no: n(x.get(5)?),
                    proposte_giudicate: n(x.get(6)?), proposte_si: n(x.get(7)?), interrotta: x.get(8)? })
            })
            .map_err(sql)?
            .collect::<Result<_, _>>()
            .map_err(sql)?;
        Ok(r)
    }

    pub fn da_scrivere(&mut self) -> Result<DaScrivere, String> {
        // prima si guarda cosa c'è adesso ai percorsi noti: uno può avere un file riscritto o un'altra foto
        let noti: Vec<String> = self.conn.prepare("SELECT percorso FROM foto").and_then(|mut st| st.query_map([], |r| r.get(0))?.collect()).map_err(sql)?;
        let mut esito = DaScrivere::default();
        let mut illeggibili = BTreeSet::new();
        for p in noti {
            if Path::new(&p).is_file() {
                if let Err(e) = self.registra(Path::new(&p)) {
                    esito.errori.push(e);
                    illeggibili.insert(p);
                }
            }
        }
        let mut perse: BTreeMap<String, String> = BTreeMap::new(); // impronta col sì → un suo vecchio percorso
        let mut trovate = BTreeSet::new();
        for (impronta, parola, risposta, percorso) in self.stato()? {
            let Some(p) = percorso.filter(|p| !illeggibili.contains(p)) else { continue };
            if Path::new(&p).is_file() {
                trovate.insert(impronta);
                let v = esito.foto.entry(PathBuf::from(chiave(Path::new(&p))?)).or_default();
                if risposta == "si" {
                    v.push(parola);
                }
            } else if risposta == "si" {
                perse.insert(impronta, p);
            }
        }
        esito.foto.values_mut().for_each(|v| v.sort());
        esito.errori.extend(perse.into_iter().filter(|(i, _)| !trovate.contains(i)).map(|(_, p)| format!("{p}: la foto non c'è")));
        Ok(esito)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn ordina_mette_in_cima_cio_che_somiglia_ai_si_e_non_ai_no() {
        let a = [1.0, 0.0, 0.0];
        let a2 = [0.9, 0.1, 0.0];
        let b = [0.0, 1.0, 0.0];
        let c = [0.0, 0.0, 1.0];
        // meno di 3 sì: nessuna proposta
        assert!(ordina(&[&a2], &[&a, &a], &[]).is_empty());
        let r = ordina(&[&b, &a2, &c], &[&a, &a, &a2], &[]);
        assert_eq!(r[0].0, 1);
        // un no vicino a c spinge c in fondo, sotto b
        let r = ordina(&[&c, &b], &[&a, &a, &a2], &[&c]);
        assert_eq!(r.iter().map(|x| x.0).collect::<Vec<_>>(), vec![1, 0]);
    }

    /// Cartella temporanea con foto finte diverse fra loro; il database sta accanto.
    fn prova(nome: &str) -> (PathBuf, Db) {
        let d = std::env::temp_dir().join(format!("archivista-gusto-{nome}-{}", std::process::id()));
        std::fs::create_dir_all(d.join("altrove")).unwrap();
        let db = Db::apri(&d.join("dati/a.db")).unwrap();
        (PathBuf::from(chiave(&d).unwrap()), db)
    }

    fn scrivi(f: &Path, contenuto: &str) {
        std::fs::write(f, contenuto).unwrap();
    }

    fn si_di(db: &Db, parola: &str) -> Vec<(String, Risposta)> {
        db.gusto().unwrap().esempi[parola].iter().map(|(p, v)| (p.clone(), *v)).collect()
    }

    fn eventi(db: &Db) -> i64 {
        db.conn.query_row("SELECT COUNT(*) FROM risposte", [], |r| r.get(0)).unwrap()
    }

    fn t(p: &Path) -> String {
        p.to_str().unwrap().to_string()
    }

    #[test]
    fn i_giudizi_seguono_la_foto_e_non_si_cancellano() {
        let (d, mut db) = prova("segue");
        let (a, b) = (d.join("a.jpg"), d.join("altrove").join("b.jpg"));
        scrivi(&a, "foto uno");
        db.giudica("calma", &a, Some(Risposta::No)).unwrap();
        db.giudica("calma", &a, Some(Risposta::Si)).unwrap();
        std::fs::rename(&a, &b).unwrap();
        db.registra(&b).unwrap(); // lo fa l'apertura della cartella nuova
        assert!(si_di(&db, "calma").contains(&(t(&b), Risposta::Si)));
        db.giudica("calma", &b, None).unwrap();
        assert!(si_di(&db, "calma").is_empty(), "tolto; la parola resta nell'elenco");
        assert_eq!(eventi(&db), 3);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn foto_riscritta_al_suo_posto_o_da_scrivi_nei_file_tiene_i_giudizi() {
        let (d, mut db) = prova("riscritta");
        let a = d.join("a.jpg");
        scrivi(&a, "scansione");
        db.giudica("calma", &a, Some(Risposta::Si)).unwrap();
        scrivi(&a, "scansione ritoccata");
        // c'è anche un duplicato, che in ordine di nome viene prima dell'originale
        let copia = d.join("a copia.jpg");
        scrivi(&copia, "scansione ritoccata");
        assert!(db.registra_tutte(&[copia.clone(), a.clone()]).is_empty());
        assert_eq!(si_di(&db, "calma"), [(t(&copia), Risposta::Si), (t(&a), Risposta::Si)]);
        std::fs::remove_file(&copia).unwrap();
        db.dimentica(&copia).unwrap();
        // la vecchia versione ricompare (una copia): ha ancora il suo sì
        let v = d.join("altrove").join("vecchia.jpg");
        scrivi(&v, "scansione");
        db.registra(&v).unwrap();
        assert_eq!(si_di(&db, "calma").len(), 2);
        // `cambia_impronta` porta le risposte sulla nuova senza doppioni
        let prima = db.impronta_di(&a).unwrap().unwrap();
        scrivi(&a, "con le parole dentro il file");
        let dopo = crate::impronta::impronta(&a).unwrap();
        db.cambia_impronta(&a, &prima, &dopo).unwrap();
        assert!(si_di(&db, "calma").contains(&(t(&a), Risposta::Si)));
        assert_eq!(eventi(&db), 3);
        // la nuova impronta ha già una risposta più recente: quelle vecchie non la coprono
        let b = d.join("b.jpg");
        scrivi(&b, "altra foto");
        db.giudica("calma", &b, Some(Risposta::No)).unwrap();
        let (ia, ib) = (db.impronta_di(&a).unwrap().unwrap(), db.impronta_di(&b).unwrap().unwrap());
        db.cambia_impronta(&a, &ia, &ib).unwrap();
        assert!(si_di(&db, "calma").contains(&(t(&b), Risposta::No)));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn da_scrivere_salta_i_vecchi_percorsi_e_segnala_le_foto_perse() {
        let (d, mut db) = prova("scrivere");
        let (a, b, c, a2) = (d.join("a.jpg"), d.join("b.jpg"), d.join("c.jpg"), d.join("altrove").join("a.jpg"));
        for (f, x) in [(&a, "uno"), (&b, "due"), (&c, "tre")] {
            scrivi(f, x);
        }
        db.giudica("calma", &a, Some(Risposta::Si)).unwrap();
        db.giudica("mare", &a, Some(Risposta::Si)).unwrap();
        db.giudica("calma", &b, Some(Risposta::Si)).unwrap();
        db.giudica("calma", &c, Some(Risposta::No)).unwrap();
        std::fs::rename(&a, &a2).unwrap();
        db.registra(&a2).unwrap();
        std::fs::remove_file(&b).unwrap();
        let s = db.da_scrivere().unwrap();
        assert_eq!(s.foto, BTreeMap::from([(a2, vec!["calma".to_string(), "mare".to_string()]), (c, vec![])]));
        assert_eq!(s.errori, [format!("{}: la foto non c'è", t(&b))]);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn rinumerare_o_scambiare_i_nomi_non_passa_i_giudizi() {
        let (d, mut db) = prova("rinumera");
        let f: Vec<PathBuf> = (1..=4).map(|i| d.join(format!("{i}.jpg"))).collect();
        let stessa_data = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        for (i, p) in f.iter().enumerate() {
            scrivi(p, &"x".repeat(i + 1)); // dimensioni diverse: a parità di dimensione e data il file non si rilegge
            std::fs::File::options().write(true).open(p).unwrap().set_modified(stessa_data).unwrap();
            db.registra(p).unwrap();
        }
        db.giudica("calma", &f[1], Some(Risposta::No)).unwrap();
        db.giudica("calma", &f[0], Some(Risposta::Si)).unwrap();
        std::fs::remove_file(&f[0]).unwrap();
        for i in 1..4 {
            std::fs::rename(&f[i], &f[i - 1]).unwrap();
        }
        for p in &f[..3] {
            db.registra(p).unwrap();
        }
        assert_eq!(si_di(&db, "calma"), [(t(&f[0]), Risposta::No)], "il no segue la sua foto, il sì della cancellata non passa");
        // scambio di nomi fra una foto giudicata e una no, senza riaprire la cartella: se ne accorge «Scrivi»
        let tmp = d.join("tmp");
        for (a, b) in [(&f[0], &tmp), (&f[1], &f[0]), (&tmp, &f[1])] {
            std::fs::rename(a, b).unwrap();
        }
        assert_eq!(db.da_scrivere().unwrap().foto, BTreeMap::from([(f[1].clone(), vec![])]));
        assert_eq!(si_di(&db, "calma"), [(t(&f[1]), Risposta::No)]);
        assert_eq!(eventi(&db), 2);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn una_foto_illeggibile_non_ferma_le_altre() {
        let (d, mut db) = prova("illeggibile");
        let (a, b) = (d.join("a.jpg"), d.join("b.jpg"));
        scrivi(&a, "uno");
        scrivi(&b, "due");
        db.giudica("calma", &a, Some(Risposta::Si)).unwrap();
        db.giudica("calma", &b, Some(Risposta::Si)).unwrap();
        scrivi(&b, "");
        let s = db.da_scrivere().unwrap();
        assert_eq!(s.foto, BTreeMap::from([(a, vec!["calma".to_string()])]));
        assert!(s.errori.len() == 1 && s.errori[0].contains("file vuoto"), "{:?}", s.errori);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn il_dubbio_si_ricorda_ma_non_si_scrive() {
        let (d, mut db) = prova("dubbio");
        let a = d.join("a.jpg");
        scrivi(&a, "una foto");
        db.giudica("calma", &a, Some(Risposta::Si)).unwrap();
        db.giudica("calma", &a, Some(Risposta::Dubbio)).unwrap();
        assert_eq!(si_di(&db, "calma"), [(t(&a), Risposta::Dubbio)]);
        assert_eq!(db.da_scrivere().unwrap().foto, BTreeMap::from([(a, vec![])]));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn database_delle_fondamenta_si_aggiorna_e_le_passate_restano() {
        let (d, db) = prova("passate");
        db.conn.execute_batch("DROP TABLE raccolta_foto; DROP TABLE raccolte; DROP TABLE impronte; DROP TABLE risposte; DROP TABLE passate; DROP TABLE analizzate; DROP TABLE riconosciute; PRAGMA user_version = 1;").unwrap(); // com'era alla versione 1
        drop(db);
        let mut db = Db::apri(&d.join("dati/a.db")).unwrap();
        let p = Passata { cartella: "/x".into(), parola: "calma".into(), data: "2026-12-22".into(), viste: 9, si: 4, no: 2,
            proposte_giudicate: 3, proposte_si: 1, interrotta: true };
        db.chiudi_passata(&p).unwrap();
        drop(db);
        let db = Db::apri(&d.join("dati/a.db")).unwrap();
        assert_eq!(db.gusto().unwrap().passate, [p]);
        drop(db);
        std::fs::remove_dir_all(&d).ok();
    }
}
