//! I modelli di riconoscimento: da dove vengono, con che licenza, e come si scaricano (D111, D165).
//! Ogni file ha revisione e sha256 fissati: ciò che non coincide non si usa. Uno scaricamento interrotto riprende dal punto in cui era.
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, Write};
use std::path::Path;
use std::time::Duration;

pub struct Modello {
    /// Nome in locale.
    pub file: &'static str,
    pub url: &'static str,
    pub sha: &'static str,
    pub byte: u64,
    pub nome: &'static str,
    pub riconosce: &'static str,
    pub licenza: &'static str,
}

pub const YUNET: Modello = Modello {
    file: "yunet-2023mar.onnx",
    url: "https://huggingface.co/opencv/face_detection_yunet/resolve/3cc26e7f1014a5ee5d74a42acee58bafc9d0a310/face_detection_yunet_2023mar.onnx",
    sha: "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4",
    byte: 232_589,
    nome: "YuNet",
    riconosce: "Volti",
    licenza: "MIT",
};
pub const DFINE: Modello = Modello {
    file: "dfine-s-crowd.onnx",
    url: "https://huggingface.co/obendidi/dfine-s-crowd-ONNX/resolve/985ea6c2c3aa403232e847c949d2e9992b6ee6ba/onnx/model.onnx",
    sha: "fd97c43449d52aae32e3baf65d7c2b2d0cb4cf4d7a8e865d5897bd2c77d8ad16",
    byte: 43_207_852,
    nome: "D-FINE",
    riconosce: "Persone",
    licenza: "Apache 2.0",
};
pub const PLACES: Modello = Modello {
    file: "places365-resnet18-fp16.onnx",
    url: "https://huggingface.co/mlboydaisuke/Places365-ResNet18-OpenVINO/resolve/807a738ad0bf6c700d89c1f14f345b6e2877a940/places_fp16.onnx",
    sha: "c076eeab9d1cc9679ffa08f93c2e3cb5c74734577b2c7221a60f53c57567042a",
    byte: 45_500_025,
    nome: "Places365",
    riconosce: "Luoghi",
    licenza: "MIT",
};
/// Non esiste già in ONNX: lo esporta `server/esporta_oiv7.sh` e lo pubblichiamo noi (sorgente: ultralytics/assets v8.3.0).
pub const OIV7: Modello = Modello {
    file: "yolov8s-oiv7.onnx",
    url: "https://github.com/f-loren/Archivista/releases/download/modelli-1/yolov8s-oiv7.onnx",
    sha: "05ef831d7716b15e759cac1171b8bc72ab079125aca7d8627309d2cb17ce0d69",
    byte: 45_671_239,
    nome: "YOLOv8s Open Images",
    riconosce: "Oggetti",
    licenza: "AGPL 3.0",
};
/// Da onnx-community/siglip2-base-patch16-384-ONNX con `strumenti/modelli/fissa_siglip.py`: lo pubblichiamo noi.
pub const VISTA: Modello = Modello {
    file: "vision_model_fisso.onnx",
    url: "https://github.com/f-loren/Archivista/releases/download/modelli-1/vision_model_fisso.onnx",
    sha: "41eaf7a996026a18b669d4a9e41e3a1558d8a320de36714cc03d2bfc919a7961",
    byte: 372_974_970,
    nome: "SigLIP 2",
    riconosce: "Contenuto",
    licenza: "Apache 2.0",
};

/// Quelli che scarica l'app. Il modello di testo di SigLIP (1,1 GB) non serve: vedi `parole::frasi_codificate`.
pub const DELL_APP: [&Modello; 5] = [&VISTA, &YUNET, &DFINE, &PLACES, &OIV7];

/// Un file col nome definitivo è intero: ci arriva solo la rinomina dopo il controllo sha256.
pub fn presente(m: &Modello, cartella: &Path) -> bool {
    cartella.join(m.file).is_file()
}

/// I byte ancora da scaricare: un pezzo già arrivato non si riscarica.
pub fn mancano(m: &Modello, cartella: &Path) -> u64 {
    if presente(m, cartella) {
        return 0;
    }
    let gia = std::fs::metadata(cartella.join(m.file).with_extension("part")).map_or(0, |d| d.len());
    m.byte.saturating_sub(gia).max(1) // tutto arrivato ma non ancora controllato: non è presente
}

