//! SigLIP 2 base 384 in ONNX (onnx-community/siglip2-base-patch16-384-ONNX, Apache 2.0) con `ort`.
//! Restituisce vettori normalizzati: il prodotto scalare è la somiglianza coseno.
//! La vista usa `vision_model_fisso.onnx` (forma 1×3×384×384, pad espliciti; `strumenti/modelli/fissa_siglip.py`):
//! solo così CoreML la compila come MLProgram e gira in 0,06 s invece di 0,5 (tappa 0, `docs/tappa0-rapporto.md`).
use ort::session::Session;
use ort::value::Tensor;
use std::path::Path;

pub const LATO: u32 = 384;
const LUNGHEZZA_TESTO: usize = 64; // come la prova D100 in Python (padding max_length 64)

pub struct Siglip {
    vista: Session,
    testo: Option<(Session, tokenizers::Tokenizer)>, // None con solo_vista: il modello del testo pesa 1,1 GB e l'app non lo usa
}

type R<T> = Result<T, String>;
fn e<E: std::fmt::Display>(x: E) -> String { x.to_string() }

fn normalizza(mut v: Vec<f32>) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    v.iter_mut().for_each(|x| *x /= n);
    v
}

/// Uscita «pooler_output» se c'è, altrimenti l'ultima (i modelli di onnx-community le chiamano così).
fn vettore(out: &ort::session::SessionOutputs) -> R<Vec<f32>> {
    let v = out.get("pooler_output").unwrap_or(&out[out.len() - 1]);
    let (_, dati) = v.try_extract_tensor::<f32>().map_err(e)?;
    Ok(normalizza(dati.to_vec()))
}

impl Siglip {
    /// `cartella` contiene vision_model.onnx, text_model.onnx e tokenizer.json.
    pub fn carica(cartella: &Path) -> R<Self> {
        Self::carica_con(cartella, true)
    }

    /// Solo il modello delle immagini (un file: `modelli::VISTA`): basta per le impronte e per l'analisi.
    pub fn solo_vista(cartella: &Path) -> R<Self> {
        Self::carica_con(cartella, false)
    }

    fn carica_con(cartella: &Path, con_testo: bool) -> R<Self> {
        // privacy (D2): niente telemetria di ONNX Runtime
        let env = crate::specialisti::ambiente()?; // un solo ambiente ONNX Runtime per processo
        let sessione = |nome: &str, _mlprogram: bool| -> R<Session> {
            let b = Session::builder(env).map_err(e)?.with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU).map_err(e)?; // CoreML solo dove lo chiediamo noi
            // ARCHIVISTA_EP=cpu per confrontare: solo la CPU, senza CoreML
            #[cfg(target_os = "macos")]
            let b = if std::env::var("ARCHIVISTA_EP").as_deref() == Ok("cpu") { b } else { b
                .with_execution_providers([ort::ep::CoreML::default()
                    .with_model_format(if _mlprogram && std::env::var("ARCHIVISTA_COREML").as_deref() != Ok("nn") {
                    ort::ep::coreml::ModelFormat::MLProgram } else { ort::ep::coreml::ModelFormat::NeuralNetwork })
                .with_model_cache_dir(cartella.join("cache-coreml").display())
                    .build()])
                .map_err(e)? };
            let mut b = b;
            // ARCHIVISTA_THREAD: tetto ai thread di ONNX Runtime (server); senza, decide ONNX Runtime
            if let Some(n) = std::env::var("ARCHIVISTA_THREAD").ok().and_then(|n| n.parse().ok()) {
                b = b.with_intra_threads(n).map_err(e)?;
            }
            b.commit_from_file(cartella.join(nome)).map_err(e)
        };
        Ok(Siglip {
            vista: sessione(&std::env::var("ARCHIVISTA_VISTA").unwrap_or("vision_model_fisso.onnx".into()), true)?,
            testo: if con_testo {
                Some((sessione("text_model.onnx", false)?, tokenizers::Tokenizer::from_file(cartella.join("tokenizer.json")).map_err(e)?))
            } else {
                None
            },
        })
    }

    /// Ridimensiona a 384×384 (bilineare, senza ritaglio), scala a [-1, 1], ordine canali-righe-colonne.
    pub fn pixel(img: &image::DynamicImage) -> Vec<f32> {
        let r = image::imageops::resize(&img.to_rgb8(), LATO, LATO, image::imageops::FilterType::Triangle);
        let n = (LATO * LATO) as usize;
        let mut v = vec![0f32; 3 * n];
        for (i, p) in r.pixels().enumerate() {
            for c in 0..3 {
                v[c * n + i] = p[c] as f32 / 127.5 - 1.0;
            }
        }
        v
    }

    pub fn immagine(&mut self, img: &image::DynamicImage) -> R<Vec<f32>> {
        let t = Tensor::from_array(([1usize, 3, LATO as usize, LATO as usize], Self::pixel(img))).map_err(e)?;
        let out = self.vista.run(ort::inputs![t]).map_err(e)?;
        vettore(&out)
    }

    pub fn testo(&mut self, frase: &str) -> R<Vec<f32>> {
        let (testo, tok) = self.testo.as_mut().ok_or("modello del testo non caricato")?;
        let enc = tok.encode(frase, true).map_err(e)?;
        let pad = tok.token_to_id("<pad>").unwrap_or(0) as i64;
        let mut ids: Vec<i64> = enc.get_ids().iter().map(|&i| i as i64).take(LUNGHEZZA_TESTO).collect();
        ids.resize(LUNGHEZZA_TESTO, pad);
        let t = Tensor::from_array(([1usize, LUNGHEZZA_TESTO], ids)).map_err(e)?;
        let out = testo.run(ort::inputs![t]).map_err(e)?;
        vettore(&out)
    }

    pub fn descrivi(&self) -> String {
        let nomi = |s: &Session| format!("in {:?} out {:?}", s.inputs().iter().map(|o| o.name().to_string()).collect::<Vec<_>>(),
            s.outputs().iter().map(|o| o.name().to_string()).collect::<Vec<_>>());
        format!("vista: {} · testo: {}", nomi(&self.vista), self.testo.as_ref().map_or("non caricato".into(), |(t, _)| nomi(t)))
    }
}

