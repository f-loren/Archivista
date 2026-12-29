//! Gli specialisti della prova D100 portati da Python (misura.py): pixel, volti (YuNet), persone (D-FINE crowd),
//! scena (Places365) e oggetti (YOLOv8s-OIV7). Danno le `Misure` che l'interprete (`interprete.rs`) confronta con le regole.
//! SegFormer non c'è: licenza non commerciale. La preelaborazione imita OpenCV (INTER_AREA, HSV, grigio, Laplaciano, gaussiana)
//! senza usarlo; le differenze misurate stanno nel rapporto della consegna.
use image::{DynamicImage, RgbImage};
use ort::session::Session;
use ort::value::Tensor;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;

type R<T> = Result<T, String>;
fn e<E: std::fmt::Display>(x: E) -> String {
    x.to_string()
}

// ---------- modelli ----------

pub const F_YUNET: &str = "yunet-2023mar.onnx";
pub const F_DFINE: &str = "dfine-s-crowd.onnx";
pub const F_PLACES: &str = "places365-resnet18-fp16.onnx";
/// Non si scarica (su Hugging Face non c'è): lo esporta `server/esporta_oiv7.sh` e sta nell'immagine del server.
pub const F_OIV7: &str = "yolov8s-oiv7.onnx";

/// (repo, revisione, percorso nel repo, nome in locale, sha256)
const DA_SCARICARE: [(&str, &str, &str, &str, &str); 3] = [
    ("opencv/face_detection_yunet", "3cc26e7f1014a5ee5d74a42acee58bafc9d0a310", "face_detection_yunet_2023mar.onnx", F_YUNET,
     "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4"), // MIT
    ("obendidi/dfine-s-crowd-ONNX", "985ea6c2c3aa403232e847c949d2e9992b6ee6ba", "onnx/model.onnx", F_DFINE,
     "fd97c43449d52aae32e3baf65d7c2b2d0cb4cf4d7a8e865d5897bd2c77d8ad16"), // Apache 2.0
    ("mlboydaisuke/Places365-ResNet18-OpenVINO", "807a738ad0bf6c700d89c1f14f345b6e2877a940", "places_fp16.onnx", F_PLACES,
     "c076eeab9d1cc9679ffa08f93c2e3cb5c74734577b2c7221a60f53c57567042a"), // MIT
];

/// Scarica in `cartella` ciò che manca (YuNet, D-FINE, Places365): file temporaneo, controllo sha256, rinomina.
/// Un file già presente non si ricontrolla: la rinomina finale garantisce che sia intero.
pub fn scarica_modelli(cartella: &Path) -> R<()> {
    std::fs::create_dir_all(cartella).map_err(|x| format!("{}: {x}", cartella.display()))?;
    let agente = ureq::AgentBuilder::new()
        .try_proxy_from_env(true)
        .timeout_connect(std::time::Duration::from_secs(30))
        .timeout_read(std::time::Duration::from_secs(60))
        .build();
    for (repo, rev, remoto, locale, sha) in DA_SCARICARE {
        let dest = cartella.join(locale);
        if dest.exists() {
            continue;
        }
        eprintln!("scarico {repo}/{remoto}");
        let tmp = dest.with_extension("part");
        let r = agente
            .get(&format!("https://huggingface.co/{repo}/resolve/{rev}/{remoto}"))
            .call()
            .map_err(e)
            .and_then(|r| salva_verificato(r.into_reader(), &tmp, sha))
            .and_then(|_| std::fs::rename(&tmp, &dest).map_err(e));
        if let Err(x) = r {
            std::fs::remove_file(&tmp).ok();
            return Err(format!("{remoto}: {x}"));
        }
    }
    Ok(())
}

pub fn salva_verificato(mut corpo: impl Read, tmp: &Path, sha: &str) -> R<()> {
    let mut f = std::fs::File::create(tmp).map_err(e)?;
    let (mut h, mut buf) = (Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        let n = corpo.read(&mut buf).map_err(e)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        f.write_all(&buf[..n]).map_err(e)?;
    }
    f.sync_all().map_err(e)?;
    let trovato: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if trovato != sha {
        return Err(format!("sha256 diverso: atteso {sha}, trovato {trovato}"));
    }
    Ok(())
}

/// ONNX Runtime ammette un solo ambiente per processo: chi crea sessioni (anche `Siglip`) lo prende da qui.
/// Telemetria sempre spenta (D2).
pub fn ambiente() -> R<&'static ort::environment::Environment> {
    static AMBIENTE: OnceLock<R<ort::environment::Environment>> = OnceLock::new();
    AMBIENTE
        .get_or_init(|| ort::init().with_telemetry(false).build().map_err(|x| format!("ONNX Runtime: {x} (un solo ambiente per processo: usare specialisti::ambiente())")))
        .as_ref()
        .map_err(|m| m.clone())
}

fn sessione(file: &Path) -> R<Session> {
    let thread = std::env::var("ARCHIVISTA_THREAD").ok().and_then(|n| n.parse().ok()).unwrap_or(2usize);
    let mut b = Session::builder(ambiente()?).map_err(e)?.with_intra_threads(thread).map_err(e)?.with_inter_threads(1).map_err(e)?
        // se no sul Mac `ort` mette CoreML da solo, e D-FINE con CoreML fallisce a ogni foto
        .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU).map_err(e)?;
    b.commit_from_file(file).map_err(|x| format!("{}: {x}", file.display()))
}

