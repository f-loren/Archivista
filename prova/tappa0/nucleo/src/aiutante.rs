//! Il riconoscimento in un processo a parte (D153): un modello che si blocca o cade su una foto non chiude l'app e non
//! perde il lavoro. L'app avvia se stessa con `ARGOMENTO`, le passa l'elenco delle foto e ne legge i messaggi; se cade,
//! riparte dalla foto dopo.
use crate::analisi::{analizza, dizionario, riconosci, versione, Messaggio, SOGLIA};
use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

/// Primo argomento del programma quando fa da aiutante; poi database, modelli, cache e cartella delle foto.
pub const ARGOMENTO: &str = "--aiutante-analisi";
/// Quante volte di fila può cadere senza finire nemmeno una foto.
const CADUTE: usize = 5;
/// Il motivo di una foto non letta perché l'aiutante è caduto o non rispondeva più.
pub const BLOCCATA: &str = "il riconoscimento si è bloccato su questa foto";
/// Quanto può durare ancora l'aiutante dopo la fermata: se il modello è bloccato, e l'app chiusa, nessun altro lo spegne.
const CONGEDO: Duration = Duration::from_secs(60);
const PASSO: Duration = Duration::from_millis(200);

/// Il comando che avvia `programma` come aiutante.
pub fn comando(programma: &Path, db: &Path, modelli: &Path, cache: &Path, radice: &Path) -> Command {
    let mut c = Command::new(programma);
    c.arg(ARGOMENTO).args([db, modelli, cache, radice]).env("ORT_DISABLE_TELEMETRY", "1"); // D2
    c
}

/// Il lavoro dell'aiutante: `argomenti` sono quelli dopo `ARGOMENTO`. Sull'ingresso arrivano le foto, una stringa JSON per riga,
/// poi una riga vuota; quando l'ingresso si chiude (fermata, o app chiusa) finisce la foto che ha in mano e smette.
pub fn aiutante(argomenti: impl Iterator<Item = OsString>) {
    let fine = match lavora(&argomenti.map(PathBuf::from).collect::<Vec<_>>()) {
        Ok(()) => Messaggio::Fine,
        Err(e) => Messaggio::Errore(e),
    };
    manda(&fine).ok();
}

fn manda(m: &Messaggio) -> std::io::Result<()> {
    let mut o = std::io::stdout().lock();
    writeln!(o, "{}", serde_json::to_string(m)?)?;
    o.flush()
}

fn lavora(a: &[PathBuf]) -> Result<(), String> {
    let [db, modelli, cache, radice] = a else { return Err("argomenti dell'aiutante sbagliati".into()) };
    let mut foto = vec![];
    for r in std::io::stdin().lines() {
        let r = r.map_err(|e| e.to_string())?;
        if r.is_empty() {
            break;
        }
        foto.push(PathBuf::from(serde_json::from_str::<String>(&r).map_err(|e| e.to_string())?));
    }
    static FERMA: AtomicBool = AtomicBool::new(false);
    std::thread::spawn(|| {
        std::io::copy(&mut std::io::stdin(), &mut std::io::sink()).ok();
        FERMA.store(true, Ordering::Relaxed);
        std::thread::sleep(CONGEDO);
        std::process::exit(1);
    });
    let (d, mut db) = (dizionario()?, crate::db::Db::apri(db)?);
    let v = versione(&d, SOGLIA);
    analizza(&foto, radice, &mut db, (&d, &v), true, || riconosci(modelli, SOGLIA, Some(cache.clone())), &|| FERMA.load(Ordering::Relaxed), &mut |m| {
        if manda(&m).is_err() {
            FERMA.store(true, Ordering::Relaxed); // non ascolta più nessuno
        }
    })
}

