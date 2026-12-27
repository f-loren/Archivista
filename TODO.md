
## Consegna 2026-12-27 (notte, ramo `notte/2026-12-27`)
- Stato: ramo partito da `main` 6293844, non unito né inviato; corretto un difetto della passata, il resto di `main` è com'era. La consegna del thread di manutenzione, qui sotto, resta aperta
- Checklist:
  - [x] Passata: i conti delle proposte (criterio 23) seguono il giudizio finale; prima restavano sbagliati togliendo o cambiando un giudizio → `app/ui/index.html`, prova in `strumenti/prova-conti-passata.mjs` (11 casi)
  - [x] Test sul Mac mini (chip Apple), `main` 6293844: nucleo 114 passati e 2 ignorati, server 3 passati; l'app compila col ramo della notte
  - [x] Test sul Mac mini, PR 12 (`claude/analisi-archivio`, ee5c13d, contiene `main` 6293844): nucleo 131 passati e 2 ignorati; il server compila e non ha più test suoi (`parole.rs` è nel nucleo)
  - [ ] Passata a schermo: 3 sì, un sì su una proposta, toglierlo, «Fine passata»: nella tabella la riga non deve contarlo fra le «proposte giuste»
- Già verificato (non rileggere): con `CARGO_TARGET_DIR` condiviso fra più copie di lavoro cargo può riusare la libreria di un'altra copia (falso errore «unresolved import»): prima dei test in una copia diversa, `find . -name '*.rs' -exec touch {} +` in `prova/tappa0`
- Decisioni nuove: nessuna
- Proposte aperte (in attesa del sì): riportare in `main` l'audit del 16/12 (`docs/audit-2026-12-16.md`, sul ramo `notte/2026-12-16`): i rilievi A1 (nessuna CSP nell'app) e A2 (memoria del server) valgono ancora; mettere in CLAUDE.md la nota su `CARGO_TARGET_DIR`
- Prossimo passo: unire questo ramo, poi la prova a schermo sul Mac mini
## Consegna 2026-12-26 (thread «Fare la manutenzione di Archivista») · IN CORSO
- Stato: `main` a 964325a, compila su Mac, Windows e Linux. Dentro: Importa, Cerca con risultati e raccolte, passata delle parole mie, interfaccia su PindotUI 2026.12.10. L'unica versione uscita è la v0.0.1, che ha solo la passata di prova
- Checklist:
  - [x] Tagliando del 26/12: documenti riallineati, consegne vecchie in `docs/log-consegne.md`
  - [ ] Prova dell'interfaccia nuova sul Mac mini: aspetto, ⌥clic, scelta con ⌘ e ⇧, trascinamento nella raccolta, «Prova scorrimento», clic veri sulla passata («Scrivi» compreso), una scheda finta in Importa. I test del nucleo sul Mac sono fatti (notte 27/12)
  - [ ] Riconoscimento: portare in `main` il ramo `claude/analisi-archivio` (consegna in cima al suo TODO.md; conflitti attesi solo qui e in `docs/log-modelli.md`)
- Già verificato (non rileggere): D118 e D129 sono scritte (`dizionario.rs`); D121 vale per le parole mie, per quelle riconosciute arriva col ramo dell'Analisi
- Decisioni nuove: nessuna
- Proposte aperte (in attesa del sì): README per la pagina GitHub; impronta più robusta (due TIFF non compressi, stesse misure, bordo uguale e senza metadati risultano la stessa foto; cambiarla tocca il formato condiviso con FotoTag); se le 100 foto controllate il 24/12 bastano per il criterio 13
- Prossimo passo: la prova sul Mac mini

## Da fare per la v0.1
- Importa: selezione a rettangolo, «Stacca le selezionate», scatto vuoto in Dividi, «Cerca fra le foto importate», data di scatto senza leggere il RAW intero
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
- In Chromium (Windows), con 2000 foto in Dividi, ogni clic costa circa 0,2 s
- Aprire un blocco da Per sessione calcola la prima volta l'impronta di ogni foto e tiene occupato il database
- Miniature non provate con file veri: DNG, CR3, RAF, ORF, RW2
- Gli altri limiti accettati stanno nel codice, nei commenti `shortcut:`