pub fn coseno(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn in_cache(foto: &Path, cache: &Path) -> R<std::path::PathBuf> {
    Ok(cache.join(crate::miniature::nome_cache(foto).map_err(e)?).with_extension("vec"))
}

/// L'impronta già calcolata, senza il modello; `None` se manca o se la foto non si raggiunge.
pub fn dalla_cache(foto: &Path, cache: &Path) -> Option<Vec<f32>> {
    let b = std::fs::read(in_cache(foto, cache).ok()?).ok()?;
    (b.len() % 4 == 0 && !b.is_empty()).then(|| b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

/// `dalla_cache` per molte foto insieme, nello stesso ordine.
pub fn tutte_dalla_cache(foto: &[std::path::PathBuf], cache: &Path) -> Vec<Option<Vec<f32>>> {
    use rayon::prelude::*;
    foto.par_iter().map(|f| dalla_cache(f, cache)).collect()
}

/// Impronta di una foto, tenuta in cache accanto alle miniature (stesso nome, `.vec`): la seconda volta non si ricalcola.
pub fn impronta(s: &mut Siglip, foto: &Path, cache: &Path) -> R<Vec<f32>> {
    if let Some(v) = dalla_cache(foto, cache) {
        return Ok(v);
    }
    let img = crate::miniature::apri(foto, LATO).map_err(|x| format!("{}: {x}", foto.display()))?;
    let v = s.immagine(&img)?;
    salva_impronta(foto, cache, &v)?;
    Ok(v)
}

/// Mette in cache un'impronta già calcolata (dall'Analisi): la passata non la rifà.
pub fn salva_impronta(foto: &Path, cache: &Path, v: &[f32]) -> R<()> {
    let dest = in_cache(foto, cache)?;
    std::fs::create_dir_all(cache).map_err(e)?;
    let tmp = dest.with_extension("vectmp");
    std::fs::write(&tmp, v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).map_err(e)?;
    std::fs::rename(&tmp, &dest).map_err(e)
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn l_impronta_segue_l_orientamento_exif() {
        let modello = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../_build/archivista-modelli/siglip2-384"));
        // shortcut: senza il modello sul disco la prova non dice niente; nella CI andrà scaricato o la prova resta saltata.
        if !modello.join("vision_model_fisso.onnx").exists() {
            eprintln!("modello SigLIP assente in {}: prova saltata", modello.display());
            return;
        }
        let dir = std::env::temp_dir().join(format!("archivista-impronta-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let foto = dir.join("girata.jpg");
        std::fs::write(&foto, crate::miniature::test::jpeg_girato(6)).unwrap();
        let mut s = Siglip::solo_vista(modello).unwrap();
        let v = impronta(&mut s, &foto, &dir).unwrap();
        assert!(v == s.immagine(&crate::apri(&foto).unwrap()).unwrap(), "l'impronta non è quella della foto raddrizzata");
        assert!(v != s.immagine(&image::open(&foto).unwrap()).unwrap(), "foto di prova non girata");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
