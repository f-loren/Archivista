# Archivista

App per fotografi: importa le foto dalla scheda e le fa ritrovare con parole. Mac, Windows e Linux (D106), in Rust con Tauri 2 (D107, D108). Nasce da FotoTagMac, che resta come riferimento (`../FotoTagMac`, i suoi test dicono come si devono comportare le parti), e da FotoOrdinaMac, cancellata il 14/12/2026: per la parte Importa fa fede docs/SPEC.md.

## Progetto
- Skill: secondo la carta (plugin carta-skill) · Stato e consegna: TODO.md · Decisioni: tabella «Decisioni» in docs/INTENZIONI.md · Archivio: ../_archivio/
- Sessioni: chiudere verso 200k con consegna; dopo un'ora di pausa, sopra 150k sessione nuova
- Stack: Rust + Tauri 2, schermate in HTML semplice · Avvio: `cd prova/tappa0/app && CARGO_TARGET_DIR=../../../../_build/archivista-target cargo tauri dev` · Test: `cd prova/tappa0 && CARGO_TARGET_DIR=../../../_build/archivista-target cargo test -p nucleo` · Vedere l'app: screenshot dell'autore o controllo del computer col suo permesso
- Spec: docs/SPEC.md · Percorso: docs/PERCORSO.md · Backlog: TODO.md · Log consegne: docs/log-consegne.md · Log modelli: docs/log-modelli.md · Ultimo audit: mai · Ultimo tagliando: 2026-12-14
- Build solo in `../_build/archivista-target` (disco interno quasi pieno). ONNX Runtime sempre con `ORT_DISABLE_TELEMETRY=1` (D2). Mai scrivere nell'archivio vero né toccare i sidecar `.NEF.xmp` di darktable durante le prove.
- Versione: alzare `version` in `prova/tappa0/app/tauri.conf.json`, commit, tag `vX.Y.Z` e push del tag; la Release col .dmg la crea il workflow (se GitHub annulla il job Mac rimasto in coda, rilanciarlo)
- Repository pubblico su GitHub (D117), ramo `main`. I rami locali `master` e `notte/*` fino al 13/12 sono la storia privata prima della pubblicazione: mai inviarli. Le notti partono da `main`. Nel repository niente dati personali: nomi, email, percorsi del proprio disco, nomi di dischi di rete o di associazioni, foto vere; nei commit l'email noreply di GitHub.
