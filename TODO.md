## Consegna 2026-12-29 (thread «Adeguare l'interfaccia a PindotUI»)
- Stato: ramo `claude/pindot-2026-12-14`, PR aperta su `main`, non unita. Libreria alla 2026.12.14 (richiesta dell'autore del 29/12 per tutti i suoi progetti)
- Checklist:
  - [x] Libreria copiata con `strumenti/copia.sh`; nessuna regola dell'app da togliere
  - [x] Tinte di stato della passata: «sì» verde, «dubbio» arancio (prima giallo), «no» senza tinta e senza anello, con la foto attenuata (prima rosa, che ora vale «mancante»)
  - [x] Prova in Chromium e WebKitGTK con risposte finte
  - [ ] Prova nell'app vera sul Mac mini (resta quella del 26/12)
- Prossimo passo: unire la PR se l'autore approva

## Consegna 2026-12-26 (thread «Fare la manutenzione di Archivista») · IN CORSO
- Stato: `main` a 964325a, compila su Mac, Windows e Linux. Dentro: Importa, Cerca con risultati e raccolte, passata delle parole mie, interfaccia su PindotUI 2026.12.10. L'unica versione uscita è la v0.0.1, che ha solo la passata di prova
- Checklist:
  - [x] Tagliando del 26/12: documenti riallineati, consegne vecchie in `docs/log-consegne.md`
  - [ ] Prova dell'interfaccia nuova sul Mac mini: aspetto, ⌥clic, scelta con ⌘ e ⇧, trascinamento nella raccolta, «Prova scorrimento», clic veri sulla passata («Scrivi» compreso), una scheda finta in Importa. Insieme, i test del nucleo, che GitHub non esegue più sul Mac
  - [x] Aggiornamenti dall'app (D162, PR 13): sezione «Informazioni» dell'Inizio; test del nucleo sul Mac mini passati il 27/12 (114, 0 falliti); esce con la v0.0.2
  - [ ] Aggiornamento vero sul Mac: si vede con la prima versione dopo la v0.0.2
  - [ ] Riconoscimento (PR 12, si unisce dopo la PR 15): piano della taggazione approvato dall'autore il 29/12, in quattro tappe: questo ramo; modelli scaricati dall'app (v0.0.3: ramo `claude/modelli-app`, aspetta la Release `modelli-1` coi due file, che pubblica l'autore); prova con darktable; schermata «Analizza» che riconosce e scrive da sola (v0.0.4)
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
- Cerca e Risultati: Non è questo, foto grande con Spazio, Trova simili, Mescola, «n risultati più deboli» e SigLIP per le parole fuori dizionario, albero delle parole (Aperta 17), blocchi vecchi coi profili in Per sessione
- Raccolta: `Serie|nome` nei sidecar (D103, criterio 16), zip (D144), nota (D146), «n foto nuove corrispondono»
- Analisi: schermata, ore di lavoro (D154), processo aiutante (D153), resoconto nell'app (D152; il comando lo stampa già), parole riconosciute nel database perché Cerca le trovi
- HEIC con libheif (D158); importazione del database di FotoTag (SPEC §7); le altre funzioni D131-D160
- Prova del gusto sulle foto dell'autore, poi leggere le tabelle `risposte` e `passate` (criterio 23; decide D128)
- Prova senza Vision sulle 200 foto (criterio 13): le foto stanno sul disco esterno, oggi non collegabile
- Audit del codice, in contesto pulito, prima del rilascio
- Quando torna il disco esterno: allineare la copia del Mac mini a `main` prima di lavorarci; togliere `Archivista-notte-2026-12-14` quando l'autore lo dice

## Difetti e limiti noti
- L'errore del riordino per trascinamento resta in cima alla raccolta e a pagina scorsa non si vede
- Togliere un giudizio nella passata non scala i conti delle proposte (criterio 23)
- In Chromium (Windows), con 2000 foto in Dividi, ogni clic costa circa 0,2 s
- Aprire un blocco da Per sessione calcola la prima volta l'impronta di ogni foto e tiene occupato il database
- Miniature non provate con file veri: DNG, CR3, RAF, ORF, RW2
- Analisi: si saltano solo le cartelle chiamate `raw` e `scansione`; un sidecar con parole solo in `dc:subject`, senza gerarchia, si salta con un errore
- Gli altri limiti accettati stanno nel codice, nei commenti `shortcut:`
