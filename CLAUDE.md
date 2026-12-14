# Archivista

App per fotografi: importa le foto dalla scheda e le fa ritrovare con parole. Mac, Windows e Linux (D106), in Rust con Tauri 2 (D107, D108). Nasce da FotoTagMac, che resta come riferimento (`../FotoTagMac`, i suoi test dicono come si devono comportare le parti), e da FotoOrdinaMac, cancellata il 14/12/2026: per la parte Importa fa fede docs/SPEC.md.

## Progetto
- Skill: secondo la carta (plugin carta-skill) · Stato e consegna: TODO.md · Decisioni: tabella «Decisioni» in docs/INTENZIONI.md · Archivio: ../_archivio/
- Sessioni: chiudere verso 200k con consegna; dopo un'ora di pausa, sopra 150k sessione nuova
- Stack: Rust + Tauri 2, schermate in HTML semplice · Avvio: `cd prova/tappa0/app && CARGO_TARGET_DIR=../../../../_build/archivista-target cargo tauri dev` · Test: `cd prova/tappa0 && CARGO_TARGET_DIR=../../../_build/archivista-target cargo test -p nucleo` · Vedere l'app: screenshot dell'autore o controllo del computer col suo permesso
- Spec: docs/SPEC.md · Percorso: docs/PERCORSO.md · Backlog: TODO.md · Log modelli: docs/log-modelli.md · Ultimo audit: mai · Ultimo tagliando: mai
- Build solo in `../_build/archivista-target` (disco interno quasi pieno). ONNX Runtime sempre con `ORT_DISABLE_TELEMETRY=1` (D2). Mai scrivere nell'archivio vero né toccare i sidecar `.NEF.xmp` di darktable durante le prove.
- Repository pubblico su GitHub (D117), ramo `main`. Il ramo locale `master` è la storia privata prima della pubblicazione: mai inviarlo. Nel repository niente dati personali: nomi, email, percorsi del proprio disco, nomi di dischi di rete o di associazioni, foto vere; nei commit l'email noreply di GitHub.
