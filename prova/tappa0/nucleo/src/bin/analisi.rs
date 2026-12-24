//! Analisi dell'archivio da riga di comando, finché non c'è la sua schermata (SPEC §4.9).
//! Uso: analisi <cartella modelli> <database> <cartella foto> [--scrivi] [--soglia 0.01]
//! Senza `--scrivi` accanto alle foto non scrive niente: stampa per ogni foto, separati da tabulazioni, percorso, di chi è
//! il sidecar (nuovo, nostro, di altri) e le parole; alla fine il resoconto (D152). Il database registra solo le impronte.
//! Con `--scrivi` scrive i sidecar e riprende da dove era: le foto già analizzate con lo stesso dizionario e la stessa soglia si saltano.
use nucleo::analisi::{foto_da_analizzare, nomi, scrivi, Riconoscitore};
use nucleo::xmp::{proprietario, Proprietario};
use std::path::Path;
use std::time::Instant;

fn main() {
    std::env::set_var("ORT_DISABLE_TELEMETRY", "1"); // D2
    let (mut pos, mut scrivere, mut soglia) = (vec![], false, 0.01_f32);
    let mut a = std::env::args().skip(1);
    while let Some(x) = a.next() {
        match x.as_str() {
            "--scrivi" => scrivere = true,
            "--soglia" => soglia = a.next().and_then(|s| s.parse().ok()).unwrap_or(f32::NAN),
            _ => pos.push(x),
        }
    }
    if pos.len() != 3 || !(soglia > 0.0 && soglia < 1.0) {
        eprintln!("uso: analisi <cartella modelli> <database> <cartella foto> [--scrivi] [--soglia 0.01]");
        std::process::exit(2);
    }
    let (modelli, db_file, radice) = (Path::new(&pos[0]), Path::new(&pos[1]), Path::new(&pos[2]));

    let t = Instant::now();
    let mut r = Riconoscitore::carica(modelli, soglia).unwrap_or_else(|e| esci(&e));
    let versione = r.versione();
    let mut db = nucleo::db::Db::apri(db_file).unwrap_or_else(|e| esci(&e));
    let (foto, errori_cartelle) = foto_da_analizzare(radice);
    eprintln!("modelli pronti in {:.0} s · {} foto sotto {} · {}", t.elapsed().as_secs_f32(), foto.len(), radice.display(), if scrivere { "scrivo i sidecar" } else { "prova: non scrivo niente accanto alle foto" });
    for e in &errori_cartelle {
        eprintln!("cartella non letta: {e}");
    }

    let (mut gia, mut fatte, mut senza_parole, mut errori) = (0, 0, 0, 0);
    let (mut nuovi, mut nostri, mut di_altri) = (0, 0, 0);
    let t = Instant::now();
    for (i, f) in foto.iter().enumerate() {
        if i % 100 == 0 && i > 0 {
            let s = t.elapsed().as_secs_f32() / fatte.max(1) as f32;
            eprintln!("{i} di {} · {s:.2} s a foto · ne mancano circa {:.0} min", foto.len(), s * (foto.len() - i) as f32 / 60.0);
        }
        let imp = match db.registra(f) {
            Ok(i) => i,
            Err(e) => {
                errori += 1;
                eprintln!("{e}");
                continue;
            }
        };
        if db.analizzata(&imp, &versione).unwrap_or(false) {
            gia += 1;
            continue;
        }
        // un decoder che va in panico davanti a un file strano non ferma l'analisi
        let ids = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| nucleo::apri(f).map_err(|e| e.to_string()).and_then(|img| r.parole(&img)))) {
            Ok(Ok(ids)) => ids,
            Ok(Err(e)) => {
                errori += 1;
                eprintln!("{}: {e}", f.display());
                continue;
            }
            Err(_) => {
                errori += 1;
                eprintln!("{}: errore interno leggendo la foto", f.display());
                continue;
            }
        };
        fatte += 1;
        if ids.is_empty() {
            senza_parole += 1;
        }
        let chi = proprietario(&nucleo::sidecar::percorso(f));
        match chi {
            Proprietario::Assente => nuovi += 1,
            Proprietario::Nostro => nostri += 1,
            Proprietario::DiAltri => di_altri += 1,
        }
        let (soggetti, _) = nomi(&r.dizionario, &ids);
        println!("{}\t{}\t{}", f.display(), match chi { Proprietario::Assente => "nuovo", Proprietario::Nostro => "nostro", Proprietario::DiAltri => "di altri" }, soggetti.join(", "));
        if scrivere {
            match scrivi(&mut db, &r.dizionario, f, &imp, &ids) {
                Ok(_) => db.segna_analizzata(&imp, &versione).unwrap_or_else(|e| eprintln!("{e}")),
                Err(e) => {
                    errori += 1;
                    eprintln!("{}: sidecar non scritto: {e}", f.display());
                }
            }
        }
    }
    eprintln!(
        "fine: {} foto · analizzate ora {fatte} ({senza_parole} senza parole) · già fatte {gia} · errori {errori} · cartelle non lette {}",
        foto.len(),
        errori_cartelle.len()
    );
    eprintln!("sidecar {}: {nuovi} nuovi, {nostri} di Archivista, {di_altri} di altri programmi", if scrivere { "scritti" } else { "che si scriverebbero" });
}

fn esci(e: &str) -> ! {
    eprintln!("{e}");
    std::process::exit(1)
}