// ---------- misure ----------

#[derive(Debug, Clone, Default, Serialize)]
pub struct Pixel {
    pub saturazione: f64,
    pub esposizione: f64,
    pub nitidezza: f64,
    pub grana: f64,
}

impl Pixel {
    /// Per nome, come `misura` nelle regole `pixel` del dizionario.
    pub fn get(&self, nome: &str) -> Option<f64> {
        Some(match nome {
            "saturazione" => self.saturazione,
            "esposizione" => self.esposizione,
            "nitidezza" => self.nitidezza,
            "grana" => self.grana,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Volti {
    pub numero: usize,
    /// Area del volto più grande sull'area dell'immagine (0-1).
    pub area: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Scena {
    /// Probabilità che la scena sia un interno (somma delle scene «interno» di Places365).
    pub interno: f64,
    /// Le tre scene più probabili.
    pub scene: Vec<(String, f64)>,
}

/// Ciò che gli specialisti misurano su una foto. `None`: lo specialista non ha dato risposta (le sue regole si saltano).
/// I numeri sono arrotondati come in Python (misura.py), perché l'interprete li confronta con le soglie così.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Misure {
    pub pixel: Pixel,
    pub volti: Option<Volti>,
    pub persone: Option<usize>,
    pub places365: Option<Scena>,
    /// Punteggio massimo per ogni classe di pianta che supera 0,1 (Tree, Flower, Maple...).
    pub oiv7: Option<HashMap<String, f64>>,
}

/// Secondi per specialista; `riduzione` è la riduzione a 1024 px che alimenta scena e oggetti.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Tempi {
    pub pixel: f64,
    pub volti: f64,
    pub persone: f64,
    pub riduzione: f64,
    pub places365: f64,
    pub oiv7: f64,
}

fn arrotonda(x: f64, decimali: i32) -> f64 {
    let p = 10f64.powi(decimali);
    (x * p).round_ties_even() / p
}

// ---------- preelaborazione alla OpenCV ----------

/// Come `cv2.resize(.., INTER_AREA)` con scala `sx`, `sy` (sorgente/destinazione): media pesata sulle aree, con le frazioni di pixel ai bordi.
/// Se un asse non riduce, OpenCV usa su tutti e due una variante bilineare a due punti (`due_punti`): ingrandendo equivale ai pesi per area.
fn riduci_con(src: &RgbImage, dw: u32, dh: u32, sx: f64, sy: f64) -> Cow<'_, RgbImage> {
    let (sw, sh) = src.dimensions();
    if (sw, sh) == (dw, dh) {
        return Cow::Borrowed(src);
    }
    let (px, py) = if sx >= 1.0 && sy >= 1.0 { (pesi(sw, dw, sx), pesi(sh, dh, sy)) } else { (due_punti(sw, dw, sx), due_punti(sh, dh, sy)) };
    let (sw, sh, dw, dh) = (sw as usize, sh as usize, dw as usize, dh as usize);
    let dati = src.as_raw();
    let mut oriz = vec![0f32; sh * dw * 3]; // prima l'asse x, in f32 come OpenCV
    for y in 0..sh {
        let riga = &dati[y * sw * 3..(y + 1) * sw * 3];
        for (x, (i0, w)) in px.iter().enumerate() {
            let mut a = [0f32; 3];
            for (j, &peso) in w.iter().enumerate() {
                for c in 0..3 {
                    a[c] += peso * riga[(i0 + j) * 3 + c] as f32;
                }
            }
            oriz[(y * dw + x) * 3..(y * dw + x) * 3 + 3].copy_from_slice(&a);
        }
    }
    let mut fuori = vec![0u8; dh * dw * 3];
    let mut acc = vec![0f32; dw * 3];
    for (y, (j0, w)) in py.iter().enumerate() {
        acc.fill(0.0);
        for (j, &peso) in w.iter().enumerate() {
            let riga = &oriz[(j0 + j) * dw * 3..(j0 + j + 1) * dw * 3];
            acc.iter_mut().zip(riga).for_each(|(a, v)| *a += peso * v);
        }
        for (o, a) in fuori[y * dw * 3..(y + 1) * dw * 3].iter_mut().zip(&acc) {
            *o = (a + 0.5).floor().clamp(0.0, 255.0) as u8;
        }
    }
    Cow::Owned(RgbImage::from_raw(dw as u32, dh as u32, fuori).expect("dimensioni coerenti"))
}

/// Il caso «area» di OpenCV quando non si riduce su tutti e due gli assi (`resizeGeneric_`, area_mode): due pixel sorgente, il secondo
/// col peso della parte di casella che lo copre (con scala > 1 il peso è la parte frazionaria: è così in OpenCV).
fn due_punti(n_src: u32, n_dst: u32, scala: f64) -> Vec<(usize, Vec<f32>)> {
    (0..n_dst)
        .map(|d| {
            let sx = (d as f64 * scala).floor();
            let f = (d as f64 + 1.0) - (sx + 1.0) / scala;
            let f = if f <= 0.0 { 0.0 } else { f - f.floor() };
            let i = (sx as usize).min(n_src as usize - 1);
            (i, if i + 1 < n_src as usize { vec![1.0 - f as f32, f as f32] } else { vec![1.0] })
        })
        .collect()
}

/// Per ogni pixel di destinazione: primo pixel sorgente e pesi (frazione coperta dalla casella, normalizzata).
fn pesi(n_src: u32, n_dst: u32, scala: f64) -> Vec<(usize, Vec<f32>)> {
    (0..n_dst)
        .map(|d| {
            let a = (d as f64 * scala).min(n_src as f64 - 1.0).max(0.0);
            let b = (d as f64 * scala + scala).min(n_src as f64).max(a + 1e-9);
            let (i0, i1) = (a.floor() as usize, (b.ceil() as usize).min(n_src as usize));
            (i0, (i0..i1).map(|i| ((((i + 1) as f64).min(b) - (i as f64).max(a)) / (b - a)) as f32).collect())
        })
        .collect()
}

/// `cv2.resize(src, (dw, dh), INTER_AREA)`: le scale vengono dalle dimensioni.
fn riduci(src: &RgbImage, dw: u32, dh: u32) -> Cow<'_, RgbImage> {
    riduci_con(src, dw, dh, src.width() as f64 / dw as f64, src.height() as f64 / dh as f64)
}

/// Indice riflesso senza ripetere il bordo (BORDER_REFLECT_101, il predefinito di OpenCV).
fn r101(mut i: isize, n: isize) -> usize {
    if n == 1 {
        return 0;
    }
    loop {
        if i < 0 {
            i = -i;
        } else if i >= n {
            i = 2 * (n - 1) - i;
        } else {
            return i as usize;
        }
    }
}

// ---------- pixel ----------

fn grigio(p: [u8; 3]) -> u8 {
    ((p[0] as u32 * 4899 + p[1] as u32 * 9617 + p[2] as u32 * 1868 + 8192) >> 14) as u8 // cvtColor RGB2GRAY, intero come OpenCV
}

/// Saturazione, esposizione, nitidezza (varianza del Laplaciano) e grana (mediana dello scarto dalla gaussiana σ 1,5)
/// come `pixel()` di misura.py: 3×3 riquadri a piena risoluzione, nitidezza il massimo, grana la mediana.
pub fn pixel(img: &RgbImage) -> Pixel {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let lato = |n: usize| ((n as f64 * 0.25).round_ties_even() as u32).max(1);
    let piccola = riduci_con(img, lato(w), lato(h), 4.0, 4.0);
    let sdiv: Vec<i64> = (0..256).map(|v| if v == 0 { 0 } else { ((255i64 << 12) as f64 / v as f64).round_ties_even() as i64 }).collect();
    let (mut s, mut l) = (0u64, 0u64);
    for p in piccola.pixels() {
        let (mx, mn) = (*p.0.iter().max().unwrap() as i64, *p.0.iter().min().unwrap() as i64);
        s += (((mx - mn) * sdiv[mx as usize] + 2048) >> 12) as u64; // cvtColor RGB2HSV, canale S a 8 bit
        l += grigio(p.0) as u64;
    }
    let n = (piccola.width() * piccola.height()) as f64;
    let r = 256.min(h / 6).min(w / 6);
    let (mut nit, mut gra) = (0f64, vec![]);
    if r >= 1 {
        for y in [h / 6, h / 2, 5 * h / 6] {
            for x in [w / 6, w / 2, 5 * w / 6] {
                let mut g = Vec::with_capacity(4 * r * r);
                for yy in y - r..y + r {
                    g.extend((x - r..x + r).map(|xx| grigio(img.get_pixel(xx as u32, yy as u32).0)));
                }
                nit = nit.max(varianza_laplaciano(&g, 2 * r));
                gra.push(mediana_scarto_gaussiana(&g, 2 * r));
            }
        }
        gra.sort_by(f64::total_cmp);
    }
    Pixel {
        saturazione: arrotonda(s as f64 / n, 1),
        esposizione: arrotonda(l as f64 / n, 1),
        nitidezza: arrotonda(nit, 1),
        grana: arrotonda(gra.get(4).copied().unwrap_or(0.0), 2),
    }
}

/// Varianza del Laplaciano 3×3 (4-vicini) su un riquadro quadrato di lato `n`, bordi riflessi.
fn varianza_laplaciano(g: &[u8], n: usize) -> f64 {
    let (mut somma, mut quadrati) = (0i64, 0i64);
    let ni = n as isize;
    for y in 0..n {
        let (su, giu) = (r101(y as isize - 1, ni), r101(y as isize + 1, ni));
        for x in 0..n {
            let (sx, dx) = (r101(x as isize - 1, ni), r101(x as isize + 1, ni));
            let l = g[su * n + x] as i64 + g[giu * n + x] as i64 + g[y * n + sx] as i64 + g[y * n + dx] as i64 - 4 * g[y * n + x] as i64;
            somma += l;
            quadrati += l * l;
        }
    }
    let c = (n * n) as f64;
    (quadrati as f64 - (somma as f64).powi(2) / c) / c
}

/// Mediana di |g − gaussiana(g, σ 1,5)|, la gaussiana a 8 bit (kernel 11 come sceglie OpenCV per σ 1,5, bordi riflessi).
fn mediana_scarto_gaussiana(g: &[u8], n: usize) -> f64 {
    let ni = n as isize;
    let mut k: Vec<f32> = (-5..=5).map(|i| (-(i * i) as f64 / (2.0 * 1.5 * 1.5)).exp() as f32).collect();
    let tot: f32 = k.iter().sum();
    k.iter_mut().for_each(|v| *v /= tot);
    let mut oriz = vec![0f32; n * n];
    for y in 0..n {
        for x in 0..n {
            oriz[y * n + x] = (0..11).map(|j| k[j] * g[y * n + r101(x as isize + j as isize - 5, ni)] as f32).sum();
        }
    }
    let mut istogramma = [0u32; 256];
    for y in 0..n {
        for x in 0..n {
            let b: f32 = (0..11).map(|j| k[j] * oriz[r101(y as isize + j as isize - 5, ni) * n + x]).sum();
            istogramma[(g[y * n + x] as i32 - (b + 0.5).floor().clamp(0.0, 255.0) as i32).unsigned_abs() as usize] += 1;
        }
    }
    let valore_al = |rango: u32| {
        let mut c = 0;
        (0..256).find(|&v| {
            c += istogramma[v];
            c > rango
        })
        .unwrap() as f64
    };
    let tot = (n * n) as u32;
    if tot % 2 == 1 { valore_al(tot / 2) } else { (valore_al(tot / 2 - 1) + valore_al(tot / 2)) / 2.0 }
}

// ---------- YuNet ----------

/// Punteggio minimo dei volti: quello di misura.py (0,8). Il predefinito di OpenCV è 0,9.
pub const SOGLIA_VOLTI: f32 = 0.8;
const NMS_VOLTI: f32 = 0.3;
const MAX_CANDIDATI: usize = 5000;
const LATO_YUNET: usize = 640; // il modello ONNX ha la forma fissa 1×3×640×640 (OpenCV invece la adatta)
const LATO_MAX_VOLTI: f64 = 1280.0; // come misura.py: l'immagine si riduce a 1280 px sul lato lungo
/// Margine fra il bordo di un riquadro e le celle che se ne tengono: la rete vede intorno a una cella per circa 190 px, e con 192
/// le uscite coincidono con quelle dell'immagine intera a meno di 1e-4 (misurato contro OpenCV).
const MARGINE: usize = 192;
const PASSI: [usize; 3] = [8, 16, 32];

type Casella = [f32; 4]; // x, y, larghezza, altezza

/// Uscite di YuNet di un passo sull'immagine intera (completata a multiplo di 32): `cols`×`righe` celle.
struct Griglia {
    cols: usize,
    cls: Vec<f32>,
    obj: Vec<f32>,
    bbox: Vec<f32>,
}

/// Origini dei riquadri da 640 lungo un asse lungo `p` (multiplo di 32) e i tagli fra le celle che ognuno si tiene
/// (`tagli[i]..tagli[i+1]`). I riquadri si sovrappongono almeno di 2·`MARGINE`; l'ultimo finisce esattamente sul bordo.
/// Con `p` ≤ 640 un riquadro solo, completato con zeri: vicino al bordo lungo (circa 190 px) le uscite differiscono un poco da OpenCV.
fn riquadri(p: usize) -> (Vec<usize>, Vec<usize>) {
    if p <= LATO_YUNET {
        return (vec![0], vec![0, p]);
    }
    let n = (p - LATO_YUNET).div_ceil(LATO_YUNET - 2 * MARGINE - 32) + 1; // il 32 copre l'arrotondamento delle origini
    let origini: Vec<usize> = (0..n).map(|k| ((k * (p - LATO_YUNET)) as f64 / (n - 1) as f64 / 32.0).round() as usize * 32).collect();
    let mut tagli = vec![0];
    tagli.extend(origini.windows(2).map(|o| (o[0] + o[1] + LATO_YUNET) / 2 / 32 * 32));
    tagli.push(p);
    (origini, tagli)
}

/// Decodifica le uscite di YuNet (passi 8, 16, 32) come `FaceDetectorYN::postProcess` di OpenCV: punteggio √(cls·obj),
/// caselle (c + dx)·passo, e^dw·passo; poi soglia, al massimo `MAX_CANDIDATI` e NMS.
fn decodifica_yunet(griglie: &[Griglia; 3], soglia: f32) -> Vec<(Casella, f32)> {
    let mut candidati = vec![];
    for (g, passo) in griglie.iter().zip(PASSI) {
        for i in 0..g.cls.len() {
            let punteggio = (g.cls[i].clamp(0.0, 1.0) * g.obj[i].clamp(0.0, 1.0)).sqrt();
            if punteggio > soglia {
                let (c, r, b, p) = ((i % g.cols) as f32, (i / g.cols) as f32, &g.bbox[i * 4..i * 4 + 4], passo as f32);
                let (w, h) = (b[2].exp() * p, b[3].exp() * p);
                candidati.push(([(c + b[0]) * p - w / 2.0, (r + b[1]) * p - h / 2.0, w, h], punteggio));
            }
        }
    }
    nms(candidati, NMS_VOLTI, MAX_CANDIDATI)
}

fn iou(a: &Casella, b: &Casella) -> f32 {
    let l = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
    let a_ = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
    let inter = l.max(0.0) * a_.max(0.0);
    inter / (a[2] * a[3] + b[2] * b[3] - inter)
}

/// Come `cv::dnn::NMSBoxes`: i migliori `max`, poi si tiene una casella se non si sovrappone (IoU > soglia) a una già tenuta.
fn nms(mut c: Vec<(Casella, f32)>, soglia: f32, max: usize) -> Vec<(Casella, f32)> {
    c.sort_by(|a, b| b.1.total_cmp(&a.1));
    c.truncate(max);
    let mut tenute: Vec<(Casella, f32)> = vec![];
    for x in c {
        if tenute.iter().all(|t| iou(&t.0, &x.0) <= soglia) {
            tenute.push(x);
        }
    }
    tenute
}

// ---------- tensori ----------

/// Immagine RGB → NCHW f32 (valore/255, meno la media e diviso la deviazione se date).
fn nchw(img: &RgbImage, norma: Option<([f32; 3], [f32; 3])>) -> Vec<f32> {
    let n = (img.width() * img.height()) as usize;
    let mut v = vec![0f32; 3 * n];
    for (i, p) in img.pixels().enumerate() {
        for c in 0..3 {
            let x = p[c] as f32 / 255.0;
            v[c * n + i] = norma.map_or(x, |(m, s)| (x - m[c]) / s[c]);
        }
    }
    v
}

fn esegui(s: &mut Session, forma: [usize; 4], dati: Vec<f32>) -> R<ort::session::SessionOutputs<'_>> {
    s.run(ort::inputs![Tensor::from_array((forma, dati)).map_err(e)?]).map_err(e)
}

