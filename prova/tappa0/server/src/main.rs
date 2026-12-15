//! Archivista server: un servizio HTTP senza schermo che dà l'impronta SigLIP di una foto o di una frase e le parole del dizionario.
//! Contratto: rotte /stato, /foto, /testo (docs/SPEC.md, §6 bis).
mod parole;
mod scarica;

use nucleo::{dizionario::Dizionario, interprete::Regole, siglip::Siglip, specialisti::{self, Specialisti}};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

const MODELLO: &str = "siglip2-base-patch16-384";
const MAX_FOTO: u64 = 64 << 20;
const MAX_FRASE: usize = 200;
const DIM: usize = 768;
const SOGLIA_DEFAULT: f32 = 0.01;

/// Dove l'immagine del server tiene YOLOv8s-OIV7 (non si scarica: lo esporta esporta_oiv7.sh durante la costruzione).
const OIV7_NELL_IMMAGINE: &str = "/usr/local/share/archivista/yolov8s-oiv7.onnx";

struct Pronto {
    siglip: Mutex<Siglip>, // una richiesta alla volta sul modello
    specialisti: Mutex<Specialisti>,
    regole: Regole,
    dizionario: Dizionario,
    frasi: Vec<(String, Vec<f32>)>,
}

static PRONTO: OnceLock<Pronto> = OnceLock::new();
static SOGLIA: OnceLock<f32> = OnceLock::new();

type Risposta = (u16, String);

fn errore(codice: u16, msg: &str) -> Risposta {
    (codice, serde_json::json!({ "errore": msg }).to_string())
}

fn ok<T: Serialize>(v: &T) -> Risposta {
    (200, serde_json::to_string(v).unwrap())
}

fn variabile(nome: &str, default: &str) -> String {
    std::env::var(nome).ok().filter(|v| !v.is_empty()).unwrap_or(default.into())
}

fn main() {
    // sempre prima di tutto: niente telemetria di ONNX Runtime (D2); sul server la vista è il modello non «fisso»
    std::env::set_var("ORT_DISABLE_TELEMETRY", "1");
    for (k, v) in [("ARCHIVISTA_VISTA", "vision_model.onnx"), ("ARCHIVISTA_THREAD", "2")] {
        if std::env::var_os(k).is_none() {
            std::env::set_var(k, v);
        }
    }
    let soglia: f32 = variabile("ARCHIVISTA_SOGLIA", "0.01").parse().ok().filter(|s| *s > 0.0 && *s < 1.0).unwrap_or_else(|| {
        eprintln!("ARCHIVISTA_SOGLIA deve essere un numero fra 0 e 1 (default {SOGLIA_DEFAULT})");
        std::process::exit(2);
    });
    SOGLIA.set(soglia).ok();
    let indirizzo = variabile("ARCHIVISTA_INDIRIZZO", "0.0.0.0:8095");
    let server = Arc::new(tiny_http::Server::http(&indirizzo).unwrap_or_else(|e| {
        eprintln!("non riesco ad ascoltare su {indirizzo}: {e}");
        std::process::exit(2);
    }));
    eprintln!("ascolto su {indirizzo}");

    // il server ascolta subito; il caricamento va in un thread e /stato dice 503 finché non finisce
    let modelli = PathBuf::from(variabile("ARCHIVISTA_MODELLI", "/modelli"));
    std::thread::spawn(move || match prepara(&modelli) {
        Ok(p) => {
            PRONTO.set(p).ok();
            eprintln!("pronto");
        }
        Err(e) => {
            eprintln!("avvio fallito: {e}");
            std::process::exit(1); // Docker lo riavvia e riprende lo scaricamento
        }
    });

    let lavoratori: Vec<_> = (0..4)
        .map(|_| {
            let s = server.clone();
            std::thread::spawn(move || s.incoming_requests().for_each(gestisci))
        })
        .collect();
    lavoratori.into_iter().for_each(|l| {
        l.join().ok();
    });
}

