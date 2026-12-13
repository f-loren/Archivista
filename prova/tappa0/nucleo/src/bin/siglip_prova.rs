//! Prova SigLIP: tempo a foto e ricerca a parole su una cartella.
//! Uso: siglip_prova <cartella modelli> <cartella foto> [frase…]
//!      siglip_prova <cartella modelli> --vettori <foto…>   (stampa i vettori in JSON, per il confronto con Python)
use nucleo::siglip::{coseno, Siglip};
use std::time::Instant;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let t = Instant::now();
    let mut s = Siglip::carica(a[0].as_ref())?;
    eprintln!("caricamento {:.1} s · {}", t.elapsed().as_secs_f32(), s.descrivi());

    if a[1] == "--vettori" {
        let mut out = vec![];
        for f in &a[2..] {
            let img = nucleo::apri(f.as_ref()).map_err(|e| e.to_string())?;
            out.push(format!("{:?}", s.immagine(&img)?));
        }
        println!("[{}]", out.join(","));
        return Ok(());
    }

    let foto = nucleo::foto_in(a[1].as_ref()).map_err(|e| e.to_string())?;
    let (mut t_apri, mut t_modello, mut vettori) = (vec![], vec![], vec![]);
    for f in &foto {
        let t = Instant::now();
        let img = match nucleo::apri(f) { Ok(i) => i, Err(e) => { eprintln!("{}: {e}", f.display()); continue } };
        let t1 = Instant::now();
        vettori.push((f, s.immagine(&img)?));
        t_apri.push((t1 - t).as_secs_f32());
        t_modello.push(t1.elapsed().as_secs_f32());
    }
    let media = |v: &[f32]| v[1..].iter().sum::<f32>() / (v.len() - 1) as f32; // la prima compila il modello
    println!("{} foto · prima foto {:.2} s · poi a foto: apertura JPEG {:.3} s + modello {:.3} s = {:.3} s",
        vettori.len(), t_apri[0] + t_modello[0], media(&t_apri), media(&t_modello), media(&t_apri) + media(&t_modello));

    for frase in &a[2..] {
        let t = Instant::now();
        let q = s.testo(frase)?;
        let mut r: Vec<_> = vettori.iter().map(|(f, v)| (coseno(&q, v), f)).collect();
        r.sort_by(|x, y| y.0.total_cmp(&x.0));
        println!("\n«{frase}» ({:.0} ms)", t.elapsed().as_secs_f32() * 1000.0);
        for (c, f) in r.iter().take(12) {
            println!("  {c:.3}  {}", f.file_name().unwrap().to_string_lossy());
        }
        println!("  … ultime: {}", r.iter().rev().take(3).map(|(c, f)| format!("{} {c:.3}", f.file_name().unwrap().to_string_lossy())).collect::<Vec<_>>().join(", "));
    }
    Ok(())
}
