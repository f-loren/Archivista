//! Riscrive `Risorse/frasi.bin` quando cambia il dizionario. Uso: frasi <cartella con i modelli di SigLIP, testo compreso>
use nucleo::{dizionario::Dizionario, parole, siglip::Siglip};

fn main() -> Result<(), String> {
    std::env::set_var("ORT_DISABLE_TELEMETRY", "1");
    let cartella = std::env::args().nth(1).ok_or("uso: frasi <cartella dei modelli>")?;
    let d = Dizionario::leggi(include_str!("../../../../../Risorse/dizionario.json"))?;
    let b = parole::codifica_frasi(&mut Siglip::carica(cartella.as_ref())?, &d)?;
    let dest = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../Risorse/frasi.bin");
    std::fs::write(dest, &b).map_err(|e| format!("{dest}: {e}"))?;
    println!("{} frasi, {} byte in {dest}", parole::frasi(&d).len(), b.len());
    Ok(())
}
