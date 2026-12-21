## Consegna 2026-12-21 (thread «Scrivere le fondamenta di Archivista»)
- Stato: ramo `claude/fondamenta-db-impronta-xmp` (3 commit locali sopra `main` 7f783bd, NON inviato: push solo su «push» di Lorenzo). `cargo test -p nucleo`: 100 test nel nucleo + 1 d'insieme (`tests/fondamenta.rs`), verdi; due revisioni in contesto pulito con controllo avversario dei rilievi, corretti.
- Fatto: (1) `nucleo/src/db.rs` database SQLite con migrazioni (`user_version`), tabelle `foto` e `scritte`; (2) `nucleo/src/impronta.rs` impronta stabile, stesso formato di FotoTag; (3) `nucleo/src/xmp.rs` aggiornamento dei sidecar campo per campo (byte fuori dal campo toccato identici; provato su 56 copie di sidecar darktable veri con `tests/xmp_reali.rs`, ignorato, cartella da `ARCHIVISTA_XMP_COPIE`). L'app NON è collegata: `sidecar::scrivi` si comporta come prima (salta i sidecar di altri programmi).
- Da decidere con Lorenzo: (a) namespace XMP `https://archivista.app/ns/1.0/` è una proposta, finisce nei file dell'utente; (b) nome del sidecar dei RAW (`DSC_0412.xmp` come dice la SPEC o `DSC_0412.NEF.xmp` come scrive darktable); (c) database di FotoTag: la migrazione 1 lo rifiuta (stesso nome `foto`, colonne diverse), serve importarlo, non riusarlo in loco; (d) quando accendere la scrittura nei sidecar altrui nell'app (D152, resoconto prima).
- Regole per chi usa le fondamenta: percorsi sempre assoluti e scritti sempre allo stesso modo (la chiave è solo testo); `Db::cambia_impronta` va chiamata PRIMA di `registra` del file riscritto; ogni nuova tabella con colonna `impronta` va aggiunta a `cambia_impronta` (un test lo ricorda).
- Prossimo passo: collegare `registra`+`aggiorna` al riconoscimento e ai registri (gusto.json passa per impronta), poi le migrazioni delle funzioni D131-D160.

## Consegna 2026-12-15 (thread «Riordinare consegne e stato di Archivista»)
- Stato: ramo `main` allineato con GitHub (storia riscritta il 15/12 senza dati personali: la PR #1 è il commit 8e9c385; backup locali `backup/*`, mai da inviare); v0.0.1 pubblicata con il .dmg per Mac. Repository, misura dello scorrimento e decisione su `lr:hierarchicalSubject` (D121) sono fatti. Consegne vecchie: docs/log-consegne.md
- Checklist:
  - [ ] Importa (unito in `main` il 20/12): nucleo (`nucleo/src/importa.rs`, criteri 2-9 coperti da test su cartelle finte) e prime schermate (`app/ui/importa.html`, ora pagina d'avvio; comandi in `app/src/importa.rs`) fatti il 20/12, provati in un browser con risposte finte; copia vera provata con `importa_prova` su 172 NEF (sha256 uguali, sorgente intatta, seconda importazione senza copie). Le schermate non hanno avuto una revisione in contesto pulito. Restano: prova dell'autore sull'app vera con una scheda finta, miniature dei RAW, pannello di sistema per scegliere le cartelle, selezione a rettangolo, «Stacca le selezionate», scatto vuoto in Dividi, «Cerca fra le foto importate» (aspetta Cerca)
  - [ ] Codice di D118 (Cerca: parola incompleta trova le voci che cominciano così, accenti ignorati)
  - [ ] Codice di D121: scrivere le parole (anche le parole mie) pure in `lr:hierarchicalSubject`
  - [ ] D119 (HEIC nella v0.1): scegliere la via, la libreria image non li legge
  - [ ] Prove a schermo dell'autore: passata con foto verticali; una cartella di TIFF veri; prova del gusto sulle sue cartelle, poi leggere il registro `gusto.json` (criterio 23)
  - [x] Tagliando del 14/12: proposte P1-P21 applicate il 15/12 → docs/tagliando-2026-12-14.md (SPEC senza Vision e Swift, decisioni D1-D96 in docs/archivio/decisioni-fototag.md, D122)
  - [ ] Prova senza Vision sulle 200 foto (criterio 13, D109), prima del codice del riconoscimento
  - [ ] Audit del codice prima della v0.1
  - [x] Archivista server (ramo `claude/archivista-server`, crate `prova/tappa0/server`, Dockerfile accanto): `/stato`, `/foto`, `/testo` con SigLIP e specialisti (volti, persone, scena, oggetti), provato nel cloud con i modelli veri; da fare: costruire l'immagine sul server vero e misurare lì i secondi a foto. La regola `portrait` (`area_min` 0,08, tarata con YuNet a 1280 px) resta valida: lo specialista dei volti dà gli stessi numeri di OpenCV a 1280 px (riquadri 640×640 sovrapposti, 12 foto di prova uguali per conteggio e area), a circa 0,12 s a foto invece di 0,02. Scaricamenti: Hugging Face risponde a volte 429, il server esce e Docker lo riavvia (`restart: unless-stopped`)
  - [ ] Togliere la copia di lavoro `Archivista-notte-2026-12-14` quando l'autore lo dice
- Regola: unire le PR con l'email privata attiva su GitHub; i rami delle sessioni partono dal main di oggi
- Già verificato (non rileggere): darktable ignora `dc:subject` se c'è `lr:hierarchicalSubject`; TIFF veri (8 e 16 bit, LZW) si aprono in `nucleo`
- Decisioni nuove: D122 (versioni come Release su GitHub; supera D56 e D64); D130 (cartelle del modello Generico come nel criterio 5)
- Proposte aperte (in attesa del sì): un LEGGIMI/README per la pagina GitHub
- Prossimo passo: codice di D118