const MEDIA: [f32; 3] = [0.485, 0.456, 0.406];
const DEV: [f32; 3] = [0.229, 0.224, 0.225];
const SOGLIA_PERSONA: f32 = 0.6; // D-FINE: la scheda consiglia 0,5-0,6
const OIV7_PIANTE: [&str; 12] = ["Tree", "Flower", "Houseplant", "Flowerpot", "Plant", "Rose", "Lily", "Sunflower", "Palm tree", "Maple", "Willow", "Christmas tree"];

pub struct Specialisti {
    yunet: Session,
    dfine: Session,
    places: Session,
    yolo: Session,
    interno: Vec<bool>,
    scene: Vec<String>,
    /// Indice di classe OIV7 → nome, solo per le piante.
    piante: HashMap<usize, String>,
    n_classi: usize,
}

impl Specialisti {
    /// `cartella` contiene i quattro file `F_*` (i primi tre li porta `scarica_modelli`, il quarto l'immagine del server).
    /// Thread di ONNX Runtime: `ARCHIVISTA_THREAD` (predefinito 2).
    pub fn carica(cartella: &Path) -> R<Self> {
        let percorso = |f: &str| {
            let p = cartella.join(f);
            if p.exists() { Ok(p) } else { Err(format!("manca {}", p.display())) }
        };
        let interno: Vec<bool> = include_str!("../../../../Risorse/places365/IO_places365.txt")
            .lines()
            .filter_map(|l| l.split_whitespace().nth(1))
            .map(|t| t == "1")
            .collect();
        let scene: Vec<String> = include_str!("../../../../Risorse/places365/categories_places365.txt")
            .lines()
            .filter_map(|l| l.split_whitespace().next())
            .map(|w| w.get(3..).unwrap_or(w).to_string())
            .collect();
        if interno.len() != 365 || scene.len() != 365 {
            return Err("liste di Places365 incomplete".into());
        }
        let nomi: HashMap<String, String> = serde_json::from_str(include_str!("../../../../Risorse/oiv7_names.json")).map_err(e)?;
        let piante = nomi.iter().filter(|(_, v)| OIV7_PIANTE.contains(&v.as_str())).filter_map(|(k, v)| Some((k.parse().ok()?, v.clone()))).collect();
        Ok(Specialisti {
            yunet: sessione(&percorso(F_YUNET)?)?,
            dfine: sessione(&percorso(F_DFINE)?)?,
            places: sessione(&percorso(F_PLACES)?)?,
            yolo: sessione(&percorso(F_OIV7)?)?,
            interno,
            scene,
            piante,
            n_classi: nomi.len(),
        })
    }

