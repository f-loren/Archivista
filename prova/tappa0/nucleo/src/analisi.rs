//! Analisi dell'archivio (SPEC §4.9), prima parte: trova le foto sviluppate e convertite e dà loro le parole del
//! dizionario. Qui si legge soltanto: nei sidecar scrive `scrittura.rs`.
use crate::dizionario::Dizionario;
use crate::interprete::Regole;
use crate::parole;
use crate::siglip::Siglip;
use crate::specialisti::Specialisti;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const DIZIONARIO: &str = include_str!("../../../../Risorse/dizionario.json");

/// Cartelle che non contengono foto sviluppate (D63, SPEC §5): i RAW e le scansioni dei negativi.
const SALTA: [&str; 2] = ["raw", "scansione"];

/// Le foto da analizzare sotto `radice`, in ordine di percorso, e le cartelle che non si sono lette.
/// Salta file e cartelle nascosti, le cartelle `raw` e `scansione`, i collegamenti simbolici e i formati che `apri` non legge.
// shortcut: le scansioni dei negativi dell'archivio vecchio, fuori da `scansione/`, entrano; i profili (D54) e lo scanner nell'EXIF (D137) le distingueranno.
pub fn foto_da_analizzare(radice: &Path) -> (Vec<PathBuf>, Vec<String>) {
    let (mut foto, mut errori, mut coda) = (vec![], vec![], vec![radice.to_path_buf()]);
    while let Some(c) = coda.pop() {
        let voci = match std::fs::read_dir(&c) {
            Ok(v) => v,
            Err(e) => {
                errori.push(format!("{}: {e}", c.display()));
                continue;
            }
        };
        for e in voci {
            // un errore del disco a metà elenco si dice: se no mancherebbero foto in silenzio
            let (e, tipo) = match e.and_then(|e| e.file_type().map(|t| (e, t))) {
                Ok(x) => x,
                Err(x) => {
                    errori.push(format!("{}: {x}", c.display()));
                    continue;
                }
            };
            let nome = e.file_name().to_string_lossy().to_lowercase();
            if nome.starts_with('.') {
                continue;
            }
            if tipo.is_dir() && !SALTA.contains(&nome.as_str()) {
                coda.push(e.path());
            } else if tipo.is_file() && crate::e_foto_aperta(&e.path()) {
                foto.push(e.path());
            }
        }
    }
    foto.sort();
    (foto, errori)
}

/// I modelli e il dizionario caricati una volta, per tutte le foto.
pub struct Riconoscitore {
    siglip: Siglip,
    specialisti: Specialisti,
    regole: Regole,
    pub dizionario: Dizionario,
    frasi: Vec<(String, Vec<f32>)>,
    soglia: f32,
}

impl Riconoscitore {
    /// `modelli` contiene SigLIP (vista, testo, tokenizer) e i quattro specialisti.
    pub fn carica(modelli: &Path, soglia: f32) -> Result<Self, String> {
        let mut siglip = Siglip::carica(modelli)?;
        let specialisti = Specialisti::carica(modelli)?;
        let (dizionario, regole) = (Dizionario::leggi(DIZIONARIO)?, Regole::leggi(DIZIONARIO)?);
        let frasi = parole::codifica_frasi(&mut siglip, &dizionario, modelli)?;
        Ok(Riconoscitore { siglip, specialisti, regole, dizionario, frasi, soglia })
    }

    /// Cambia col dizionario o con la soglia: una foto analizzata con un'altra versione si rianalizza.
    pub fn versione(&self) -> String {
        versione(&self.dizionario, self.soglia)
    }

    /// Gli id delle voci per la foto, come Archivista server (`/foto`): SigLIP (al massimo 8) più gli specialisti.
    pub fn parole(&mut self, img: &image::DynamicImage) -> Result<Vec<String>, String> {
        let misure = self.specialisti.misura(img);
        if misure.volti.is_none() || misure.persone.is_none() || misure.places365.is_none() || misure.oiv7.is_none() {
            return Err("uno specialista non ha risposto: la foto resta da rifare".into()); // il motivo è su stderr
        }
        let impronta = self.siglip.immagine(img)?;
        let fr: Vec<(&str, &[f32])> = self.frasi.iter().map(|(i, v)| (i.as_str(), v.as_slice())).collect();
        let prob = parole::probabilita_per_voce(&fr, &impronta);
        // le regole siglip le sceglie già `scegli`: all'interprete vanno solo gli specialisti
        let accese = self.regole.interprete(&misure, &HashMap::new(), self.soglia);
        let diz = &self.dizionario;
        let scelte = parole::componi(parole::scegli(&prob, self.soglia), &accese, &prob, self.soglia, |id| diz.voce(id).is_some_and(|v| v.scrivi));
        Ok(scelte.into_iter().map(|(id, _)| id).collect())
    }
}

fn versione(d: &Dizionario, soglia: f32) -> String {
    format!("{}|{soglia}", d.versione)
}

#[cfg(test)]
mod test {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn cartella() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!("archivista-analisi-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    fn file(p: &Path, testo: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, testo).unwrap();
    }

    #[test]
    fn trova_le_sviluppate_e_salta_raw_scansioni_e_nascosti() {
        let r = cartella();
        for f in ["a/1.jpg", "a/2.TIF", "a/raw/3.jpg", "a/scansione/4.tif", "a/conversione/5.tif", "a/.nascosta/6.jpg", "a/._7.jpg", "a/8.NEF", "a/9.jpg.xmp", "b/c/10.jpeg"] {
            file(&r.join(f), "x");
        }
        let (foto, errori) = foto_da_analizzare(&r);
        let rel: Vec<_> = foto.iter().map(|p| p.strip_prefix(&r).unwrap().to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/")).collect();
        assert_eq!(rel, ["a/1.jpg", "a/2.TIF", "a/conversione/5.tif", "b/c/10.jpeg"]);
        assert!(errori.is_empty());
        let (_, errori) = foto_da_analizzare(&r.join("non-c-e"));
        assert_eq!(errori.len(), 1, "una cartella illeggibile si dice, non ferma");
    }
}
