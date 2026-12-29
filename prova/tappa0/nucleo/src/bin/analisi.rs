//! Prova dell'Analisi dell'archivio (SPEC §4.9). Senza `--scrivi` accanto alle foto non scrive niente; con `--scrivi`
//! mette le parole nei sidecar `.xmp` (le foto non si toccano mai).
//! Uso: analisi <cartella modelli> <cartella foto> <risultati.tsv> [--soglia 0.01] [--scrivi]
//! Scrive in `risultati.tsv` una riga per foto: percorso, secondi, parole. Accanto tiene un database suo (`risultati.db`), non
//! quello dell'app: rilanciato con lo stesso file riprende da dove era, e il TSV si riscrive per intero.
use nucleo::analisi::{analizza, dizionario, foto_da_analizzare, resoconto, riconosci, versione, Messaggio, Sidecar, SOGLIA};
use std::io::Write;
use std::path::Path;
use std::time::Instant;

fn main() {
    if let Err(e) = prova() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn prova() -> Result<(), String> {
    std::env::set_var("ORT_DISABLE_TELEMETRY", "1"); // D2
    let (mut pos, mut soglia, mut scrivi) = (vec![], SOGLIA, false);
    let mut a = std::env::args().skip(1);
    while let Some(x) = a.next() {
        match x.as_str() {
            "--soglia" => soglia = a.next().and_then(|s| s.parse().ok()).unwrap_or(f32::NAN),
            "--scrivi" => scrivi = true,
            _ => pos.push(x),
        }
    }
    if pos.len() != 3 || !(soglia > 0.0 && soglia < 1.0) {
        return Err("uso: analisi <cartella modelli> <cartella foto> <risultati.tsv> [--soglia 0.01] [--scrivi]".into());
    }
    let (radice, risultati) = (Path::new(&pos[1]), Path::new(&pos[2]));
    // il file dei risultati non deve finire fra le foto
    let cartella = risultati.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let vera = |p: &Path| p.canonicalize().map_err(|e| format!("{}: {e}", p.display()));
    if vera(cartella)?.starts_with(vera(radice)?) {
        return Err("il file dei risultati è dentro la cartella delle foto: scegline un'altra".into());
    }
    let mut db = nucleo::db::Db::apri(&risultati.with_extension("db"))?;
    let d = dizionario()?;
    let v = versione(&d, soglia);

    let r = resoconto(radice, |f, m| db.gia_analizzata(f, m, &v), &|| false)?;
    r.errori.iter().for_each(|e| eprintln!("non letta: {e}"));
    eprintln!("{} foto sotto {}, da analizzare {}", r.foto, radice.display(), r.da_analizzare);
    if scrivi {
        // resoconto prima della prima scrittura (D152)
        eprintln!("scriverò fino a {} sidecar nuovi", r.nuovi);
        r.saltate.iter().for_each(|(motivo, n)| eprintln!("  salto {n} foto che {motivo}"));
    }

    let errore = |e: std::io::Error| format!("{}: {e}", risultati.display());
    let mut out = std::fs::File::create(risultati).map_err(errore)?;
    let mut foto = foto_da_analizzare(radice).0;
    db.noti_prima(&mut foto);
    let (mut fatte, mut senza_parole, mut errori) = (0, 0, 0);
    let (mut creati, mut aggiornati, mut saltati) = (0, 0, 0);
    let (mut t, inizio, mut scritto) = (Instant::now(), Instant::now(), Ok(()));
    analizza(&foto, radice, &mut db, (&d, &v), scrivi, || riconosci(Path::new(&pos[0]), soglia, None), &|| false, &mut |m| match m {
        Messaggio::Caricamento => eprintln!("caricamento dei modelli"),
        Messaggio::Riconosce => t = Instant::now(),
        Messaggio::Fatta { foto: f, parole, sidecar } => {
            fatte += 1;
            senza_parole += parole.is_empty() as usize;
            match sidecar {
                Sidecar::Creato => creati += 1,
                Sidecar::Aggiornato => aggiornati += 1,
                Sidecar::Invariato => {}
                Sidecar::Saltata(_) => saltati += 1,
                Sidecar::Errore(e) => {
                    errori += 1;
                    eprintln!("{e}");
                }
            }
            if scritto.is_ok() {
                scritto = writeln!(out, "{}\t{:.2}\t{}", f.replace(['\t', '\n', '\r'], " "), t.elapsed().as_secs_f32(), parole.join(", "));
            }
            t = Instant::now();
            if fatte % 100 == 0 {
                eprintln!("{fatte} di {} · {:.0} s", foto.len(), inizio.elapsed().as_secs_f32());
            }
        }
        Messaggio::NonLetta { foto, motivo } => {
            errori += 1;
            eprintln!("{foto}: {motivo}");
        }
        Messaggio::Errore(_) | Messaggio::Fine => {}
    })?;
    scritto.map_err(errore)?;
    eprintln!("fine: {} foto · analizzate {fatte} ({senza_parole} senza parole) · errori {errori}", foto.len());
    if scrivi {
        eprintln!("sidecar creati {creati} · aggiornati {aggiornati} · foto saltate {saltati}");
    }
    Ok(())
}
