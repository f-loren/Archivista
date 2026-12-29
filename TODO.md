## Consegna 2026-12-29 (notte, ramo `notte/2026-12-29`)
- Stato: ramo partito da `main` 540de9f, non unito né inviato. La consegna del thread di manutenzione, qui sotto, resta aperta
- Checklist:
  - [x] «Crea zip…» nella Raccolta (D144): file numerati nell'ordine della raccolta, byte identici, mai un file sovrascritto → `nucleo/src/zip_raccolta.rs`, `crea_zip` in `app/src/cerca.rs`, `app/ui/cerca.html`
  - [x] Sul Mac mini: nucleo 117 passati e 2 ignorati, server 3 passati, l'app compila; pagina provata in Chrome con risposte finte, 12 casi
  - [ ] Nell'app vera: pannello della cartella, zip di una raccolta aperto col Finder, «Mostra»
- Già verificato (non rileggere): `zip` 9.10.1 era già in `Cargo.lock` (lo usa l'aggiornamento su Windows), nessun pacchetto nuovo; se una foto non si raggiunge lo zip non si crea (D157)
- Decisioni nuove: nessuna
- Proposte aperte (in attesa del sì): unire `notte/2026-12-27` e `notte/2026-12-28`, che toccano anche questo file; se una foto è stata sostituita da un'altra con lo stesso nome, fermare lo zip invece di metterci quella nuova (oggi vale come nuova esportazione, come nel resto dell'app)
- Prossimo passo: unire le tre notti, poi la prova dell'interfaccia sul Mac mini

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
- Importa: selezione a rettangolo, «Stacca le selezionate», scatto vuoto in Dividi, «Cerca fra le foto importate», data di scatto senza leggere il RAW intero
- Cerca e Risultati: Non è questo, foto grande con Spazio, Trova simili, Mescola, «n risultati più deboli» e SigLIP per le parole fuori dizionario, albero delle parole (Aperta 17), blocchi vecchi coi profili in Per sessione
- Raccolta: `Serie|nome` nei sidecar (D103, criterio 16), nota (D146), «n foto nuove corrispondono»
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
- Miniature non provate con file veri: DNG, CR3, RAF, ORF, RW2
- Il test `un_raw_rovinato_non_blocca` ha un limite di 5 s: col Mac mini molto carico fallisce (5-15 s), da scarico passa
- Se alla fine di uno zip è aperta un'altra pagina, l'esito non si vede
- Gli altri limiti accettati stanno nel codice, nei commenti `shortcut:`
