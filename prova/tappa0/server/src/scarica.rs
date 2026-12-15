//! Scarica i modelli da Hugging Face a una revisione fissa, con sha256 fissato: file temporaneo, controllo, rinomina.
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;

const REPO: &str = "onnx-community/siglip2-base-patch16-384-ONNX";
const REVISIONE: &str = "99f5d40afb5331b81eecee4bb02c360fbb9cdf8a";
/// (percorso nel repo, nome in locale, sha256)
const FILE: [(&str, &str, &str); 3] = [
    ("onnx/vision_model.onnx", "vision_model.onnx", "49ae4958b1098ca995e929d646f7be05a69c65e6344beae07d58c6598ffc5210"),
    ("onnx/text_model.onnx", "text_model.onnx", "d28c21c7f12c38b0ec43aacb7ce2228fba6bd6b20641802ef2b29809ece46af8"),
    ("tokenizer.json", "tokenizer.json", "cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322"),
];

/// Scarica ciò che manca in `cartella`. Un file già presente non si ricontrolla: la rinomina finale garantisce che sia intero.
pub fn assicura(cartella: &Path) -> Result<(), String> {
    std::fs::create_dir_all(cartella).map_err(|e| format!("{}: {e}", cartella.display()))?;
    let agente = ureq::AgentBuilder::new()
        .try_proxy_from_env(true)
        .timeout_connect(std::time::Duration::from_secs(30))
        .timeout_read(std::time::Duration::from_secs(60))
        .build();
    for (remoto, locale, sha) in FILE {
        let dest = cartella.join(locale);
        if dest.exists() {
            continue;
        }
        let url = format!("https://huggingface.co/{REPO}/resolve/{REVISIONE}/{remoto}");
        eprintln!("scarico {remoto}");
        let tmp = dest.with_extension("part");
        let r = scarica(&agente, &url, &tmp, sha).and_then(|_| std::fs::rename(&tmp, &dest).map_err(|e| e.to_string()));
        if let Err(e) = r {
            std::fs::remove_file(&tmp).ok();
            return Err(format!("{remoto}: {e}"));
        }
    }
    Ok(())
}

fn scarica(agente: &ureq::Agent, url: &str, tmp: &Path, sha: &str) -> Result<(), String> {
    let mut corpo = agente.get(url).call().map_err(|e| e.to_string())?.into_reader();
    let mut f = std::fs::File::create(tmp).map_err(|e| e.to_string())?;
    let (mut h, mut buf) = (Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        let n = corpo.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }
    f.sync_all().map_err(|e| e.to_string())?;
    let trovato: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if trovato != sha {
        return Err(format!("sha256 diverso: atteso {sha}, trovato {trovato}"));
    }
    Ok(())
}
