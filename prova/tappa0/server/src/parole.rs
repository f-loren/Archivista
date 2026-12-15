//! La scelta delle parole: probabilità SigLIP, soglia, massimo 8, voci nascoste escluse. Niente modelli qui.
use nucleo::dizionario::Dizionario;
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
/// Restituisce (id, probabilità) con probabilità ≥ `soglia`, dalla più alta, al massimo `MASSIMO_PAROLE`.
pub fn scegli(frasi: &[(&str, &[f32])], impronta: &[f32], soglia: f32) -> Vec<(String, f32)> {
    let mut migliori: HashMap<&str, f32> = HashMap::new();
    for (id, v) in frasi {
        let p = probabilita(nucleo::siglip::coseno(v, impronta));
        let m = migliori.entry(id).or_insert(p);
        *m = m.max(p);
    }
    let mut r: Vec<(String, f32)> = migliori.into_iter().filter(|&(_, p)| p >= soglia).map(|(i, p)| (i.to_string(), p)).collect();
    r.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    r.truncate(MASSIMO_PAROLE);
    r
}

#[cfg(test)]
mod test {
    use super::*;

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
        let r = scegli(&fr, &[1.0], s);
        assert_eq!(r.len(), MASSIMO_PAROLE, "al massimo 8");
        assert_eq!(r[0].0, "a", "la regola migliore conta e la più alta viene prima");
        assert!((r[0].1 - 0.5).abs() < 1e-3);
        assert_eq!(r[1].0, "c");
        assert!(r.windows(2).all(|w| w[0].1 >= w[1].1));
        assert!(!r.iter().any(|(i, _)| i == "sotto"));
        assert_eq!(scegli(&fr[2..3], &[1.0], s), vec![], "sotto la soglia non esce niente");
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