fn prepara(modelli: &Path) -> Result<Pronto, String> {
    let t = Instant::now();
    scarica::assicura(modelli)?;
    specialisti::scarica_modelli(modelli)?;
    let oiv7 = modelli.join(specialisti::F_OIV7);
    if !oiv7.exists() && Path::new(OIV7_NELL_IMMAGINE).exists() {
        let tmp = oiv7.with_extension("part");
        std::fs::copy(OIV7_NELL_IMMAGINE, &tmp).and_then(|_| std::fs::rename(&tmp, &oiv7)).map_err(|e| format!("{}: {e}", oiv7.display()))?;
    }
    let siglip = Siglip::carica(modelli)?;
    let specialisti = Specialisti::carica(modelli)?;
    eprintln!("modelli caricati in {:.1} s", t.elapsed().as_secs_f32());
    let json = include_str!("../../../../Risorse/dizionario.json");
    let (dizionario, regole) = (Dizionario::leggi(json)?, Regole::leggi(json)?);
    let t = Instant::now();
    let siglip = Mutex::new(siglip);
    let frasi = codifica_frasi(&siglip, &dizionario, modelli)?;
    eprintln!("{} frasi del dizionario pronte in {:.1} s", frasi.len(), t.elapsed().as_secs_f32());
    Ok(Pronto { siglip, specialisti: Mutex::new(specialisti), regole, dizionario, frasi })
}

/// Le frasi `siglip` del dizionario si codificano una volta; il risultato resta su disco con versione e impronta delle frasi nel nome.
// shortcut: la cache non sa se cambia il modello (revisione fissa nel codice); se cambia, cambiare il nome qui.
fn codifica_frasi(siglip: &Mutex<Siglip>, d: &Dizionario, modelli: &Path) -> Result<Vec<(String, Vec<f32>)>, String> {
    let elenco = parole::frasi(d);
    // l'impronta delle frasi nel nome: una frase cambiata senza cambiare la versione del dizionario rifà la cache
    let firma = sha2::Sha256::digest(elenco.iter().flat_map(|(id, f)| [*id, "\t", *f, "\n"]).collect::<String>());
    let cache = modelli.join(format!("frasi-{}-{}-{:x}.bin", d.versione, elenco.len(), firma).replace(|c: char| c == '/', "_"));
    if let Ok(b) = std::fs::read(&cache) {
        if b.len() == elenco.len() * DIM * 4 {
            let f = b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect::<Vec<_>>();
            return Ok(elenco.iter().zip(f.chunks_exact(DIM)).map(|((id, _), v)| (id.to_string(), v.to_vec())).collect());
        }
    }
    let mut s = siglip.lock().unwrap();
    let r = elenco.iter().map(|(id, fr)| Ok((id.to_string(), s.testo(fr)?))).collect::<Result<Vec<_>, String>>()?;
    let tmp = cache.with_extension("part");
    let dati: Vec<u8> = r.iter().flat_map(|(_, v)| v.iter().flat_map(|x| x.to_le_bytes())).collect();
    // la cache è un'ottimizzazione: se non si scrive, si va avanti
    if let Err(e) = std::fs::write(&tmp, dati).and_then(|_| std::fs::rename(&tmp, &cache)) {
        eprintln!("cache delle frasi non scritta: {e}");
    }
    Ok(r)
}

fn gestisci(mut rq: tiny_http::Request) {
    // un panico (un decoder davanti a un file strano) non deve togliere un lavoratore al servizio
    let (codice, corpo) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rotta(&mut rq))).unwrap_or_else(|_| errore(500, "errore interno"));
    let tipo = tiny_http::Header::from_bytes("Content-Type", "application/json").unwrap();
    rq.respond(tiny_http::Response::from_string(corpo).with_status_code(codice).with_header(tipo)).ok();
}

fn rotta(rq: &mut tiny_http::Request) -> Risposta {
    use tiny_http::Method::{Get, Post};
    match (rq.method().clone(), rq.url().split('?').next().unwrap_or("")) {
        (Get, "/stato") => stato(),
        (Post, "/foto") => foto(rq),
        (Post, "/testo") => testo(rq),
        (_, "/stato" | "/foto" | "/testo") => errore(405, "metodo non permesso"),
        _ => errore(404, "rotta sconosciuta"),
    }
}

fn soglia() -> f32 {
    *SOGLIA.get().unwrap_or(&SOGLIA_DEFAULT)
}

fn stato() -> Risposta {
    let pronto = PRONTO.get().is_some();
    let corpo = serde_json::json!({ "pronto": pronto, "modello": MODELLO, "versione": 1, "coseno_min": parole::coseno_min(soglia()) });
    (if pronto { 200 } else { 503 }, corpo.to_string())
}

