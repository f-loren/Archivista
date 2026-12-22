# Log delle consegne

Consegne vecchie di TODO.md, dalla più recente, copiate così com'erano il 2026-12-14. Le nuove scendono qui quando in cima a TODO.md arriva la consegna dopo.

## Consegna 2026-12-21 (thread «Scrivere le fondamenta di Archivista»)
- Stato: ramo `claude/fondamenta-db-impronta-xmp` (3 commit locali sopra `main` 7f783bd, NON inviato: push solo su «push» di Lorenzo). `cargo test -p nucleo`: 100 test nel nucleo + 1 d'insieme (`tests/fondamenta.rs`), verdi; due revisioni in contesto pulito con controllo avversario dei rilievi, corretti.
- Fatto: (1) `nucleo/src/db.rs` database SQLite con migrazioni (`user_version`), tabelle `foto` e `scritte`; (2) `nucleo/src/impronta.rs` impronta stabile, stesso formato di FotoTag; (3) `nucleo/src/xmp.rs` aggiornamento dei sidecar campo per campo (byte fuori dal campo toccato identici; provato su 56 copie di sidecar darktable veri con `tests/xmp_reali.rs`, ignorato, cartella da `ARCHIVISTA_XMP_COPIE`). L'app NON è collegata: `sidecar::scrivi` si comporta come prima (salta i sidecar di altri programmi).
- Scelte di Lorenzo 21/12: namespace `https://archivista.app/ns/1.0/` confermato; sidecar dei RAW `DSC_0412.xmp` come dice la SPEC (fatto in `sidecar::percorso`; i `.NEF.xmp` di darktable restano file a parte, Archivista non li aggiorna); il database di FotoTag si importa, non si riusa in loco (da scrivere); scrittura nei sidecar altrui nell'app: non ancora, prima il resoconto di D152.
- Regole per chi usa le fondamenta: percorsi sempre assoluti e scritti sempre allo stesso modo (la chiave è solo testo); `Db::cambia_impronta` va chiamata PRIMA di `registra` del file riscritto; ogni nuova tabella con colonna `impronta` va aggiunta a `cambia_impronta` (un test lo ricorda).
- Prossimo passo: collegare `registra`+`aggiorna` al riconoscimento e ai registri (gusto.json passa per impronta), poi le migrazioni delle funzioni D131-D160.

## Consegna 2026-12-14 (thread «Pubblicare Archivista su GitHub») · versione v0.0.1
- Stato: v0.0.1 pubblicata (tag su e8ce111): https://github.com/f-loren/Archivista/releases/tag/v0.0.1 con il .dmg per Mac Apple (firma ad-hoc completa, verificata con codesign). Windows e Linux restano artifact delle Actions.
- Come si fa una versione: alzare `version` in `prova/tappa0/app/tauri.conf.json`, commit, `git tag vX.Y.Z` e push del tag: la Release col .dmg la crea il workflow. Se il Mac resta in coda e viene annullato da GitHub, rilanciare il job.

## Consegna 2026-12-14 (thread «Chiusura della notte del 14/12»)
- Stato: `main` 55cb988 (unione fast-forward di `notte/2026-12-14`) più il commit di questa consegna; inviato a GitHub il 14/12 con la v0.0.1.
- Checklist:
  - [x] Test: `cargo test --workspace` 12 passate, 1 ignorata; anche `tiff_grande_si_apre` (45 MP, 16 bit) passa
  - [x] TIFF veri scritti dal codificatore di macOS (8 bit LZW, 8 bit non compresso, 16 bit LZW Adobe RGB) elencati e aperti da `nucleo`
  - [x] Copie di lavoro delle notti 9, 10 e 13/12 tolte; i rami restano
  - [x] D118 (Cerca: parole incomplete, accenti) e D119 (HEIC nella v0.1), SPEC §4.6 e §6
  - [ ] Cerca: una parola incompleta trova le voci che cominciano così, accenti ignorati (D118)
  - [ ] HEIC: scegliere come leggerli, la libreria image non li legge (D119)
  - [ ] Non provato: una cartella di TIFF veri nell'app a schermo