/// Scarica ciò che manca. `avanza` riceve i byte già a posto, su tutto l'elenco.
pub fn scarica(elenco: &[&Modello], cartella: &Path, avanza: impl FnMut(u64)) -> Result<(), String> {
    let agente = ureq::AgentBuilder::new().try_proxy_from_env(true).timeout_connect(Duration::from_secs(30)).timeout_read(Duration::from_secs(60)).build();
    con(&agente, elenco, cartella, avanza)
}

fn con(agente: &ureq::Agent, elenco: &[&Modello], cartella: &Path, mut avanza: impl FnMut(u64)) -> Result<(), String> {
    std::fs::create_dir_all(cartella).map_err(|e| format!("{}: {e}", cartella.display()))?;
    let mut prima = 0;
    for m in elenco {
        if !presente(m, cartella) {
            uno(agente, m, cartella, &mut |n| avanza(prima + n)).map_err(|e| format!("{}: {e}", m.nome))?;
        }
        prima += m.byte;
        avanza(prima);
    }
    Ok(())
}

fn uno(agente: &ureq::Agent, m: &Modello, cartella: &Path, avanza: &mut dyn FnMut(u64)) -> Result<(), String> {
    use std::io::ErrorKind;
    let e = |x: std::io::Error| match x.kind() {
        ErrorKind::StorageFull => "spazio su disco insufficiente".to_string(),
        _ => x.to_string(),
    };
    let dest = cartella.join(m.file);
    let tmp = dest.with_extension("part");
    let mut f = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&tmp).map_err(e)?;
    // due finestre dell'app sullo stesso pezzo lo rovinerebbero; su un disco che non ha i blocchi si va avanti senza
    if let Err(std::fs::TryLockError::WouldBlock) = f.try_lock() {
        return Err("scaricamento già in corso in un'altra finestra".into());
    }
    if presente(m, cartella) {
        std::fs::remove_file(&tmp).ok();
        return Ok(()); // l'altra finestra ha finito fra il controllo e il blocco
    }
    let (mut h, mut fatti, mut buf) = (Sha256::new(), 0u64, vec![0u8; 1 << 20]);
    // ciò che c'è già entra nel conto e nell'impronta
    loop {
        let n = f.read(&mut buf).map_err(e)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        fatti += n as u64;
    }
    if fatti < m.byte {
        let mut r = agente.get(m.url);
        if fatti > 0 {
            r = r.set("Range", &format!("bytes={fatti}-"));
        }
        let r = r.call().map_err(|x| match x {
            ureq::Error::Status(n, _) => format!("il sito risponde {n}"),
            x if matches!(x.kind(), ureq::ErrorKind::Dns | ureq::ErrorKind::ConnectionFailed) => "sito non raggiungibile, la connessione potrebbe mancare".into(),
            x => x.to_string(),
        })?;
        // 206 dal punto chiesto si accoda; con qualunque altra risposta il file ricomincia
        let riprende = r.status() == 206 && r.header("Content-Range").is_some_and(|c| c.starts_with(&format!("bytes {fatti}-")));
        if !riprende {
            // la pagina di un proxy o di una rete d'albergo: ciò che c'è già non si butta per lei
            if r.header("Content-Length").and_then(|n| n.parse().ok()).is_some_and(|n: u64| n != m.byte) {
                return Err("il sito ha risposto con un altro file".into());
            }
            f.set_len(0).and_then(|_| f.rewind()).map_err(e)?;
            (h, fatti) = (Sha256::new(), 0);
        }
        let mut corpo = r.into_reader().take(m.byte - fatti + 1); // uno in più: un file troppo lungo si vede, uno infinito si ferma
        loop {
            let n = corpo.read(&mut buf).map_err(e)?;
            if n == 0 {
                break;
            }
            f.write_all(&buf[..n]).map_err(e)?;
            h.update(&buf[..n]);
            fatti += n as u64;
            avanza(fatti);
        }
        if fatti < m.byte {
            return Err("scaricamento interrotto".into()); // il pezzo resta: la prossima volta riprende da qui
        }
    }
    f.sync_all().map_err(e)?;
    drop(f);
    let trovato: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if trovato != m.sha {
        std::fs::remove_file(&tmp).ok();
        return Err("il file scaricato non è quello atteso (sha256 diverso)".into());
    }
    match std::fs::rename(&tmp, &dest) {
        Err(_) if presente(m, cartella) => Ok(()), // un'altra finestra l'ha rinominato in questo istante
        r => r.map_err(e),
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::sync::{Arc, Mutex};

    const DATI: &[u8] = b"0123456789";
    const SHA: &str = "84d89877f0d4041efb6bf91a16f0248f2fd573e6af05c19f96bedb9f882f7882";

    /// Un sito di prova: tiene le richieste `Range` ricevute; `spezza` = quanti byte manda prima di chiudere, alla prima richiesta.
    fn sito(con_range: bool, spezza: Option<usize>) -> (&'static str, Arc<Mutex<Vec<Option<String>>>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/m.onnx", l.local_addr().unwrap());
        let viste = Arc::new(Mutex::new(vec![]));
        let v = viste.clone();
        std::thread::spawn(move || {
            for c in l.incoming() {
                let mut c = c.unwrap();
                let range = BufReader::new(c.try_clone().unwrap())
                    .lines()
                    .map_while(Result::ok)
                    .take_while(|r| !r.is_empty())
                    .filter_map(|r| r.strip_prefix("Range: ").map(str::to_string))
                    .last();
                let prima = v.lock().unwrap().is_empty();
                let da: usize = range.as_deref().filter(|_| con_range).map_or(0, |r| r[6..r.len() - 1].parse().unwrap());
                v.lock().unwrap().push(range);
                let testa = if da > 0 { format!("206 Partial Content\r\nContent-Range: bytes {da}-9/10") } else { "200 OK".into() };
                write!(c, "HTTP/1.1 {testa}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", DATI.len() - da).unwrap();
                let fine = spezza.filter(|_| prima).unwrap_or(DATI.len());
                c.write_all(&DATI[da..fine]).unwrap();
            }
        });
        (url.leak(), viste)
    }

    // `ureq::agent()` e non `scarica`: il proxy dell'ambiente non deve prendersi le richieste a questo computer
    fn cartella(nome: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("archivista-modelli-{nome}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        d
    }

    fn di_prova(url: &'static str, sha: &'static str, byte: u64) -> Modello {
        Modello { file: "m.onnx", url, sha, byte, nome: "Prova", riconosce: "", licenza: "" }
    }

    #[test]
    fn interrotto_riprende_da_dov_era() {
        for (nome, con_range) in [("range", true), ("senza-range", false)] {
            let d = cartella(nome);
            let (url, viste) = sito(con_range, Some(4));
            let m = di_prova(url, SHA, 10);
            assert!(con(&ureq::agent(), &[&m], &d, |_| ()).is_err());
            assert!(!presente(&m, &d));
            assert_eq!(std::fs::read(d.join("m.part")).unwrap(), &DATI[..4]);
            assert_eq!(mancano(&m, &d), 6);
            let mut passi = vec![];
            con(&ureq::agent(), &[&m], &d, |n| passi.push(n)).unwrap();
            assert_eq!(std::fs::read(d.join("m.onnx")).unwrap(), DATI);
            assert_eq!(passi.last(), Some(&10));
            assert!(!d.join("m.part").exists());
            con(&ureq::agent(), &[&m], &d, |_| ()).unwrap(); // già presente: nessuna richiesta
            assert_eq!(*viste.lock().unwrap(), [None, Some("bytes=4-".to_string())]);
            std::fs::remove_dir_all(&d).ok();
        }
    }

    #[test]
    fn un_file_diverso_non_resta() {
        let (url, _) = sito(true, None);
        let d = cartella("sha");
        let m = di_prova(url, "00", 10);
        assert!(con(&ureq::agent(), &[&m], &d, |_| ()).unwrap_err().contains("sha256"));
        assert!(!presente(&m, &d) && !d.join("m.part").exists());
        // una risposta di un'altra lunghezza non tocca il pezzo che c'è (il sito ignora `Range`)
        let (url, _) = sito(false, None);
        std::fs::write(d.join("m.part"), "abc").unwrap();
        assert!(con(&ureq::agent(), &[&di_prova(url, SHA, 11)], &d, |_| ()).unwrap_err().contains("un altro file"));
        assert_eq!(std::fs::read(d.join("m.part")).unwrap(), b"abc");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn due_finestre_non_scrivono_lo_stesso_pezzo() {
        let (url, viste) = sito(true, None);
        let (d, m) = (cartella("due"), di_prova(url, SHA, 10));
        std::fs::create_dir_all(&d).unwrap();
        let altra = std::fs::File::create(d.join("m.part")).unwrap();
        altra.lock().unwrap();
        assert!(con(&ureq::agent(), &[&m], &d, |_| ()).unwrap_err().contains("altra finestra"));
        assert!(viste.lock().unwrap().is_empty());
        drop(altra);
        con(&ureq::agent(), &[&m], &d, |_| ()).unwrap();
        assert!(presente(&m, &d));
        std::fs::remove_dir_all(&d).ok();
    }
}
