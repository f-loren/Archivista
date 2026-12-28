## Consegna 2026-12-28 (notte, ramo `notte/2026-12-28`)
- Stato: ramo partito da `main` 540de9f, non unito né inviato. La consegna del thread di manutenzione, qui sotto, resta aperta
- Checklist:
  - [x] Importa: data, marca e modello di TIFF e RAW dai primi 512 KB, il file intero solo se non bastano → `nucleo/src/exif_data.rs`, col test che conta i byte letti
  - [x] Confronto su 30 file RAW veri e pubblici, alcuni ripetuti (Nikon, Sony, Canon, Olympus): stesso risultato di prima su tutti, 77 ms contro 7 ms in tutto a file già in memoria
  - [x] Sul Mac mini: nucleo 115 passati e 2 ignorati, server 3 passati, l'app compila
  - [ ] Importa con una scheda vera di NEF: la lettura deve essere più veloce, con le stesse date
- Già verificato (non rileggere): nei RAW provati bastano 64-256 KB per tutto l'EXIF; se la testa si legge senza errori i campi stanno tutti lì
- Decisioni nuove: nessuna
- Proposte aperte (in attesa del sì): unire `notte/2026-12-27` (conti delle proposte della passata), che tocca anche questo file; leggere la data di ORF e RW2 (TIFF con un'altra firma)
- Prossimo passo: unire le due notti, poi la prova dell'interfaccia sul Mac mini
## Consegna 2026-12-26 (thread «Fare la manutenzione di Archivista») · IN CORSO
- Stato: `main` a 964325a, compila su Mac, Windows e Linux. Dentro: Importa, Cerca con risultati e raccolte, passata delle parole mie, interfaccia su PindotUI 2026.12.10. L'unica versione uscita è la v0.0.1, che ha solo la passata di prova
- Checklist:
  - [x] Tagliando del 26/12: documenti riallineati, consegne vecchie in `docs/log-consegne.md`
  - [ ] Prova dell'interfaccia nuova sul Mac mini: aspetto, ⌥clic, scelta con ⌘ e ⇧, trascinamento nella raccolta, «Prova scorrimento», clic veri sulla passata («Scrivi» compreso), una scheda finta in Importa. Insieme, i test del nucleo, che GitHub non esegue più sul Mac
  - [x] Aggiornamenti dall'app (D162, PR 13): sezione «Informazioni» dell'Inizio; test del nucleo sul Mac mini passati il 27/12 (114, 0 falliti); esce con la v0.0.2
  - [ ] Aggiornamento vero sul Mac: si vede con la prima versione dopo la v0.0.2
  - [ ] Riconoscimento: portare in `main` il ramo `claude/analisi-archivio` (consegna in cima al suo TODO.md; conflitti attesi solo qui e in `docs/log-modelli.md`)
- Già verificato (non rileggere): D118 e D129 sono scritte (`dizionario.rs`); D121 vale per le parole mie, per quelle riconosciute arriva col ramo dell'Analisi
- Decisioni nuove: D162
- Proposte aperte (in attesa del sì): README per la pagina GitHub; impronta più robusta (due TIFF non compressi, stesse misure, bordo uguale e senza metadati risultano la stessa foto; cambiarla tocca il formato condiviso con FotoTag); se le 100 foto controllate il 24/12 bastano per il criterio 13
- Prossimo passo: la prova sul Mac mini

## Da fare per la v0.1
- Importa: selezione a rettangolo, «Stacca le selezionate», scatto vuoto in Dividi, «Cerca fra le foto importate»
- Cerca e Risultati: Non è questo, foto grande con Spazio, Trova simili, Mescola, «n risultati più deboli» e SigLIP per le parole fuori dizionario, albero delle parole (Aperta 17), blocchi vecchi coi profili in Per sessione
- Raccolta: `Serie|nome` nei sidecar (D103, criterio 16), zip (D144), nota (D146), «n foto nuove corrispondono»
- Analisi: schermata, ore di lavoro (D154), processo aiutante (D153), resoconto prima di scrivere nei sidecar altrui (D152)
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
- Scheda con ORF (visto con un file vero), RW2, RAF o CR3 (dal codice della libreria): la data di scatto non si legge e la foto finisce fra quelle senza data
- Miniature non provate con file veri: DNG, CR3, RAF, ORF, RW2
- Gli altri limiti accettati stanno nel codice, nei commenti `shortcut:`
