## Consegna 2027-01-02 (thread «Unire il lavoro nuovo di Archivista»)
- Stato: `codex/decisioni-livello-2` unito in `main`. Il codice in Go (`cmd/`, `internal/`, `frontend/`) apre le cinque sezioni con fotografie finte; non è mai stato provato su fotografie o RAW veri. Il codice Rust in `prova/tappa0/` è fermo (D276).
- Checklist:
  - [x] D281 nel registro e tappe riordinate qui sotto
  - [x] `CLAUDE.md` e `TODO.md` corretti; riga «superato» in cima a SPEC, DESIGN, PERCORSO
  - [x] Rami `notte/2026-12-29` (9dc1ffe), `notte/2026-12-30` (48b1d02), `notte/2027-01-01` (5a383d8) su GitHub, non uniti: partono da un `main` più vecchio
- Già verificato (non rileggere): le consegne in `docs/log-consegne.md` che dicono «nessun push eseguito» erano vere quando scritte; poi tutto è stato inviato.
- Decisioni nuove: D281.
- Proposte aperte (in attesa del sì): ordine delle tappe qui sotto.
- Rami aperti: prova del prototipo su fotografie vere, in un thread a parte.
- Prossimo passo: la prova del prototipo su una copia di fotografie vere.

## Tappe dell'app in Go (riordinate da D281)
Ogni tappa si chiude quando funziona sia per una persona sola sia per più persone.
- Scritte, ma per una persona sola e senza accesso: A (nucleo), B (server e interfaccia), C (anteprime e Docker). Da riprendere per D281.
- Poi, in quest'ordine **proposto**: prova del prototipo su fotografie vere; accessi e Carrello per persona; app da installare (era la tappa E); modelli sul computer (tappa D).
- Aperto: un archivio comune o uno per ciascuno (Aperta 31). I limiti del codice in Go sono nelle consegne del 2/1 in `docs/log-consegne.md`.

## Da fare per la v0.1 (app Rust, ferma: chiedere prima di lavorarci)
- Due review indipendenti di UX e interfaccia, Gemini e Astra, su Cerca, Raccolta e Passata (PR 21); poi il confronto fra le due
- Importa: selezione a rettangolo, «Stacca le selezionate», scatto vuoto in Dividi, «Cerca fra le foto importate», data di scatto senza leggere il RAW intero
- Cerca e Risultati: Non è questo, foto grande con Spazio, Trova simili, Mescola, «n risultati più deboli» e SigLIP per le parole fuori dizionario, blocchi vecchi coi profili in Per sessione
- Voci di menu per ogni comando (SPEC §2, regola 9): l'app non ne ha ancora; comprese le risposte Sì, Dubbio, No
- Raccolta: `Serie|nome` nei sidecar (D103, criterio 16), zip (D144), nota (D146), «n foto nuove corrispondono»
- Analisi: ore di lavoro (D154), finestra chiusa (D155), conto per pellicola, digitali e lavoro, parole tolte altrove senza rifare l'analisi (D151)
- HEIC con libheif (D158); importazione del database di FotoTag (SPEC §7); le altre funzioni D131-D160
- Prova del gusto sulle foto dell'autore, poi leggere le tabelle `risposte` e `passate` (criterio 23; decide D128)
- Prova senza Vision sulle 200 foto (criterio 13): le foto stanno sul disco esterno, oggi non collegabile
- Audit del codice, in contesto pulito, prima del rilascio
- Quando torna il disco esterno: allineare la copia del Mac mini a `main` prima di lavorarci; togliere `Archivista-notte-2026-12-14` quando l'autore lo dice

## Difetti e limiti noti (app Rust)
- Miniature in cache da 256 px: nel muro di foto (140 e 168 px) sugli schermi fitti sono un po' morbide (visto sul Mac mini): ne servono almeno 340
- Con 80.000 foto finte `albero` tiene il database 7 s e `cerca` 4-6 s (Linux, 29/12): la finestra non si ferma, ma una risposta data intanto si salva dopo. Da misurare sul Mac (criterio 20)
- «Forse» guarda solo le foto già analizzate; a 80.000 foto la prima volta le rilegge tutte dal disco (`app/src/gusto.rs`, `vettori`)
- Importa mostra le miniature con l'indirizzo `mini://`, che su Windows Tauri scrive in un altro modo: in Cerca è corretto, in Importa da provare
- In Chromium (Windows), con 2000 foto in Dividi, ogni clic costa circa 0,2 s
- Aprire un blocco da Per sessione calcola la prima volta l'impronta di ogni foto e tiene occupato il database
- Miniature non provate con file veri: DNG, CR3, RAF, ORF, RW2
- Analisi: si saltano solo le cartelle chiamate `raw` e `scansione`; un sidecar con parole solo in `dc:subject`, senza gerarchia, si salta con un errore
- Gli altri limiti accettati stanno nel codice, nei commenti `shortcut:`
