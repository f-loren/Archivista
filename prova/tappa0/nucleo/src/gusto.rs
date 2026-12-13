//! Parole mie e passata (SPEC §4.12, D112-D116): l'app impara il gusto dell'utente dagli esempi col sì e col no.
//! Le impronte sono i vettori SigLIP già normalizzati; niente modello in più, niente rete (D2).
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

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

/// Esempi di ogni parola mia: percorso della foto → true (sì) o false (no).
// shortcut: la foto si riconosce dal percorso; se si sposta perde i suoi esempi. Al nucleo vero: identità per impronta (SPEC §6).
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Registro {
    pub esempi: BTreeMap<String, BTreeMap<String, bool>>,
    pub passate: Vec<Passata>,
}

impl Registro {
    /// Un file che manca è un registro vuoto; uno illeggibile è un errore (non si sovrascrive il lavoro dell'utente).
    pub fn leggi(file: &Path) -> Result<Self, String> {
        match std::fs::read(file) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", file.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", file.display())),
        }
    }

    /// Scrive su un file temporaneo e poi lo rinomina: un registro a metà non resta mai.
    pub fn salva(&self, file: &Path) -> Result<(), String> {
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        use std::io::Write;
        let e = |x: std::io::Error| format!("{}: {x}", file.display());
        let tmp = file.with_extension("tmp");
        let mut f = std::fs::File::create(&tmp).map_err(e)?;
        f.write_all(&serde_json::to_vec_pretty(self).map_err(|x| x.to_string())?).map_err(e)?;
        f.sync_all().map_err(e)?; // senza, dopo un'interruzione di corrente il nome nuovo può puntare a un file vuoto
        if file.exists() {
            std::fs::copy(file, file.with_extension("json.bak")).map_err(e)?; // la versione prima, se l'ultima si rompe
        }
        std::fs::rename(&tmp, file).map_err(e)
    }

    /// Un giudizio sulla foto per la parola: sì, no, o None per toglierlo.
    pub fn giudica(&mut self, parola: &str, foto: &str, valore: Option<bool>) {
        let es = self.esempi.entry(parola.to_string()).or_default();
        match valore {
            Some(v) => { es.insert(foto.to_string(), v); }
            None => { es.remove(foto); }
        }
    }

    pub fn parole(&self) -> Vec<String> {
        self.esempi.keys().cloned().collect()
    }

    pub fn passate_di(&self, cartella: &str) -> Vec<Passata> {
        self.passate.iter().filter(|p| p.cartella == cartella).cloned().collect()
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

    #[test]
    fn registro_salva_rilegge_e_non_inghiotte_un_file_rotto() {
        let dir = std::env::temp_dir().join(format!("archivista-gusto-{}", std::process::id()));
        let f = dir.join("gusto.json");
        let mut r = Registro::leggi(&f).unwrap();
        r.giudica("calma", "/a.jpg", Some(true));
        r.giudica("calma", "/b.jpg", Some(false));
        r.giudica("calma", "/b.jpg", None);
        assert_eq!(r.esempi["calma"].len(), 1, "un giudizio tolto sparisce dal registro");
        r.passate.push(Passata { cartella: "/x".into(), parola: "calma".into(), data: "2026-12-12".into(), viste: 3, si: 1, no: 0,
            proposte_giudicate: 0, proposte_si: 0, interrotta: false });
        r.salva(&f).unwrap();
        let r2 = Registro::leggi(&f).unwrap();
        assert_eq!(r2.parole(), vec!["calma"]);
        assert_eq!(r2.passate_di("/x").len(), 1);
        assert!(r2.passate_di("/y").is_empty());
        r.salva(&f).unwrap();
        assert!(f.with_extension("json.bak").exists());
        std::fs::write(&f, "{rotto").unwrap();
        assert!(Registro::leggi(&f).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
