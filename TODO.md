## Consegna 2026-12-30 (notte, ramo `notte/2026-12-30`)
- Stato: ramo partito da `main` 570e157, non unito né inviato. Le consegne qui sotto restano aperte
- Checklist:
  - [x] Importa: pellicola, ISO, sviluppo e diluizione scritti nel sidecar di ogni scansione copiata, nell'archivio e nella copia di sicurezza (D145); prima si chiedevano e restavano solo nel registro → `Dettagli::rami` e `Blocco::scrivi_dati` in `nucleo/src/importa.rs`, `scrivi_rami` in `nucleo/src/sidecar.rs`
  - [x] Sul Mac mini: nucleo 153 passati e 2 ignorati, l'app compila; scritta di fine copia provata in Chrome con risposte finte
  - [ ] Nell'app vera: un rullino finto importato e i suoi `.xmp` letti con darktable o Lightroom
- Già verificato (non rileggere): JPG e TIFF con dati propri dentro si saltano e a fine copia l'app dice quante foto e perché (D163); un RAW si scrive senza guardare dentro, perché `incorporati` non lo legge; un DNG si salta
- Decisioni nuove: nessuna
- Proposte aperte (in attesa del sì): va bene scrivere accanto ai RAW (DNG esclusi) senza controllare i dati che hanno dentro? Unire le notti del 27, 28 e 29/12
- Prossimo passo: gli stessi dati nei sidecar delle conversioni arrivate dopo (D145), e anno e luogo (D143)

## Consegna 2026-12-29 (thread «Provare vetro, luce e colore su Archivista»)
- Stato: ramo `claude/vetro`, da `main` 2f2535d. PindotUI 2026.12.15 e aspetto «Vetro» in Cerca, Raccolta e Passata; i gesti non cambiano. Regole in docs/DESIGN.md
- Checklist:
  - [x] Prova in Chromium e WebKitGTK con risposte finte, da 60 a 2000 foto; gesti confrontati con quelli di prima
  - [x] Prova nell'app vera sul Mac mini (29/12): 475 foto nella Passata, nessun fotogramma oltre 33 ms, come `main`; testi leggibili sul vetro, gesti giusti
  - [x] Trascinamento nella Raccolta: non cambiava l'ordine, anche prima del vetro, perché lo intercettava Tauri. Corretto con `dragDropEnabled: false`, provato sul Mac; i file lasciati dal Finder sulla finestra si rifiutano (provato su Linux con eventi finti, sul Mac no)
- Prossimo passo: unire la PR se l'autore approva

## Consegna 2026-12-29 (thread «Disegnare l'icona di Archivista»)
- Stato: ramo `claude/icona-a` su `main`, solo l'icona nuova (D173), nessun codice toccato
- Prossimo passo: unirla se l'autore approva, poi guardarla nel Dock del Mac con la prima versione che la contiene

## Consegna 2026-12-29 (thread «Aggiungere Analizza ad Archivista»)
- Stato: PR 17 unita il 29/12, ramo `claude/analizza`, versione 0.0.4: schermata «Analizza». Provata su Linux e sul Mac mini, su copie. Dettagli nella voce «Tappa 4» qui sotto
- Prossimo passo: il tag `v0.0.4` dall'Air e la prima cartella vera, scelta da lui. Sul Toshiba nessun .xmp senza un suo sì a parte

