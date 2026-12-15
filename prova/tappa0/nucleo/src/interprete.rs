//! L'interprete: dalle regole del dizionario e dalle misure agli id delle parole accese.
//! Segue `interprete()` di misura.py (prova D100): basta una regola; una soglia `null` salta la regola;
//! `vision` e `testo` (e ogni tipo sconosciuto) non accendono nulla; uno specialista assente salta le sue regole.
use crate::specialisti::Misure;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
struct File {
    voci: Vec<Voce>,
}

#[derive(Deserialize)]
struct Voce {
    id: String,
    #[serde(default)]
    regole: Vec<Regola>,
}

/// Tutti i campi che le regole possono avere, opzionali: ogni tipo usa i suoi.
#[derive(Deserialize)]
struct Regola {
    tipo: String,
    misura: Option<String>,
    min: Option<f64>,
    max: Option<f64>,
    area_min: Option<f64>,
    interno_min: Option<f64>,
    classi: Option<Vec<String>>,
}

pub struct Regole(Vec<Voce>);

impl Regole {
    /// `json` è il dizionario intero (il campo `voci`). Può arrivare dall'utente: un errore di forma è un errore, non un dizionario vuoto.
    pub fn leggi(json: &str) -> Result<Self, String> {
        serde_json::from_str::<File>(json).map(|f| Regole(f.voci)).map_err(|e| format!("regole illeggibili: {e}"))
    }

    pub fn interprete(&self, m: &Misure, prob_siglip: &HashMap<String, f32>, soglia_siglip: f32) -> Vec<String> {
        self.0
            .iter()
            .filter(|v| {
                let siglip = prob_siglip.get(&v.id).copied().unwrap_or(0.0) >= soglia_siglip;
                v.regole.iter().any(|r| accesa(r, m, siglip))
            })
            .map(|v| v.id.clone())
            .collect()
    }
}

/// Le parole accese: `voci_json` è il dizionario; `prob_siglip_per_id` le probabilità di SigLIP (id mancante = 0).
pub fn interprete(voci_json: &str, m: &Misure, prob_siglip_per_id: &HashMap<String, f32>, soglia_siglip: f32) -> Result<Vec<String>, String> {
    Ok(Regole::leggi(voci_json)?.interprete(m, prob_siglip_per_id, soglia_siglip))
}

fn accesa(r: &Regola, m: &Misure, siglip: bool) -> bool {
    match r.tipo.as_str() {
        "siglip" => siglip,
        "pixel" => {
            let Some(x) = r.misura.as_deref().and_then(|n| m.pixel.get(n)) else { return false };
            (r.max.is_some() || r.min.is_some()) && r.max.is_none_or(|v| x <= v) && r.min.is_none_or(|v| x >= v)
        }
        "volti" => match (&m.volti, r.min) {
            (Some(v), Some(min)) => v.numero as f64 >= min && v.area >= r.area_min.unwrap_or(0.0),
            _ => false,
        },
        "persone" => matches!((m.persone, r.min), (Some(n), Some(min)) if n as f64 >= min),
        "scena" => matches!((&m.places365, r.interno_min), (Some(s), Some(min)) if s.interno >= min),
        "oggetti" => match (&m.oiv7, r.min) {
            (Some(o), Some(min)) => r.classi.iter().flatten().map(|c| o.get(c).copied().unwrap_or(0.0)).fold(0.0, f64::max) >= min,
            _ => false,
        },
        _ => false,
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::specialisti::{Pixel, Scena, Volti};

    /// Lo stesso controllo di `_controllo()` in misura.py.
    #[test]
    fn come_misura_py() {
        let json = r#"{"voci": [
            {"id": "bw", "regole": [{"tipo": "pixel", "misura": "saturazione", "max": 12}]},
            {"id": "grain", "regole": [{"tipo": "pixel", "misura": "grana", "min": null}]},
            {"id": "portrait", "regole": [{"tipo": "volti", "min": 1, "area_min": 0.08}]},
            {"id": "group", "regole": [{"tipo": "persone", "min": 3}]},
            {"id": "dog", "regole": [{"tipo": "vision", "classi": ["dog"]}, {"tipo": "siglip", "frase": "a dog"}]},
            {"id": "interior_room", "regole": [{"tipo": "scena", "modello": "places365", "interno_min": 0.82}]},
            {"id": "tree", "regole": [{"tipo": "oggetti", "modello": "oiv7", "classi": ["Tree", "Maple"], "min": 0.11}]},
            {"id": "flower", "regole": [{"tipo": "oggetti", "modello": "oiv7", "classi": ["Flower"], "min": 0.115}]},
            {"id": "nuovo", "regole": [{"tipo": "tipo_futuro", "min": 0}]},
            {"id": "senza_regole"}
        ]}"#;
        let m = Misure {
            pixel: Pixel { saturazione: 5.0, grana: 99.0, ..Default::default() },
            volti: Some(Volti { numero: 1, area: 0.05 }),
            persone: Some(3),
            places365: Some(Scena { interno: 0.9, scene: vec![] }),
            oiv7: Some(HashMap::from([("Maple".into(), 0.3), ("Flower".into(), 0.05)])),
        };
        let siglip = HashMap::from([("dog".to_string(), 0.2f32)]);
        let attese = ["bw", "group", "dog", "interior_room", "tree"];
        assert_eq!(interprete(json, &m, &siglip, 0.01).unwrap(), attese);
        // specialisti assenti: le loro regole si saltano, le altre restano
        let senza = Misure { places365: None, oiv7: None, volti: None, persone: None, ..m.clone() };
        assert_eq!(interprete(json, &senza, &siglip, 0.01).unwrap(), ["bw", "dog"]);
        // soglia SigLIP più alta della probabilità: il cane si spegne
        assert_eq!(interprete(json, &m, &siglip, 0.5).unwrap(), ["bw", "group", "interior_room", "tree"]);
        // uguale alla soglia accende (>=), come in Python
        assert_eq!(interprete(r#"{"voci":[{"id":"f","regole":[{"tipo":"oggetti","classi":["Flower"],"min":0.115}]}]}"#,
            &Misure { oiv7: Some(HashMap::from([("Flower".into(), 0.115)])), ..m }, &siglip, 0.01).unwrap(), ["f"]);
    }

    #[test]
    fn dizionario_vero_si_legge() {
        let r = Regole::leggi(include_str!("../../../../Risorse/dizionario.json")).unwrap();
        let m = Misure { persone: Some(15), ..Default::default() };
        let accese = r.interprete(&m, &HashMap::new(), 0.01);
        for id in ["people", "group", "crowd"] {
            assert!(accese.iter().any(|a| a == id), "{id} manca in {accese:?}");
        }
        assert!(Regole::leggi("{}").is_err());
    }
}
