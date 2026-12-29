//! Prova dell'Analisi dell'archivio (SPEC §4.9). Senza `--scrivi` accanto alle foto non scrive niente; con `--scrivi`
//! mette le parole nei sidecar `.xmp` (le foto non si toccano mai).
//! Uso: analisi <cartella modelli> <cartella foto> <risultati.tsv> [--soglia 0.01] [--scrivi]
//! Scrive in `risultati.tsv` una riga per foto: percorso, secondi, parole. Rilanciato con lo stesso file riprende da dove era;
//! le foto non lette stanno solo su stderr e al giro dopo si ritentano.
use nucleo::analisi::{foto_da_analizzare, Riconoscitore};
use nucleo::sidecar::{self, Scrittura};
use std::collections::{BTreeMap, HashSet};
use std::io::{Seek, SeekFrom, Write};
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
    let (mut pos, mut soglia, mut scrivi) = (vec![], 0.01_f32, false);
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

    let t = Instant::now();
    let mut r = Riconoscitore::carica(Path::new(&pos[0]), soglia)?;
    let testata = format!("# analisi {}{}", r.versione(), if scrivi { " scritte" } else { "" });
    let prima = match std::fs::read_to_string(risultati) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", risultati.display())),
    };
    if !prima.is_empty() && prima.lines().next() != Some(testata.as_str()) {
        return Err(format!("{}: non è di questa analisi (dizionario, soglia o `--scrivi` diversi): usa un file nuovo", risultati.display()));
    }
    // una riga tagliata da un'interruzione non finisce con «a capo»: non conta, e la foto si rifà
    let intere = prima.rfind('\n').map_or(0, |i| i + 1);
    let gia: HashSet<&str> = prima[..intere].lines().filter_map(|l| l.split('\t').next()).collect();
    // `write` e non `append`: su Windows un file aperto in coda non si può accorciare
    let mut out = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(risultati).map_err(|e| e.to_string())?;
    out.set_len(intere as u64).and_then(|_| out.seek(SeekFrom::End(0))).map_err(|e| e.to_string())?;
    if intere == 0 {
        writeln!(out, "{testata}").map_err(|e| e.to_string())?;
    }

    let (foto, cartelle_non_lette) = foto_da_analizzare(radice);
    eprintln!("modelli pronti in {:.0} s · {} foto sotto {}", t.elapsed().as_secs_f32(), foto.len(), radice.display());
    cartelle_non_lette.iter().for_each(|e| eprintln!("cartella non letta: {e}"));
    let nome = |f: &Path| f.to_string_lossy().replace(['\t', '\n', '\r'], " ");
    let da_fare: Vec<_> = foto.iter().filter(|f| !gia.contains(nome(f).as_str())).collect();

    if scrivi {
        // resoconto prima della prima scrittura (D152)
        let (mut nuovi, mut saltate) = (0, BTreeMap::<_, usize>::new());
        for f in &da_fare {
            match sidecar::motivo_per_saltare(f) {
                Ok(Some(motivo)) => *saltate.entry(motivo).or_default() += 1,
                Ok(None) => nuovi += !sidecar::percorso(f).exists() as usize,
                Err(e) => eprintln!("{}: {e}", f.display()),
            }
        }
        eprintln!("scriverò fino a {nuovi} sidecar nuovi");
        saltate.iter().for_each(|(motivo, n)| eprintln!("  salto {n} foto che {motivo}"));
    }

    let (mut fatte, mut senza_parole, mut errori) = (0, 0, 0);
    let (mut creati, mut aggiornati, mut saltati) = (0, 0, 0);
    let t = Instant::now();
    for (i, f) in da_fare.iter().enumerate() {
        if i % 100 == 0 && i > 0 {
            let s = t.elapsed().as_secs_f32() / i as f32;
            eprintln!("{i} di {} · {s:.2} s a foto · ne mancano circa {:.0} min", da_fare.len(), s * (da_fare.len() - i) as f32 / 60.0);
        }
        let t1 = Instant::now();
        // un decoder che va in panico davanti a un file strano non ferma l'analisi
        let esito = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| nucleo::apri(f).map_err(|e| e.to_string()).and_then(|img| r.parole(&img))));
        match esito.unwrap_or_else(|_| Err("errore interno leggendo la foto".into())) {
            Ok(ids) => {
                if scrivi {
                    match nucleo::scrittura::scrivi(&r.dizionario, f, &ids) {
                        Ok(Scrittura::Creato) => creati += 1,
                        Ok(Scrittura::Aggiornato) => aggiornati += 1,
                        Ok(Scrittura::Invariato) => {}
                        Ok(Scrittura::Saltato(_)) => saltati += 1,
                        Err(e) => {
                            errori += 1;
                            eprintln!("{e}");
                            continue; // senza la riga nei risultati, al giro dopo si ritenta
                        }
                    }
                }
                fatte += 1;
                senza_parole += ids.is_empty() as usize;
                let parole: Vec<&str> = ids.iter().filter_map(|id| r.dizionario.voce(id)).map(|v| v.it.as_str()).collect();
                writeln!(out, "{}\t{:.2}\t{}", nome(f), t1.elapsed().as_secs_f32(), parole.join(", ")).map_err(|e| format!("{}: {e}", risultati.display()))?;
            }
            Err(e) => {
                errori += 1;
                eprintln!("{}: {e}", f.display());
            }
        }
    }
    eprintln!(
        "fine: {} foto · analizzate ora {fatte} ({senza_parole} senza parole) · già fatte {} · errori {errori} · cartelle non lette {}",
        foto.len(),
        foto.len() - da_fare.len(),
        cartelle_non_lette.len()
    );
    if scrivi {
        eprintln!("sidecar creati {creati} · aggiornati {aggiornati} · foto saltate {saltati}");
    }
    Ok(())
}