    /// Tutte le misure di una foto (già raddrizzata: `nucleo::apri`). Uno specialista che fallisce lascia il suo campo a `None`
    /// e scrive l'errore su stderr: le sue regole non si accendono.
    pub fn misura(&mut self, img: &DynamicImage) -> Misure {
        self.misura_con_tempi(img).0
    }

    pub fn misura_con_tempi(&mut self, img: &DynamicImage) -> (Misure, Tempi) {
        let rgb = img.as_rgb8().map_or_else(|| Cow::Owned(img.to_rgb8()), Cow::Borrowed);
        let mut t = Tempi::default();
        fn cronometra<T>(secondi: &mut f64, f: impl FnOnce() -> T) -> T {
            let t0 = Instant::now();
            let r = f();
            *secondi = t0.elapsed().as_secs_f64();
            r
        }
        fn o<T>(nome: &str, r: R<T>) -> Option<T> {
            r.map_err(|x| eprintln!("specialista {nome}: {x}")).ok()
        }
        let pixel_ = cronometra(&mut t.pixel, || pixel(&rgb));
        let volti = cronometra(&mut t.volti, || o("volti", self.volti(&rgb)));
        let persone = cronometra(&mut t.persone, || o("persone", self.persone(&rgb)));
        // SigLIP non vede oltre 512 px e scena e oggetti non servono di più: come in Python, si riduce una volta sola a 1024
        let uno_k = cronometra(&mut t.riduzione, || {
            let (w, h) = rgb.dimensions();
            let k = (1024.0 / w.max(h) as f64).min(1.0);
            let lato = |n: u32| ((n as f64 * k).round_ties_even() as u32).max(1);
            riduci_con(&rgb, lato(w), lato(h), 1.0 / k, 1.0 / k).into_owned()
        });
        let places365 = cronometra(&mut t.places365, || o("places365", self.places365(&uno_k)));
        let oiv7 = cronometra(&mut t.oiv7, || o("oiv7", self.oiv7(&uno_k)));
        (Misure { pixel: pixel_, volti, persone, places365, oiv7 }, t)
    }

