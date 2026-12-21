//! Impronta stabile di una foto: la chiave con cui il database riconosce lo stesso file dopo uno spostamento,
//! un cambio di nome o un disco che cambia percorso (SPEC §6 «identità per impronta», D156, D157).
//! Stesso formato di FotoTag (`Immagini.impronta`): `<byte>-<sha256 dei primi 64 KB>-<sha256 degli ultimi 64 KB>`,
//! così il database di FotoTag si può riprendere senza ricalcolare nulla (SPEC §7).
//! Le foto non cambiano mai da sole (SPEC §2 regola 5) e i sidecar sono file a parte: l'impronta resta uguale.
//! Cambia solo se un programma riscrive la foto, o con «Scrivi nei file» (D4): lì chi scrive la foto
//! deve poi chiamare `Db::cambia_impronta(percorso, vecchia, nuova)`, prima di `registra` del file riscritto.
// shortcut: si leggono solo i 64 KB iniziali e finali; una modifica che lascia uguali dimensione, testa e coda
// (per esempio un ritocco in mezzo a un TIFF) non si vede. Se serve, aggiungere un pezzo preso a metà.
use sha2::{Digest, Sha256};
use std::io::{Error, ErrorKind, Read, Seek, SeekFrom};
use std::path::Path;

const BLOCCO: u64 = 65_536;

fn sha(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

/// Impronta del file. Un file vuoto non ne ha: è un errore, non un'impronta uguale per tutti i file vuoti.
pub fn impronta(file: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(file)?;
    let n = f.metadata()?.len();
    if n == 0 {
        return Err(Error::new(ErrorKind::InvalidData, format!("{}: file vuoto, nessuna impronta", file.display())));
    }
    let mut testa = vec![0u8; n.min(BLOCCO) as usize];
    f.read_exact(&mut testa)?;
    let mut coda = vec![0u8; n.min(BLOCCO) as usize];
    f.seek(SeekFrom::Start(n.saturating_sub(BLOCCO)))?;
    f.read_exact(&mut coda)?; // read_exact: un file accorciato mentre si legge è un errore, non un'impronta sbagliata
    Ok(format!("{n}-{}-{}", sha(&testa), sha(&coda)))
}

#[cfg(test)]
mod test {
    use super::*;

    fn cartella(nome: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("archivista-{nome}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn formato_come_fototag() {
        let d = cartella("impronta-formato");
        std::fs::write(d.join("a"), b"abc").unwrap();
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(impronta(&d.join("a")).unwrap(), format!("3-{abc}-{abc}"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn stabile_con_spostamento_e_nome_nuovo_cambia_con_testa_coda_o_dimensione() {
        let d = cartella("impronta-stabile");
        let base: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
        std::fs::write(d.join("a.nef"), &base).unwrap();
        let i = impronta(&d.join("a.nef")).unwrap();
        std::fs::create_dir_all(d.join("altra")).unwrap();
        std::fs::rename(d.join("a.nef"), d.join("altra/b.NEF")).unwrap();
        assert_eq!(impronta(&d.join("altra/b.NEF")).unwrap(), i, "spostata e rinominata: stessa foto");
        let con = |f: &dyn Fn(&mut Vec<u8>)| {
            let mut v = base.clone();
            f(&mut v);
            std::fs::write(d.join("x"), v).unwrap();
            impronta(&d.join("x")).unwrap()
        };
        assert_ne!(con(&|v| v[10] ^= 1), i, "testa cambiata");
        assert_ne!(con(&|v| *v.last_mut().unwrap() ^= 1), i, "coda cambiata");
        assert_ne!(con(&|v| v.push(0)), i, "dimensione cambiata");
        assert_eq!(con(&|v| v[150_000] ^= 1), i, "limite noto: una modifica a metà non si vede");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn file_piccolo_e_confine_dei_64_kb() {
        let d = cartella("impronta-piccolo");
        for n in [1usize, 65_535, 65_536, 65_537, 131_072, 131_073] {
            std::fs::write(d.join("f"), vec![7u8; n]).unwrap();
            assert!(impronta(&d.join("f")).unwrap().starts_with(&format!("{n}-")), "{n} byte");
        }
        std::fs::write(d.join("v"), b"").unwrap();
        assert!(impronta(&d.join("v")).is_err(), "file vuoto: nessuna impronta");
        assert!(impronta(&d.join("manca")).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
