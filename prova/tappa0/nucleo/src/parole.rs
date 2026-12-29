//! La scelta delle parole: probabilità SigLIP, soglia, massimo 8, voci nascoste escluse. Niente modelli qui.
use crate::dizionario::Dizionario;
use std::collections::HashMap;

/// Dal model.safetensors di google/siglip2-base-patch16-384 (rev. f775b65a), tensori `logit_scale` e `logit_bias`
/// (letti con una richiesta HTTP Range sull'header). La scala è salvata come logaritmo: si usa exp(LOGIT_SCALA_LOG).
pub const LOGIT_SCALA_LOG: f32 = 4.726_024;
pub const LOGIT_BIAS: f32 = -16.772_243;
pub const MASSIMO_PAROLE: usize = 8;

/// Come la prova Python: sigmoid(cos · exp(logit_scale) + logit_bias).
pub fn probabilita(coseno: f32) -> f32 {
    1.0 / (1.0 + (-(coseno * LOGIT_SCALA_LOG.exp() + LOGIT_BIAS)).exp())
}

/// Il coseno che corrisponde a una probabilità (l'inverso di `probabilita`).
pub fn coseno_min(soglia: f32) -> f32 {
    ((soglia / (1.0 - soglia)).ln() - LOGIT_BIAS) / LOGIT_SCALA_LOG.exp()
}

/// Una frase `siglip` per ogni regola delle voci che si scrivono: (id della voce, frase).
pub fn frasi(d: &Dizionario) -> Vec<(&str, &str)> {
    d.voci().iter().filter(|v| v.scrivi).flat_map(|v| v.frasi_siglip().map(|f| (v.id.as_str(), f))).collect()
}

/// `frasi` = (id, vettore della frase), `impronta` = vettore della foto. Una voce vale quanto la sua regola migliore.
pub fn probabilita_per_voce(frasi: &[(&str, &[f32])], impronta: &[f32]) -> HashMap<String, f32> {
    let mut m: HashMap<String, f32> = HashMap::new();
    for (id, v) in frasi {
        let p = probabilita(crate::siglip::coseno(v, impronta));
        let e = m.entry(id.to_string()).or_insert(p);
        *e = e.max(p);
    }
    m
}

/// Le voci con probabilità ≥ `soglia`, dalla più alta, al massimo `MASSIMO_PAROLE`.
pub fn scegli(prob: &HashMap<String, f32>, soglia: f32) -> Vec<(String, f32)> {
    let mut r: Vec<(String, f32)> = prob.iter().filter(|&(_, &p)| p >= soglia).map(|(i, &p)| (i.clone(), p)).collect();
    r.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    r.truncate(MASSIMO_PAROLE);
    r
}

/// Aggiunge alle scelte di SigLIP le voci accese dagli specialisti (`accese`, nell'ordine del dizionario) che non ci sono già:
/// il limite di 8 vale solo per SigLIP. Il punteggio è la probabilità SigLIP se la voce l'ha sopra soglia, altrimenti 1.0
/// (uno specialista non dà un punteggio, e il contratto vuole un numero). `visibile` esclude le voci con `scrivi: false`.
pub fn componi(mut scelte: Vec<(String, f32)>, accese: &[String], prob: &HashMap<String, f32>, soglia: f32, visibile: impl Fn(&str) -> bool) -> Vec<(String, f32)> {
    for id in accese {
        if visibile(id) && !scelte.iter().any(|(s, _)| s == id) {
            let p = prob.get(id).copied().filter(|&p| p >= soglia).unwrap_or(1.0);
            scelte.push((id.clone(), p));
        }
    }
    scelte
}

/// I vettori delle frasi, calcolati una volta con `cargo run --release -p nucleo --bin frasi`: così il modello di testo (1,1 GB) non serve
/// a chi usa l'app (D165). Prima l'impronta sha256 delle frasi, poi i vettori nell'ordine di `frasi`, f32 little-endian.
static FRASI: &[u8] = include_bytes!("../../../../Risorse/frasi.bin");
const DIM: usize = 768;

fn firma(d: &Dizionario) -> Vec<u8> {
    use sha2::Digest;
    sha2::Sha256::digest(frasi(d).iter().flat_map(|(id, f)| [*id, "\t", *f, "\n"]).collect::<String>()).to_vec()
}

/// Il contenuto di `Risorse/frasi.bin` per questo dizionario; `s` è caricato col modello di testo.
pub fn codifica_frasi(s: &mut crate::siglip::Siglip, d: &Dizionario) -> Result<Vec<u8>, String> {
    let mut b = firma(d);
    for (_, f) in frasi(d) {
        b.extend(s.testo(f)?.iter().flat_map(|x| x.to_le_bytes()));
    }
    Ok(b)
}

/// (id della voce, vettore) per ogni frase `siglip` del dizionario.
pub fn frasi_codificate(d: &Dizionario) -> Result<Vec<(String, Vec<f32>)>, String> {
    let elenco = frasi(d);
    let vettori = FRASI.strip_prefix(firma(d).as_slice()).filter(|v| v.len() == elenco.len() * DIM * 4);
    let vettori = vettori.ok_or("Risorse/frasi.bin non è di questo dizionario: va rifatto con il binario «frasi»")?;
    let numeri = |v: &[u8]| v.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    Ok(elenco.iter().zip(vettori.chunks_exact(DIM * 4)).map(|((id, _), v)| (id.to_string(), numeri(v))).collect())
}