    /// YuNet come `cv2.FaceDetectorYN` a 1280 px sul lato lungo (misura.py): conteggio e area del volto più grande sull'area
    /// dell'immagine ridotta. Il modello ONNX ha la forma fissa 640×640 (OpenCV la adatta): la rete è tutta a convoluzioni,
    /// quindi si passa a riquadri 640×640 sovrapposti, di ognuno si tengono le celle lontane dal bordo (`MARGINE`) e si ricompongono
    /// le griglie di punteggi e caselle dell'immagine intera, poi decodifica e NMS come OpenCV. Il costo è un riquadro per ogni
    /// 288×288 px circa, circa 20 ms l'uno.
    pub fn volti(&mut self, img: &RgbImage) -> R<Volti> {
        let (w, h) = img.dimensions();
        let k = (LATO_MAX_VOLTI / w.max(h) as f64).min(1.0);
        let (dw, dh) = (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
        let im = riduci(img, dw, dh);
        let (wp, hp) = ((dw as usize).div_ceil(32) * 32, (dh as usize).div_ceil(32) * 32); // OpenCV completa a multipli di 32 con zeri
        let ((ox, cx), (oy, cy)) = (riquadri(wp), riquadri(hp));
        let mut griglie = PASSI.map(|p| {
            let n = (wp / p) * (hp / p);
            Griglia { cols: wp / p, cls: vec![0.0; n], obj: vec![0.0; n], bbox: vec![0.0; n * 4] }
        });
        for (j, &y0) in oy.iter().enumerate() {
            for (i, &x0) in ox.iter().enumerate() {
                let mut dati = vec![0f32; 3 * LATO_YUNET * LATO_YUNET]; // BGR, 0-255, senza normalizzare; zeri fuori dall'immagine
                for y in 0..LATO_YUNET.min(dh as usize - y0.min(dh as usize)) {
                    for x in 0..LATO_YUNET.min(dw as usize - x0.min(dw as usize)) {
                        let p = im.get_pixel((x0 + x) as u32, (y0 + y) as u32);
                        for c in 0..3 {
                            dati[c * LATO_YUNET * LATO_YUNET + y * LATO_YUNET + x] = p[2 - c] as f32;
                        }
                    }
                }
                let out = esegui(&mut self.yunet, [1, 3, LATO_YUNET, LATO_YUNET], dati)?;
                for (g, passo) in griglie.iter_mut().zip(PASSI) {
                    let lato = LATO_YUNET / passo;
                    let dato = |nome: &str, n: usize| -> R<&[f32]> {
                        let v = out[format!("{nome}_{passo}").as_str()].try_extract_tensor::<f32>().map_err(e)?.1;
                        if v.len() == lato * lato * n { Ok(v) } else { Err(format!("YuNet: uscite di forma inattesa al passo {passo}")) }
                    };
                    let (cls, obj, bbox) = (dato("cls", 1)?, dato("obj", 1)?, dato("bbox", 4)?);
                    for r in (0..lato).filter(|r| (cy[j]..cy[j + 1]).contains(&(y0 + r * passo))) {
                        for c in (0..lato).filter(|c| (cx[i]..cx[i + 1]).contains(&(x0 + c * passo))) {
                            let (da, a) = (r * lato + c, (y0 / passo + r) * g.cols + x0 / passo + c);
                            g.cls[a] = cls[da];
                            g.obj[a] = obj[da];
                            g.bbox[a * 4..a * 4 + 4].copy_from_slice(&bbox[da * 4..da * 4 + 4]);
                        }
                    }
                }
            }
        }
        let facce = decodifica_yunet(&griglie, SOGLIA_VOLTI);
        let area = facce.iter().map(|f| f.0[2] * f.0[3]).fold(0.0, f32::max) as f64 / (dw as f64 * dh as f64);
        Ok(Volti { numero: facce.len(), area })
    }

    /// D-FINE crowd a 960×640: quante persone sopra `SOGLIA_PERSONA`.
    pub fn persone(&mut self, img: &RgbImage) -> R<usize> {
        let im = riduci(img, 960, 640);
        let out = esegui(&mut self.dfine, [1, 3, 640, 960], nchw(&im, None))?;
        let (_, logit) = out[0].try_extract_tensor::<f32>().map_err(e)?;
        Ok(logit.iter().filter(|&&l| 1.0 / (1.0 + (-l).exp()) > SOGLIA_PERSONA).count())
    }

    /// Places365 su `img` (già a 1024 px): probabilità di interno e tre scene più probabili.
    pub fn places365(&mut self, img: &RgbImage) -> R<Scena> {
        let im = riduci(img, 224, 224);
        let out = esegui(&mut self.places, [1, 3, 224, 224], nchw(&im, Some((MEDIA, DEV))))?;
        let (_, z) = out[0].try_extract_tensor::<f32>().map_err(e)?;
        if z.len() != self.interno.len() {
            return Err(format!("Places365: {} uscite invece di {}", z.len(), self.interno.len()));
        }
        let massimo = z.iter().cloned().fold(f32::MIN, f32::max);
        let esp: Vec<f32> = z.iter().map(|v| (v - massimo).exp()).collect();
        let tot: f32 = esp.iter().sum();
        let p: Vec<f32> = esp.iter().map(|v| v / tot).collect();
        let interno = p.iter().zip(&self.interno).filter(|(_, &i)| i).map(|(v, _)| v).sum::<f32>() as f64;
        let mut ordine: Vec<usize> = (0..p.len()).collect();
        ordine.sort_by(|&a, &b| p[b].total_cmp(&p[a]));
        Ok(Scena { interno: arrotonda(interno, 4), scene: ordine[..3].iter().map(|&i| (self.scene[i].clone(), arrotonda(p[i] as f64, 3))).collect() })
    }

    /// YOLOv8s-OIV7 su `img` (già a 1024 px), letterbox 640 senza ritaglio e senza NMS: per ogni classe di pianta il punteggio
    /// massimo fra i punti dove vince quella classe, se supera 0,1.
    pub fn oiv7(&mut self, img: &RgbImage) -> R<HashMap<String, f64>> {
        const L: usize = 640;
        let (w, h) = img.dimensions();
        let k = L as f64 / w.max(h) as f64;
        let im = riduci(img, ((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
        let mut dati = vec![114f32 / 255.0; 3 * L * L];
        for (x, y, p) in im.enumerate_pixels() {
            for c in 0..3 {
                dati[c * L * L + y as usize * L + x as usize] = p[c] as f32 / 255.0;
            }
        }
        let out = esegui(&mut self.yolo, [1, 3, L, L], dati)?;
        let (forma, o) = out[0].try_extract_tensor::<f32>().map_err(e)?;
        let (canali, punti) = (self.n_classi + 4, o.len() / (self.n_classi + 4));
        if o.len() != canali * punti || forma.len() != 3 || forma[1] as usize != canali {
            return Err(format!("YOLO: forma {forma:?} inattesa per {} classi", self.n_classi));
        }
        let (mut cls, mut conf) = (vec![0usize; punti], vec![f32::MIN; punti]);
        for c in 0..self.n_classi {
            for (i, &v) in o[(4 + c) * punti..(5 + c) * punti].iter().enumerate() {
                if v > conf[i] {
                    (conf[i], cls[i]) = (v, c);
                }
            }
        }
        let mut r: HashMap<String, f64> = HashMap::new();
        for (c, p) in cls.iter().zip(&conf).filter(|(_, p)| **p > 0.1) {
            if let Some(nome) = self.piante.get(c) {
                let v = r.entry(nome.clone()).or_insert(0.0);
                *v = v.max(*p as f64);
            }
        }
        r.values_mut().for_each(|v| *v = arrotonda(*v, 3));
        Ok(r)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use image::Rgb;

    fn tinta(w: u32, h: u32, c: [u8; 3]) -> RgbImage {
        RgbImage::from_pixel(w, h, Rgb(c))
    }

    #[test]
    fn area_media_le_caselle() {
        // 4×4 → 2×2: ogni casella 2×2 è la media dei suoi quattro pixel
        let img = RgbImage::from_fn(4, 4, |x, y| Rgb([(x * 10 + y * 40) as u8, 0, 255]));
        let r = riduci(&img, 2, 2);
        assert_eq!(r.get_pixel(0, 0).0, [25, 0, 255]); // (0+10+40+50)/4 = 25
        assert_eq!(r.get_pixel(1, 1).0, [125, 0, 255]); // (100+110+140+150)/4
        // fattore non intero: 3 → 2, scala 1,5; il primo pixel di destinazione copre 1 pixel e mezzo (pesi 2/3 e 1/3)
        let riga = RgbImage::from_fn(3, 1, |x, _| Rgb([[0, 90, 180][x as usize], 0, 0]));
        let r = riduci(&riga, 2, 1);
        assert_eq!((r.get_pixel(0, 0)[0], r.get_pixel(1, 0)[0]), (30, 150)); // 0·2/3+90·1/3; 90·1/3+180·2/3
        // ingrandire: [0, 100] → 3 pixel dà 0, 50, 100 (la casella di mezzo copre metà per pixel); → 4 pixel dà 0, 0, 100, 100 (come il «più vicino»)
        let due = RgbImage::from_fn(2, 1, |x, _| Rgb([x as u8 * 100, 0, 0]));
        let (r3, r4) = (riduci(&due, 3, 1), riduci(&due, 4, 1));
        assert_eq!((0..3).map(|x| r3.get_pixel(x, 0)[0]).collect::<Vec<_>>(), [0, 50, 100]);
        assert_eq!((0..4).map(|x| r4.get_pixel(x, 0)[0]).collect::<Vec<_>>(), [0, 0, 100, 100]);
        // una tinta unita resta tale a qualunque scala, anche con bordo che esce dal sorgente
        assert!(riduci_con(&tinta(7, 5, [9, 99, 199]), 2, 1, 4.0, 4.0).pixels().all(|p| p.0 == [9, 99, 199]));
    }

    #[test]
    fn pixel_di_immagini_semplici() {
        let grigio = pixel(&tinta(120, 90, [100, 100, 100]));
        assert_eq!((grigio.saturazione, grigio.esposizione, grigio.nitidezza, grigio.grana), (0.0, 100.0, 0.0, 0.0));
        // (200,100,50): S = 255·150/200 = 191,25 → 191; grigio = 0,299·200+0,587·100+0,114·50 = 124,2 → 124
        let c = pixel(&tinta(120, 90, [200, 100, 50]));
        assert_eq!((c.saturazione, c.esposizione), (191.0, 124.0));
        assert_eq!(pixel(&tinta(120, 90, [0, 0, 0])).saturazione, 0.0);
        // scacchiera a pixel: Laplaciano molto alto e scarto dalla gaussiana grande; la tinta unita no
        let sc = pixel(&RgbImage::from_fn(120, 90, |x, y| Rgb([if (x + y) % 2 == 0 { 255 } else { 0 }; 3])));
        assert!(sc.nitidezza > 10000.0 && sc.grana > 30.0, "{sc:?}");
        // immagine minuscola: nessun riquadro, nessun panico
        let p = pixel(&tinta(3, 3, [10, 20, 30]));
        assert_eq!((p.nitidezza, p.grana), (0.0, 0.0));
    }

    #[test]
    fn laplaciano_e_mediana() {
        // un solo punto chiaro (10) in (1,1) su fondo nero, riquadro 4×4: Laplaciano −40 al centro, +10 a due vicini interni,
        // +20 ai due vicini sul bordo (il riflesso li fa vedere il punto da due lati)
        let mut g = vec![0u8; 16];
        g[5] = 10;
        let v = varianza_laplaciano(&g, 4);
        let attesi = [-40i64, 10, 10, 20, 20];
        let somma: i64 = attesi.iter().sum();
        let quad: i64 = attesi.iter().map(|x| x * x).sum();
        assert!((v - (quad as f64 - (somma as f64).powi(2) / 16.0) / 16.0).abs() < 1e-9, "{v}");
        // tinta unita: scarto 0; un riquadro con la metà dei pixel diversi di 1 dal fondo sfocato dà mediana 0 o 0,5
        assert_eq!(mediana_scarto_gaussiana(&[7u8; 16], 4), 0.0);
    }

    #[test]
    fn riquadri_coprono_l_asse_con_margine() {
        assert_eq!(riquadri(480), (vec![0], vec![0, 480]));
        for p in [672, 864, 1280, 1920, 4000] {
            let (o, t) = riquadri(p);
            assert_eq!((o[0], *o.last().unwrap() + LATO_YUNET), (0, p), "primo e ultimo riquadro sui bordi");
            assert_eq!((t.len(), t[0], *t.last().unwrap()), (o.len() + 1, 0, p));
            for i in 0..o.len() {
                // le celle tenute da un riquadro stanno dentro di lui, a MARGINE dai bordi che non sono quelli dell'immagine
                let (da, a) = (t[i], t[i + 1]);
                assert!(da < a && da >= o[i] + if i == 0 { 0 } else { MARGINE - 31 } && a <= o[i] + LATO_YUNET - if i + 1 == o.len() { 0 } else { MARGINE }, "{p} {o:?} {t:?}");
            }
        }
    }

    #[test]
    fn nms_tiene_il_migliore_dei_sovrapposti() {
        let c = vec![([0.0, 0.0, 10.0, 10.0], 0.9), ([1.0, 1.0, 10.0, 10.0], 0.95), ([50.0, 50.0, 10.0, 10.0], 0.85)];
        let t = nms(c.clone(), 0.3, 5000);
        assert_eq!(t.iter().map(|x| x.1).collect::<Vec<_>>(), [0.95, 0.85]);
        assert_eq!(nms(c, 0.3, 1).len(), 1);
    }

    #[test]
    fn sha_sbagliato_non_lascia_file_buoni() {
        let dir = std::env::temp_dir().join(format!("archivista-sha-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sha_abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(salva_verificato(&b"abc"[..], &dir.join("a.part"), sha_abc).is_ok());
        let r = salva_verificato(&b"abd"[..], &dir.join("b.part"), sha_abc);
        assert!(r.unwrap_err().contains("sha256 diverso"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Con i modelli veri: `ARCHIVISTA_MODELLI=<cartella> cargo test -p nucleo -- specialisti`. Senza la variabile non fa nulla.
    #[test]
    fn con_i_modelli_veri() {
        let Some(cartella) = std::env::var_os("ARCHIVISTA_MODELLI") else { return };
        let mut s = Specialisti::carica(Path::new(&cartella)).unwrap();
        let m = s.misura(&DynamicImage::ImageRgb8(tinta(640, 480, [128, 128, 128])));
        assert_eq!(m.volti.unwrap().numero, 0);
        assert_eq!(m.persone, Some(0));
        assert!(m.places365.is_some() && m.oiv7.unwrap().is_empty());
    }
}
