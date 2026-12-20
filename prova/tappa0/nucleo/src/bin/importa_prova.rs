//! Legge una scheda o una cartella in sola lettura e stampa ciò che Importa propone: `importa_prova <cartella>`.
//! Con `importa_prova <cartella> <archivio di prova>` copia anche, come foto digitali coi tagli proposti e senza nomi.
use nucleo::importa::{blocchi, leggi_scheda, proponi_tagli, Dettagli, Destinazioni, Registro, Tipo};

fn main() {
    let c = std::env::args().nth(1).expect("uso: importa_prova <cartella>");
    let t = std::time::Instant::now();
    let s = leggi_scheda(std::path::Path::new(&c)).expect("cartella illeggibile");
    let modelli: std::collections::BTreeSet<_> = s.scatti.iter().map(|x| x.modello.as_str()).collect();
    println!("{} scatti con data, {} senza, letti in {} ms · modelli {modelli:?}", s.scatti.len(), s.senza_data.len(), t.elapsed().as_millis());
    for x in s.senza_data.iter().take(5) {
        println!("  senza data: {}", x.percorso.display());
    }
    for tipo in [Tipo::Digitale, Tipo::Pellicola] {
        let b = blocchi(s.scatti.len(), &proponi_tagli(&s.scatti, tipo));
        println!("{tipo:?}: {} blocchi", b.len());
        for r in b {
            let d = |i: usize| s.scatti[i].data.clone().unwrap_or_default();
            println!("  {:>4} foto  {} → {}", r.len(), d(r.start), d(r.end - 1));
        }
    }
    let Some(archivio) = std::env::args().nth(2).map(std::path::PathBuf::from) else { return };
    let reg = archivio.with_extension("registro.json");
    let mut r = Registro::leggi(&reg).unwrap();
    let tagli = proponi_tagli(&s.scatti, Tipo::Digitale);
    let n = blocchi(s.scatti.len(), &tagli).len();
    let dest = Destinazioni { archivio: &archivio, sicurezza: None, altri: None };
    if r.in_corso.is_empty() {
        r.prepara(Tipo::Digitale, &s.scatti, &tagli, &vec![Dettagli::default(); n], &Default::default(), &dest).unwrap();
    }
    let (f, b) = r.riepilogo();
    println!("da copiare: {f} file, {} MB", b / 1_000_000);
    let t = std::time::Instant::now();
    let e = r.copia(&dest, &reg, |_, _| {}).unwrap();
    println!("copiati {}, già presenti {}, in {} s: {:?}", e.copiati, e.gia_presenti, t.elapsed().as_secs(), e.cartelle);
}