## Consegna 2026-12-29 (thread «Adeguare l'interfaccia a PindotUI»)
- Stato: ramo `claude/pindot-2026-12-14`, PR 14 unita il 29/12. Libreria alla 2026.12.14 (richiesta dell'autore del 29/12 per tutti i suoi progetti)
- Checklist:
  - [x] Libreria copiata con `strumenti/copia.sh`; nessuna regola dell'app da togliere
  - [x] Tinte di stato della passata: «sì» verde, «dubbio» arancio (prima giallo), «no» senza tinta e senza anello, con la foto attenuata (prima rosa, che ora vale «mancante»)
  - [x] Prova in Chromium e WebKitGTK con risposte finte
  - [ ] Prova nell'app vera sul Mac mini (resta quella del 26/12)
- Prossimo passo: la prova nell'app vera

## Consegna 2026-12-26 (thread «Fare la manutenzione di Archivista») · IN CORSO
- Stato: `main` a 964325a, compila su Mac, Windows e Linux. Dentro: Importa, Cerca con risultati e raccolte, passata delle parole mie, interfaccia su PindotUI 2026.12.10. L'unica versione uscita è la v0.0.1, che ha solo la passata di prova
- Checklist:
  - [x] Tagliando del 26/12: documenti riallineati, consegne vecchie in `docs/log-consegne.md`
  - [ ] Prova dell'interfaccia nuova sul Mac mini: aspetto, ⌥clic, scelta con ⌘ e ⇧, trascinamento nella raccolta, «Prova scorrimento», clic veri sulla passata («Scrivi» compreso), una scheda finta in Importa. Insieme, i test del nucleo, che GitHub non esegue più sul Mac
  - [x] Aggiornamenti dall'app (D162, PR 13): sezione «Informazioni» dell'Inizio; test del nucleo sul Mac mini passati il 27/12 (114, 0 falliti); esce con la v0.0.2
  - [ ] Aggiornamento vero sul Mac: si vede con la prima versione dopo la v0.0.2
  - [ ] Riconoscimento (PR 12, unita il 29/12): piano della taggazione approvato dall'autore il 29/12, in quattro tappe: la PR 12; modelli scaricati dall'app (PR 16, v0.0.3; i due file nostri sono nella Release `modelli-1`, scaricamento e ripresa provati); prova con darktable; schermata «Analizza» che riconosce e scrive da sola (v0.0.4)
    - **Tappa 4, «Analizza» (PR 17, ramo `claude/analizza`)**: scritta e provata su Linux con l'app vera e i modelli veri, 25 foto di esempio: fermata, ripresa, aiutante chiuso a forza a metà, seconda analisi senza cambiare niente, foto identiche. Provata sul Mac mini su copie: 1,5 s a foto, prima preparazione dei modelli 2-3 minuti, poi mezzo minuto; circa 4 GB di memoria. Con darktable vero una parola tolta resta tolta, un file riscritto dal suo catalogo non toglie niente da Cerca. Con «after edit» darktable riscrive il .xmp già importando la foto (da lì Archivista lo salta come di un altro programma) e può cancellarlo cambiando solo le stelle. Manca la prima cartella vera, che lancia l'autore
    - `nucleo/src/analisi.rs` trova le foto e dà le parole, `scrittura.rs` le mette nei sidecar, comando `cargo run --release -p nucleo --bin analisi -- <modelli> <cartella foto> <risultati.tsv> [--scrivi]`; senza `--scrivi` accanto alle foto non scrive niente; rilanciato riprende
    - Con `--scrivi` salta, come «Scrivi», le foto con un sidecar di un altro programma o con dati propri dentro (`sidecar::motivo_per_saltare`), e dice prima quante e perché. Nessun sidecar di darktable si aggiorna più
    - Che cosa ha messo Archivista sta nel sidecar (`archivista:trovate`, `messe`, `rifiutate`), non nel database: una parola a mano non si toglie, una tolta non torna
    - Provato il 24/12: tutto l'archivio in sola lettura (15.394 foto, 0 errori, circa 1 s l'una); 100 foto a caso controllate dall'autore, 361 parole giuste su 373, 29 mancanti in 25 foto; soglia lasciata a 0,01 (a 0,005 tornano 5 mancanti con 79 parole in più); dizionario con sei voci nuove; Mac e server danno le stesse parole su 436 foto
    - Scrittura provata il 24/12 solo su una copia di 95 foto, prima di questa regola: da rifare
- Già verificato (non rileggere): D118 e D129 sono scritte (`dizionario.rs`); D121 vale per le parole mie e per quelle riconosciute
- Decisioni nuove: D162
- Proposte aperte (in attesa del sì): README per la pagina GitHub; impronta più robusta (due TIFF non compressi, stesse misure, bordo uguale e senza metadati risultano la stessa foto; cambiarla tocca il formato condiviso con FotoTag); se le 100 foto controllate il 24/12 bastano per il criterio 13
- Prossimo passo: la prova sul Mac mini

## Da fare per la v0.1
- Importa: selezione a rettangolo, «Stacca le selezionate», scatto vuoto in Dividi, «Cerca fra le foto importate», data di scatto senza leggere il RAW intero
- Cerca e Risultati: Non è questo, foto grande con Spazio, Trova simili, Mescola, «n risultati più deboli» e SigLIP per le parole fuori dizionario, albero delle parole (D136, D171), blocchi vecchi coi profili in Per sessione
- Griglia unica di Cerca e Passata, dopo il vetro (D166-D168, D171; SPEC §4.12, criteri 26-29): il clic seleziona, pulsanti e tasti S, D, N; gruppo «Uso»
- Raccolta: `Serie|nome` nei sidecar (D103, criterio 16), zip (D144), nota (D146), «n foto nuove corrispondono»
- Analisi: ore di lavoro (D154), finestra chiusa (D155), conto per pellicola, digitali e lavoro, parole tolte altrove senza rifare l'analisi (D151)
- Dati del rullino: nei sidecar delle conversioni arrivate dopo (D145), anno e luogo (D143), cercabili in Cerca
- HEIC con libheif (D158); importazione del database di FotoTag (SPEC §7); le altre funzioni D131-D160
- Prova del gusto sulle foto dell'autore, poi leggere le tabelle `risposte` e `passate` (criterio 23; decide D128)
- Prova senza Vision sulle 200 foto (criterio 13): le foto stanno sul disco esterno, oggi non collegabile
- Audit del codice, in contesto pulito, prima del rilascio
- Quando torna il disco esterno: allineare la copia del Mac mini a `main` prima di lavorarci; togliere `Archivista-notte-2026-12-14` quando l'autore lo dice

## Difetti e limiti noti
- Miniature in cache da 256 px: nel muro di foto (140 e 168 px) sugli schermi fitti sono un po' morbide (visto sul Mac mini): ne servono almeno 340
- Togliere un giudizio nella passata non scala i conti delle proposte (criterio 23)
- In Chromium (Windows), con 2000 foto in Dividi, ogni clic costa circa 0,2 s
- Aprire un blocco da Per sessione calcola la prima volta l'impronta di ogni foto e tiene occupato il database
- Miniature non provate con file veri: DNG, CR3, RAF, ORF, RW2
- Analisi: si saltano solo le cartelle chiamate `raw` e `scansione`; un sidecar con parole solo in `dc:subject`, senza gerarchia, si salta con un errore
- Gli altri limiti accettati stanno nel codice, nei commenti `shortcut:`