/// Dall'app: avvia l'aiutante e passa a `di` i suoi messaggi finché le foto sono finite o `ferma` diventa vero. Se cade o tace per
/// `attesa`, la foto che aveva in mano risulta non letta e un altro aiutante riprende dalla successiva.
pub fn dirigi(mut comando: impl FnMut() -> Command, foto: Vec<String>, attesa: Duration, ferma: &AtomicBool, di: &mut dyn FnMut(Messaggio)) -> Result<(), String> {
    let mut da_fare = VecDeque::from(foto);
    let mut cadute = 0;
    while !da_fare.is_empty() && !ferma.load(Ordering::Relaxed) {
        let mut figlio = comando().stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|e| format!("riconoscimento non avviato: {e}"))?;
        let mut ingresso = figlio.stdin.take();
        let mut righe: String = da_fare.iter().map(|f| serde_json::to_string(f).unwrap() + "\n").collect();
        righe.push('\n');
        ingresso.as_mut().unwrap().write_all(righe.as_bytes()).ok(); // se è già caduto se ne accorge chi legge
        let (tx, rx) = channel();
        let uscita = BufReader::new(figlio.stdout.take().unwrap());
        std::thread::spawn(move || {
            // una riga che non è un messaggio (una libreria che stampa) si ignora
            for m in uscita.lines().map_while(Result::ok).filter_map(|r| serde_json::from_str::<Messaggio>(&r).ok()) {
                if tx.send(m).is_err() {
                    break;
                }
            }
        });
        let (mut in_mano, mut carica, mut esito) = (false, false, None);
        // si contano le attese, non l'orologio: un computer che si risveglia non è un aiutante bloccato
        let mut silenzio = Duration::ZERO;
        while esito.is_none() {
            if ferma.load(Ordering::Relaxed) {
                ingresso = None;
                if carica {
                    break; // preparare i modelli può durare minuti e non si interrompe da dentro; non c'è niente a metà
                }
            }
            match rx.recv_timeout(PASSO) {
                Ok(m) => {
                    silenzio = Duration::ZERO;
                    match &m {
                        Messaggio::Caricamento => carica = true,
                        Messaggio::Riconosce => (in_mano, carica) = (true, false),
                        Messaggio::Fatta { .. } | Messaggio::NonLetta { .. } => {
                            in_mano = false;
                            cadute = 0;
                            da_fare.pop_front(); // le foto finiscono nell'ordine in cui sono state date
                        }
                        Messaggio::Errore(e) => esito = Some(Err(e.clone())),
                        Messaggio::Fine => esito = Some(Ok(())),
                    }
                    if esito.is_none() {
                        di(m);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    silenzio += PASSO;
                    // sul Mac la prima preparazione dei modelli può durare parecchi minuti
                    if silenzio > if carica { attesa * 4 } else { attesa } {
                        break;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        drop(ingresso);
        if esito.is_none() {
            figlio.kill().ok();
        }
        figlio.wait().ok();
        if let Some(e) = esito {
            return e;
        }
        if carica && ferma.load(Ordering::Relaxed) {
            return Ok(());
        }
        if in_mano {
            if let Some(foto) = da_fare.pop_front() {
                di(Messaggio::NonLetta { foto, motivo: BLOCCATA.into() });
            }
        }
        cadute += 1;
        if cadute == CADUTE {
            return Err(format!("il riconoscimento si è interrotto {CADUTE} volte di seguito"));
        }
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod test {
    use super::*;
    use crate::analisi::Sidecar;

    /// Un aiutante finto: legge le foto, le finisce tutte, ma su «cade» si chiude e su «tace» non risponde più.
    const FINTO: &str = r#"
        v=""; while read -r r && [ -n "$r" ]; do v="$v $r"; done
        echo '"Caricamento"'; echo 'rumore di una libreria'
        for f in $v; do
          echo '"Riconosce"'
          case $f in *cade*) exit 9;; *tace*) exec sleep 60;; esac
          echo "{\"Fatta\":{\"foto\":$f,\"parole\":[],\"sidecar\":\"Creato\"}}"
        done
        echo '"Fine"'"#;

    fn prova(script: &str, foto: &[&str], ferma: &AtomicBool, dopo: impl Fn(&Messaggio)) -> (Result<(), String>, Vec<String>) {
        let mut v = vec![];
        let c = || {
            let mut c = Command::new("sh");
            c.args(["-c", script]);
            c
        };
        let r = dirigi(c, foto.iter().map(|s| s.to_string()).collect(), Duration::from_millis(600), ferma, &mut |m| {
            dopo(&m);
            match m {
                Messaggio::Fatta { foto, sidecar: Sidecar::Creato, .. } => v.push(foto),
                Messaggio::NonLetta { foto, .. } => v.push(format!("non letta {foto}")),
                _ => {}
            }
        });
        (r, v)
    }

    #[test]
    fn riparte_dalla_foto_dopo_quella_che_lo_blocca() {
        let (r, v) = prova(FINTO, &["1", "cade", "2", "tace", "3"], &AtomicBool::new(false), |_| ());
        assert_eq!(r, Ok(()));
        assert_eq!(v, ["1", "non letta cade", "2", "non letta tace", "3"]);
    }

    #[test]
    fn se_cade_sempre_si_ferma() {
        let (r, v) = prova(FINTO, &["cade"; 9], &AtomicBool::new(false), |_| ());
        assert!(r.unwrap_err().contains("5 volte"));
        assert_eq!(v.len(), 5);
        let (r, v) = prova("exit 1", &["1"], &AtomicBool::new(false), |_| ());
        assert!(r.is_err() && v.is_empty(), "senza una foto in mano nessuna ha la colpa");
        let (r, _) = prova(r#"echo '{"Errore":"manca un modello"}'"#, &["1"], &AtomicBool::new(false), |_| ());
        assert_eq!(r, Err("manca un modello".into()));
    }

    #[test]
    fn la_fermata_non_aspetta_la_preparazione_dei_modelli() {
        let (ferma, t) = (AtomicBool::new(false), std::time::Instant::now());
        let (r, v) = prova(r#"echo '"Caricamento"'; exec sleep 60"#, &["1"], &ferma, |_| ferma.store(true, Ordering::Relaxed));
        assert_eq!((r, v), (Ok(()), vec![]), "nessuna foto ha la colpa");
        assert!(t.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn la_fermata_chiude_l_ingresso() {
        // finisce una foto e poi aspetta che l'ingresso si chiuda
        let script = r#"while read -r r && [ -n "$r" ]; do :; done
            echo '{"Fatta":{"foto":"1","parole":[],"sidecar":"Creato"}}'; cat >/dev/null; echo '"Fine"'"#;
        let ferma = AtomicBool::new(false);
        let (r, v) = prova(script, &["1", "2"], &ferma, |_| ferma.store(true, Ordering::Relaxed));
        assert_eq!((r, v), (Ok(()), vec!["1".to_string()]));
    }
}
