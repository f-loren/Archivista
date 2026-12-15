//! Prova degli specialisti: `specialisti_prova <cartella_modelli> <foto>...` scrive una riga JSON per foto, con misure e tempi.
//! `parole` sono quelle accese dalle regole non-SigLIP del dizionario vero. Se manca un modello fra i tre scaricabili lo scarica; yolov8s-oiv7.onnx va messo a mano (vedi server/esporta_oiv7.sh).
use nucleo::specialisti::{scarica_modelli, Specialisti};
use std::path::Path;

fn main() {
    std::env::set_var("ORT_DISABLE_TELEMETRY", "1");
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 {
        eprintln!("uso: specialisti_prova <cartella_modelli> <foto>...");
        std::process::exit(2);
    }
    let cartella = Path::new(&a[0]);
    let mut s = scarica_modelli(cartella).and_then(|_| Specialisti::carica(cartella)).unwrap_or_else(|x| {
        eprintln!("{x}");
        std::process::exit(1);
    });
    for f in &a[1..] {
        match nucleo::apri(Path::new(f)) {
            Ok(img) => {
                let (m, t) = s.misura_con_tempi(&img);
                let parole = nucleo::interprete::interprete(include_str!("../../../../../Risorse/dizionario.json"), &m, &Default::default(), 1.0).unwrap();
                println!("{}", serde_json::json!({ "foto": f, "misure": m, "tempi": t, "parole": parole }));
            }
            Err(x) => eprintln!("{f}: {x}"),
        }
    }
}