/// Il corpo della richiesta, al massimo `max` byte: `Err` con la risposta 413 se è più grande.
fn corpo(rq: &mut tiny_http::Request, max: u64) -> Result<Vec<u8>, Risposta> {
    if rq.body_length().is_some_and(|n| n as u64 > max) {
        return Err(errore(413, "corpo troppo grande"));
    }
    let mut v = vec![];
    rq.as_reader().take(max + 1).read_to_end(&mut v).map_err(|e| errore(400, &format!("corpo illeggibile: {e}")))?;
    if v.len() as u64 > max {
        return Err(errore(413, "corpo troppo grande"));
    }
    Ok(v)
}

#[derive(Serialize)]
struct ParolaFoto<'a> {
    id: &'a str,
    it: &'a str,
    famiglia: String,
    punteggio: f32,
}

fn foto(rq: &mut tiny_http::Request) -> Risposta {
    let byte = match corpo(rq, MAX_FOTO) {
        Ok(b) => b,
        Err(r) => return r,
    };
    let Some(p) = PRONTO.get() else { return errore(503, "non pronto") };
    let img = match nucleo::apri_byte(&byte) {
        Ok(i) => i,
        Err(e) => return errore(400, &format!("immagine illeggibile: {e}")),
    };
    drop(byte);
    let misure = p.specialisti.lock().unwrap_or_else(|e| e.into_inner()).misura(&img); // uno specialista che fallisce lascia solo le sue regole spente
    let impronta = match p.siglip.lock().unwrap_or_else(|e| e.into_inner()).immagine(&img) {
        Ok(v) => v,
        Err(e) => return errore(500, &e),
    };
    let fr: Vec<(&str, &[f32])> = p.frasi.iter().map(|(i, v)| (i.as_str(), v.as_slice())).collect();
    let prob = parole::probabilita_per_voce(&fr, &impronta);
    // le regole siglip le sceglie già `scegli` (massimo 8): all'interprete vanno solo gli specialisti
    let accese = p.regole.interprete(&misure, &std::collections::HashMap::new(), soglia());
    let scelte = parole::componi(parole::scegli(&prob, soglia()), &accese, &prob, soglia(), |id| p.dizionario.voce(id).is_some_and(|v| v.scrivi));
    let parole: Vec<ParolaFoto> = scelte
        .iter()
        .filter_map(|(id, punteggio)| {
            let v = p.dizionario.voce(id)?;
            Some(ParolaFoto { id: &v.id, it: &v.it, famiglia: p.dizionario.famiglia(id, "it")?, punteggio: *punteggio })
        })
        .collect();
    #[derive(Serialize)]
    struct Foto<'a> {
        impronta: Vec<f32>,
        parole: Vec<ParolaFoto<'a>>,
    }
    ok(&Foto { impronta, parole })
}

#[derive(Deserialize)]
struct Frase {
    frase: String,
}

fn testo(rq: &mut tiny_http::Request) -> Risposta {
    let byte = match corpo(rq, 4096) {
        Ok(b) => b,
        Err(r) => return r,
    };
    let Ok(Frase { frase }) = serde_json::from_slice(&byte) else { return errore(400, r#"serve {"frase": "..."}"#) };
    if frase.trim().is_empty() || frase.chars().count() > MAX_FRASE {
        return errore(400, &format!("la frase deve avere da 1 a {MAX_FRASE} caratteri"));
    }
    let Some(p) = PRONTO.get() else { return errore(503, "non pronto") };
    let impronta = match p.siglip.lock().unwrap_or_else(|e| e.into_inner()).testo(&frase) {
        Ok(v) => v,
        Err(e) => return errore(500, &e),
    };
    // le voci trovate con tutte quelle sotto (la famiglia), una sola volta, in ordine di nome
    let mut nomi: Vec<&str> = p.dizionario.cerca(&frase).termini.iter().flatten().filter_map(|id| p.dizionario.voce(id)).map(|v| v.it.as_str()).collect();
    nomi.sort();
    nomi.dedup();
    #[derive(Serialize)]
    struct Testo<'a> {
        impronta: Vec<f32>,
        parole: Vec<&'a str>,
    }
    ok(&Testo { impronta, parole: nomi })
}