#[cfg(test)]
mod test {
    use super::*;

    /// Fallisce quando il dizionario cambia e `Risorse/frasi.bin` no.
    #[test]
    fn le_frasi_codificate_sono_quelle_del_dizionario() {
        let d = Dizionario::leggi(include_str!("../../../../Risorse/dizionario.json")).unwrap();
        let f = frasi_codificate(&d).unwrap();
        assert_eq!(f.len(), frasi(&d).len());
        assert!(f.iter().all(|(_, v)| (crate::siglip::coseno(v, v) - 1.0).abs() < 1e-4));
    }

    #[test]
    fn probabilita_e_coseno_sono_inversi() {
        for s in [0.001, 0.01, 0.5, 0.9] {
            assert!((probabilita(coseno_min(s)) - s).abs() < s * 1e-3, "{s}");
        }
        // i numeri veri del modello: soglia 0,01 ↔ coseno ≈ 0,108
        assert!((coseno_min(0.01) - 0.108).abs() < 0.001, "{}", coseno_min(0.01));
        assert!(probabilita(0.0) < 1e-6 && probabilita(0.3) > 0.999);
    }

    /// Un vettore a una dimensione: il coseno con l'impronta [1.0] è il valore stesso.
    fn v(c: f32) -> Vec<f32> {
        vec![c]
    }

    #[test]
    fn scelta_con_soglia_massimo_e_regola_migliore() {
        let s = 0.01;
        let alto = coseno_min(0.5);
        let basso = coseno_min(0.001); // sotto soglia
        let (a, b, c) = (v(alto), v(basso), v(coseno_min(0.2)));
        let mut f: Vec<(String, Vec<f32>)> = vec![("a".into(), b.clone()), ("a".into(), a.clone()), ("sotto".into(), b.clone()), ("c".into(), c)];
        for i in 0..10 {
            f.push((format!("x{i}"), v(coseno_min(0.1 + i as f32 * 0.01))));
        }
        let fr: Vec<(&str, &[f32])> = f.iter().map(|(i, v)| (i.as_str(), v.as_slice())).collect();
        let prob = probabilita_per_voce(&fr, &[1.0]);
        let r = scegli(&prob, s);
        assert_eq!(r.len(), MASSIMO_PAROLE, "al massimo 8");
        assert_eq!(r[0].0, "a", "la regola migliore conta e la più alta viene prima");
        assert!((r[0].1 - 0.5).abs() < 1e-3);
        assert_eq!(r[1].0, "c");
        assert!(r.windows(2).all(|w| w[0].1 >= w[1].1));
        assert!(!r.iter().any(|(i, _)| i == "sotto"));
        assert_eq!(scegli(&probabilita_per_voce(&fr[2..3], &[1.0]), s), vec![], "sotto la soglia non esce niente");

        // gli specialisti aggiungono, senza il limite di 8 e senza doppioni; le voci nascoste restano fuori
        let accese: Vec<String> = ["a", "sotto", "x9", "bianco", "nascosta"].iter().map(|s| s.to_string()).collect();
        let c = componi(r.clone(), &accese, &prob, s, |i| i != "nascosta");
        let ids: Vec<&str> = c.iter().map(|(i, _)| i.as_str()).collect();
        assert_eq!(c.len(), MASSIMO_PAROLE + 2, "{ids:?}"); // x9 e «a» c'erano già
        assert_eq!(ids.iter().filter(|i| **i == "a").count(), 1);
        assert_eq!(c.iter().find(|(i, _)| i == "bianco").unwrap().1, 1.0, "solo specialista: 1.0");
        assert_eq!(c.iter().find(|(i, _)| i == "sotto").unwrap().1, 1.0, "SigLIP sotto soglia: 1.0");
        assert!(!ids.contains(&"nascosta"));
    }

    #[test]
    fn le_voci_nascoste_non_hanno_frasi() {
        let d = Dizionario::leggi(
            r#"{"versione_schema":1,"voci":[
              {"id":"a","it":"a","en":"a","regole":[{"tipo":"vision","classi":["a"]},{"tipo":"siglip","frase":"fa"},{"tipo":"siglip","frase":"fb"}]},
              {"id":"n","it":"n","en":"n","scrivi":false,"regole":[{"tipo":"siglip","frase":"fn"}]},
              {"id":"p","it":"p","en":"p","padre":"a","regole":[{"tipo":"pixel"}]}]}"#,
        )
        .unwrap();
        assert_eq!(frasi(&d), [("a", "fa"), ("a", "fb")]);
        let vero = Dizionario::leggi(include_str!("../../../../Risorse/dizionario.json")).unwrap();
        assert!(frasi(&vero).len() > 1000 && frasi(&vero).iter().all(|(i, _)| vero.voce(i).unwrap().scrivi));
    }
}
