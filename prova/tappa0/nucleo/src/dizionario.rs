//! Il dizionario univoco (SPEC §6 bis) e le parole di «Cerca per tema» (SPEC §4.6).
use std::collections::{HashMap, HashSet};

#[derive(serde::Deserialize)]
struct File {
    versione_schema: u32,
    #[serde(default)]
    versione: String,
    voci: Vec<Voce>,
}

#[derive(serde::Deserialize)]
struct Regola {
    tipo: String,
    frase: Option<String>,
}

#[derive(serde::Deserialize)]
pub struct Voce {
    pub id: String,
    pub it: String,
    pub en: String,
    #[serde(default)]
    sinonimi: HashMap<String, Vec<String>>,
    pub padre: Option<String>,
    /// false: segnale interno, non si scrive e non si cerca.
    #[serde(default = "vero")]
    pub scrivi: bool,
    #[serde(default)]
    regole: Vec<Regola>,
}

impl Voce {
    /// Le frasi delle regole `siglip` (Archivista server le confronta con la foto).
    pub fn frasi_siglip(&self) -> impl Iterator<Item = &str> {
        self.regole.iter().filter(|r| r.tipo == "siglip").filter_map(|r| r.frase.as_deref())
    }
}

fn vero() -> bool {
    true
}

pub struct Dizionario {
    /// Data di revisione del file (campo «versione»); chi tiene una cache dei calcoli la mette nel nome.
    pub versione: String,
    voci: Vec<Voce>,
    per_id: HashMap<String, usize>,
    /// Parola, inglese o sinonimo spezzato in parole → voce. Le voci nascoste non ci sono.
    nomi: Vec<(Vec<String>, usize)>,
}

#[derive(Debug, PartialEq)]
pub struct Ricerca<'a> {
    /// Un insieme di id per ogni parola cercata: la foto corrisponde se ne ha almeno uno di ciascuno.
    pub termini: Vec<HashSet<&'a str>>,
    /// Parole fuori dal dizionario (didascalie e SigLIP).
    pub libere: Vec<String>,
}

/// Parole di servizio: valgono solo dentro un nome intero («al chiuso», «di notte»), da sole non filtrano.
const SERVIZIO: &str = "a ad al allo alla ai agli alle da dal dalla di del dello della dei degli delle in nel nella nei nelle \
                        con su sul sulla per tra fra e ed o il lo la i gli le un uno una the an of on at with and foto fotografie photo photos";

fn di_servizio(p: &str) -> bool {
    SERVIZIO.split_whitespace().any(|s| s == p)
}

// shortcut: gli accenti contano («citta» non trova «città»); se serve, toglierli qui da tutti e due i lati.
fn parole(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(String::from).collect()
}

impl Dizionario {
    /// Il file può arrivare dall'utente (importazione): id doppi, padri mancanti, cicli e parole
    /// con `|` o virgola (romperebbero la famiglia nel sidecar) sono errori.
    pub fn leggi(json: &str) -> Result<Self, String> {
        let f: File = serde_json::from_str(json).map_err(|e| format!("dizionario illeggibile: {e}"))?;
        if f.versione_schema != 1 {
            return Err(format!("versione del dizionario non conosciuta: {}", f.versione_schema));
        }
        let mut per_id = HashMap::new();
        for (i, v) in f.voci.iter().enumerate() {
            if per_id.insert(v.id.clone(), i).is_some() {
                return Err(format!("voce doppia: {}", v.id));
            }
            if [&v.it, &v.en].iter().any(|p| p.trim().is_empty() || p.contains(['|', ','])) {
                return Err(format!("parola vuota o con «|» o virgola nella voce {}", v.id));
            }
        }
        for v in &f.voci {
            let (mut p, mut passi) = (v.padre.as_ref(), 0);
            while let Some(id) = p {
                let &i = per_id.get(id).ok_or_else(|| format!("padre che non esiste: {id} (voce {})", v.id))?;
                passi += 1;
                if passi > f.voci.len() {
                    return Err(format!("famiglia in cerchio: voce {}", v.id));
                }
                p = f.voci[i].padre.as_ref();
            }
        }
        let nomi = f
            .voci
            .iter()
            .enumerate()
            .filter(|(_, v)| v.scrivi)
            .flat_map(|(i, v)| [&v.it, &v.en].into_iter().chain(v.sinonimi.values().flatten()).map(move |n| (parole(n), i)))
            .filter(|(n, _)| !n.is_empty())
            .collect();
        Ok(Dizionario { versione: f.versione, voci: f.voci, per_id, nomi })
    }

    pub fn voci(&self) -> &[Voce] {
        &self.voci
    }

    pub fn voce(&self, id: &str) -> Option<&Voce> {
        self.per_id.get(id).map(|&i| &self.voci[i])
    }