- Da sapere per l'interprete: nel dizionario ci sono due tipi di regola, `scena` e `oggetti` (Places365 e rilevatore di oggetti; commit 65741e5 di FotoTagMac, SPEC §6 bis): l'interprete li usa anche sul Mac, come sul server (D120, conferma D109). Valutazioni in `prova-server-v3/VALUTAZIONE.md` (fuori dal repo).
- Limiti noti: i TIFF in Adobe RGB si leggono senza convertire il profilo (colori un po' spenti nelle miniature).
- Prossimo passo: togliere la copia `Archivista-notte-2026-12-14` quando l'autore lo dice; poi D118.

## Consegna 2026-12-13 (thread «Pubblicare Archivista su GitHub»)
- Stato: repository pubblico f-loren/Archivista, ramo `main` (versione anonimizzata, D117). Prova automatica su Windows, Linux (Ubuntu 24.04) e macOS passata. La cartella `AppFotoTag/Archivista` lavora su `main`.
- Il lavoro della notte del 13/12 (con le notti del 9 e 10/12) è portato su `main` come differenza, con il sì dell'autore del 13/12.
- Regola: `master` e `notte/*` fino al 13/12 sono storia privata, mai inviati. Le notti nuove partono da `main`.
- Proposte aperte: un LEGGIMI per la pagina GitHub.

## Consegna 2026-12-14 notte (attività programmata, Mac mini)
- Stato: ramo `notte/2026-12-14` da `main` 3e4e09b, commit 52c438b e consegna; unito in `main` il 14/12.
- Checklist:
  - [x] La prova legge anche i TIFF (.tif/.tiff, anche a 16 bit): feature `tiff` di image, filtro in `foto_in` → `prova/tappa0/nucleo/src/lib.rs`
  - [x] Test rosso prima, verde dopo; `cargo test -p nucleo`: 12 passate; `cargo build --workspace --release`: riuscita senza avvisi
  - [x] Review in contesto pulito: 1 rilievo (TIFF 16 bit da 45 MP oltre il tetto del decoder), non riprodotto: la prova ignorata `tiff_grande_si_apre` passa
  - [ ] Non provato: una cartella di TIFF veri nell'app a schermo
- Già verificato (non rileggere): orientamento, CMYK, alpha e grigi dei TIFF arrivano a `to_rgb8()`; sidecar `foto.tif.xmp` e cache non collidono con `foto.jpg`
- Limiti noti che restano: HEIC no (image non lo legge), cartella non ricorsiva
- Prossimo passo: unire in `main` con `git merge --ff-only notte/2026-12-14`, se l'autore è d'accordo

## Consegna 2026-12-13 notte (attività programmata, Mac mini)
- Contenuto: orientamento EXIF in miniature e impronte SigLIP (le impronte vecchie si ricalcolano da sole, VERSIONE=2), dizionario per «Cerca per tema».
- [x] `cargo test -p nucleo`: 11 passate; review in contesto pulito: nessun rilievo
- [ ] Non provato: la passata nell'app a schermo con foto verticali
- Aperte: le domande del 10/12 («pesc» → «pesca», «citta» → «città»)

## Consegna 2026-12-12 (thread «Far imparare ad Archivista il gusto dell'utente») · IN CORSO
- Stato: passata delle parole mie costruita nell'app di prova (`prova/tappa0`), commit locale; l'autore la prova sulle sue foto (D116).
- Checklist:
  - [x] D112-D116, SPEC §4.12, criteri 22-25, mockup docs/mockup/passata.html
  - [x] Nucleo: `gusto.rs` (ordine delle proposte, registro con sync e .bak), impronte in cache, sidecar nostri riscrivibili e fallback exFAT; 4 test
  - [x] App: passata, giudizi salvati a ogni clic, «Scrivi nei sidecar» a pulsante (salta i sidecar di altri programmi)
  - [x] Review in contesto pulito: 6 rilievi, tutti corretti
  - [x] Scorrimento della griglia misurato il 12/12: 1.000 foto, mediana 17 ms, nessun fotogramma oltre 33 ms (rapporto tappa 0 §1 da aggiornare)
  - [ ] l'autore prova su sue cartelle; criterio 23 dal registro
  - [ ] In attesa: risposta a/b sulla scrittura nei sidecar (oggi a: solo col pulsante)
- Limiti noti: solo JPG, cartella non ricorsiva, rotazione EXIF ignorata, ramo `Mie|` fisso, «Forse» in Cerca non c'è (manca Cerca), foto riconosciuta dal percorso.
- Prossimo passo: leggere il registro (`~/Library/Application Support/org.archivista.tappa0/gusto.json`) dopo la prova dell'autore.

## Consegna 2026-12-09 (thread «Archivista in Rust: tappa 0») · IN ATTESA DEL SÌ
- Stato: git locale, nessun remoto (D110). Tappa 0 fatta in parte: rapporto `docs/tappa0-rapporto.md`.
- Nasce da: «Ripartire con lo sviluppo di Archivista»
- Checklist:
  - [x] Repository, documenti da FotoTagMac, D106-D111, SPEC §1 → commit 4ffb493
  - [x] SigLIP 2 384 con ort e CoreML: 0,146 s a foto, ricerca sensata, vettori = Python → rapporto §2
  - [x] EXIF e sidecar `.xmp`: exiftool e darktable li leggono; review fatta, 4 rilievi corretti → rapporto §3
  - [~] Griglia Tauri: prima apertura 13,1 s, seconda 5 ms; **scorrimento da misurare a schermo sbloccato** (comando nel rapporto §1)
  - [~] Workflow `.github/workflows/build.yml` scritto, **mai girato**: serve il repository su GitHub
- Già verificato (non rileggere): `onnx-community/siglip2-base-patch16-384-ONNX` funziona con ort 2.0.0-rc.15; la vista va resa a forma fissa (`strumenti/modelli/fissa_siglip.py`) per CoreML MLProgram; darktable ignora `dc:subject` se c'è `lr:hierarchicalSubject`
- Proposte aperte (in attesa del sì dell'autore):
  - creare il repository su GitHub per far girare il workflow (D110 dice solo git locale)
  - parole anche in `lr:hierarchicalSubject` perché darktable le veda (SPEC §6, D99)
  - SPEC §6 parla ancora di Vision: da riscrivere secondo D109
- Prossimo passo: misura dello scorrimento con l'autore, poi tappa 1 (riconoscimento senza Vision, in Python)