    /// La voce e i suoi padri, dalla più vicina.
    fn su<'a>(&'a self, id: &str) -> impl Iterator<Item = &'a Voce> {
        std::iter::successors(self.voce(id), |v| v.padre.as_deref().and_then(|p| self.voce(p)))
    }

    /// La famiglia per `lr:hierarchicalSubject` («natura|pianta|albero»). `lingua` è "it" o "en".
    pub fn famiglia(&self, id: &str, lingua: &str) -> Option<String> {
        if !self.voce(id)?.scrivi {
            return None;
        }
        let mut f: Vec<&str> = self.su(id).filter(|v| v.scrivi).map(|v| if lingua == "en" { &v.en } else { &v.it }.as_str()).collect();
        f.reverse();
        Some(f.join("|"))
    }

    /// Spezza il testo nelle parole del dizionario più lunghe che trova («bianco e nero natura» = due).
    /// Una parola che è l'inizio (a parole intere) di più voci le cerca tutte; ognuna porta con sé la sua famiglia.
    pub fn cerca(&self, testo: &str) -> Ricerca<'_> {
        let p = parole(testo);
        let (mut termini, mut libere, mut i) = (vec![], vec![], 0);
        while i < p.len() {
            let trovato = (i + 1..=p.len()).rev().find_map(|j| {
                // un inizio di nome che finisce con una parola di servizio non conta («al» non è «al chiuso»)
                let capi: HashSet<usize> = self
                    .nomi
                    .iter()
                    .filter(|(n, _)| n.starts_with(&p[i..j]) && (n.len() == j - i || !di_servizio(&p[j - 1])))
                    .map(|&(_, v)| v)
                    .collect();
                (!capi.is_empty()).then_some((j, capi))
            });
            match trovato {
                Some((j, capi)) => {
                    let capi: HashSet<&str> = capi.into_iter().map(|c| self.voci[c].id.as_str()).collect();
                    termini.push(
                        self.voci.iter().filter(|v| v.scrivi && self.su(&v.id).any(|a| capi.contains(a.id.as_str()))).map(|v| v.id.as_str()).collect(),
                    );
                    i = j;
                }
                None => {
                    if !di_servizio(&p[i]) {
                        libere.push(p[i].clone());
                    }
                    i += 1;
                }
            }
        }
        Ricerca { termini, libere }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn vero_dizionario() -> Dizionario {
        Dizionario::leggi(include_str!("../../../../Risorse/dizionario.json")).unwrap()
    }

    fn italiane(d: &Dizionario, ids: &HashSet<&str>) -> Vec<String> {
        let mut v: Vec<String> = ids.iter().map(|i| d.voce(i).unwrap().it.clone()).collect();
        v.sort();
        v
    }

    #[test]
    fn la_ricerca_segue_la_spec() {
        let d = vero_dizionario();
        let r = d.cerca("Bianco e nero, natura");
        assert_eq!(r.termini.len(), 2, "{r:?}");
        assert!(r.libere.is_empty());
        assert!(italiane(&d, &r.termini[0]).contains(&"bianco e nero".into()));
        assert!(italiane(&d, &r.termini[1]).contains(&"albero".into()), "natura trova anche albero");
        assert_eq!(d.cerca("b/n").termini, d.cerca("monochrome").termini, "sinonimi e inglese");

        let pesca = italiane(&d, &d.cerca("pesca").termini[0]);
        assert!(pesca.contains(&"pesca".into()) && pesca.contains(&"pesca sportiva".into()), "{pesca:?}");
        assert_eq!(italiane(&d, &d.cerca("pesca sportiva").termini[0]), ["pesca sportiva"]);
        let tenda = italiane(&d, &d.cerca("tenda").termini[0]);
        assert!(tenda.contains(&"tenda da campeggio".into()), "{tenda:?}");

        assert_eq!(d.cerca("all'aperto").termini, vec![], "le voci nascoste non si cercano");
        assert_eq!(d.cerca("pratomagno albero").libere, ["pratomagno"]);
        assert_eq!(d.cerca("  ").termini.len(), 0);
    }

    #[test]
    fn articoli_e_preposizioni_non_diventano_filtri() {
        let d = vero_dizionario();
        assert_eq!(d.cerca("cane al mare"), d.cerca("cane mare"));
        assert_eq!(d.cerca("foto di cani"), d.cerca("cani"));
        assert_eq!(d.cerca("mare e monti").libere, d.cerca("mare monti").libere);
        assert!(italiane(&d, &d.cerca("al chiuso").termini[0]).contains(&"interno".into()), "i nomi interi restano");
    }

    #[test]
    fn la_famiglia_risale_i_padri() {
        let d = vero_dizionario();
        let f = d.famiglia("oak_tree", "it").unwrap();
        assert!(f.starts_with("natura|") && f.ends_with("|albero|quercia"), "{f}");
        assert!(d.famiglia("oak_tree", "en").unwrap().ends_with("|oak"));
        assert_eq!(d.famiglia("outdoor", "it"), None);
        assert_eq!(d.famiglia("non-esiste", "it"), None);
    }

    #[test]
    fn un_dizionario_rotto_e_un_errore() {
        let con = |voci: &str| Dizionario::leggi(&format!(r#"{{"versione_schema":1,"voci":[{voci}]}}"#)).is_err();
        let a = r#"{"id":"a","it":"a","en":"a","padre":"b"}"#;
        assert!(con(a), "padre che non esiste");
        assert!(con(&format!(r#"{a},{{"id":"b","it":"b","en":"b","padre":"a"}}"#)), "cerchio");
        assert!(con(r#"{"id":"a","it":"a","en":"a"},{"id":"a","it":"b","en":"b"}"#), "doppia");
        assert!(con(r#"{"id":"a","it":"a|b","en":"a"}"#), "barra nella parola");
        assert!(Dizionario::leggi("{}").is_err());
    }
}
