## Consegna 2026-12-24 (thread «Scansione dell'archivio»)
- Stato: ramo `claude/analisi-archivio` da `main`: la metà che legge dell'Analisi dell'archivio (SPEC §4.9), in `nucleo/src/analisi.rs`; `parole.rs` spostato dal server al nucleo; comando `cargo run --release -p nucleo --bin analisi -- <modelli> <cartella foto> <risultati.tsv>`, che accanto alle foto non scrive niente e riprende da dove era
- Traguardo chiesto dall'autore il 24/12: la prova su tutto l'archivio. Il disco col progetto, i modelli e le 200 foto etichettate non si può collegare. I passi:
  - [x] Comando in sola lettura; provato coi modelli veri (70 foto, circa 1 s l'una, cartella identica prima e dopo)
  - [x] Modelli in `~/archivista-modelli` del Mac principale: quelli di `scarica.rs` e `scarica_modelli`, `yolov8s-oiv7.onnx` da `server/esporta_oiv7.sh`, `vision_model_fisso.onnx` da `strumenti/modelli/fissa_siglip.py`
  - [x] Prova su tutto l'archivio (24/12): 15.394 foto, 0 errori, 175 senza parole, 1,01 s a foto, nessun file dell'archivio toccato; risultati in `~/archivista-prova/archivio.tsv`
  - [x] Mac e server danno le stesse parole: identiche su 436 foto
  - [x] Parole controllate dal proprietario su 100 foto a caso (24/12): 361 giuste su 373, 29 mancanti in 25 foto. Soglia lasciata a 0,01: a 0,005 tornano 5 mancanti con 79 parole in più, a 0,002 11 con 259
  - [x] Dizionario 2026-12-24: sei voci nuove (chiesa, bacio, abbraccio, rasoio, oliva, goccia); sulle stesse 100 foto 4 delle 6 mancanti tornano, non «chiesa» sullo sfondo né «goccia» sul vetro
  - [x] Scrittura nei `.xmp` rifatta (`nucleo/src/scrittura.rs`, `analisi … --scrivi`): che cosa ha messo Archivista sta nel sidecar (`archivista:trovate`, `messe`, `rifiutate`), non nel database. Due giri di review e un controllo delle ultime correzioni (4, 5 e 6 rilievi): corretti, o dichiarati come `shortcut:` nel codice; 130 test verdi, con una prova a caso. L'ultima semplificazione (via le copie nella gerarchia) non è rivista
  - [x] Prova su una copia di due cartelle: 95 foto, 69 sidecar nuovi, 23 di darktable aggiornati, nessuna parola persa, foto identiche, secondo giro identico
  - [ ] Prova con darktable vero sui sidecar della copia
  - [ ] 62 foto dell'archivio hanno parole scritte dentro il file: vedere se darktable le nasconde quando nasce un `.xmp` accanto; fino ad allora lasciarle fuori da `--scrivi`
  - Limite noto: un sidecar con parole solo in `dc:subject`, senza gerarchia, si salta con un errore (nell'archivio provato: 0 su 323). I `.NEF.xmp` di darktable non si toccano; si aggiornano i suoi `.jpg.xmp`
  - [ ] Scrittura nei sidecar, dopo i risultati e col via dell'autore
  - [ ] Cerca nell'app vera su quelle parole
- Scrittura nei sidecar: una prima versione, con la migrazione 4, sta nel ramo locale `claude/analisi-scrittura`. Due review hanno trovato casi in cui toglie parole messe a mano (percorso riusato, copia su un disco staccato, `Mie|` uguale a una voce, modifica di un altro programma fra due letture, XML rotto a mano): l'impostazione va rivista prima di riprenderla, non rattoppata. Nodo: sapere quali parole di un sidecar sono di Archivista
- Corretto: sul Mac `ort` metteva CoreML da solo negli specialisti e D-FINE falliva a ogni foto (niente «persona» né «gruppo», solo una riga su stderr); ora CoreML va solo dove lo chiede `siglip.rs`
- Limite noto: si saltano solo le cartelle chiamate `raw` e `scansione`; HEIC (D119) non si leggono; schermata, ore di lavoro (D154) e processo aiutante (D153) non ci sono
- Decisioni nuove: nessuna

## Consegna 2026-12-23 (thread «Schermate di Cerca, Risultati e Raccolte»)
- Stato: ramo `claude/cerca-schermate`, PR aperta su `main`. Inizio › Cerca apre `app/ui/cerca.html` (Cerca, Risultati e Raccolta in una pagina); la passata resta raggiungibile da «Parole mie» sotto il campo vuoto. Lavoro nel nucleo in `nucleo/src/cerca.rs`, comandi in `app/src/cerca.rs`, migrazione 3 (`raccolte`, `raccolta_foto`) in `db.rs`
- Checklist:
  - [x] Per tema sulle parole che Archivista ha scritto (`scritte`, `dc:subject`), con famiglie e italiano/inglese; risultati per blocco; pastiglie; Per sessione sui blocchi di `importa.json`; raccolte con aggiungi (⌘L), ordine a trascinamento, rinomina, togli, elimina; 113 test verdi
  - [x] Prova in un browser con risposte finte (tutti i passi sopra); review in contesto pulito, 4 rilievi corretti (errore nascosto a campo vuoto, blocco spezzato in due gruppi, rinomina persa uscendo, maiuscole accentate nei nomi); correzioni non riviste
  - [ ] App vera non avviata: aprirla sul database vero porterebbe `archivista.db` alla versione 3, e la versione di `main` poi non lo apre più. Provare dopo l'unione, o con una cartella dati a parte
- Dipende dal riconoscimento: finché l'Analisi non scrive le parole in `scritte`, Per tema non trova niente sull'archivio vero (le parole mie della passata sì, se scritte con «Scrivi»)
- Fuori da questo passo, da fare: `Serie|nome` nei sidecar (D103, criterio 16), zip (D144), nota (D146), «n foto nuove corrispondono», foto grande con Spazio, Non è questo, Trova simili, Mescola, «n risultati più deboli» e SigLIP per le parole fuori dizionario, albero delle parole (Aperta 17), «Cerca fra le foto importate» da Importa, blocchi vecchi coi profili in Per sessione
- Limite noto: Per tema legge tutte le parole scritte a ogni ricerca (`shortcut:` in `cerca.rs`), da misurare col criterio 20
- Limite noto: aprire un blocco da Per sessione calcola l'impronta di ogni foto la prima volta, tenendo occupato il database
- Decisioni nuove: nessuna. Scelte fatte qui, cambiabili: Aggiungi alla raccolta è una barra sotto il conteggio, non una finestra; una parola fuori dal dizionario cerca fra le parole già scritte
- Prossimo passo: unire la PR, poi `Serie|nome` nei sidecar

## Consegna 2026-12-22 (thread «Importa: miniature RAW e pannello»)
- Stato: PR 5 unita in `main` il 23/12 (594ee09), controlli Mac, Windows e Linux verdi sulla PR. Questa riga sta nel ramo locale `claude/dopo-pr5`, non inviato. Le miniature dei RAW vengono dall'anteprima JPEG dentro il file (`nucleo/src/miniature.rs`), senza dipendenze per i RAW; le cartelle si scelgono col pannello di sistema (`tauri-plugin-dialog`): primo avvio chiede l'archivio, Importa senza scheda apre il pannello, Foto di altri si chiede alla prima Copia che serve
- Checklist:
  - [x] Miniature su NEF (due Nikon) e ARW veri; 109 test verdi
  - [x] Pannello provato nell'app vera (titolo, scelta, scheda letta); Annulla, «Scegli…» e foto di altri provati in un browser con risposte finte
  - [x] Review in contesto pulito: 2 rilievi corretti (RAW rovinato che bloccava la scheda, «Scegli…» che salvava le bozze degli altri campi); correzioni coperte da test e prova, non riviste
- Limite noto: non provate con file veri le miniature di DNG, CR3, RAF, ORF, RW2; CR3 verticale resta coricata; un DNG compresso con perdita potrebbe mostrare un riquadro
- Limite noto: la data di scatto legge ogni RAW per intero (`kamadak-exif`), quindi una scheda grande si apre piano
- Decisioni nuove: nessuna
- Prossimo passo: le voci sotto

## Consegna 2026-12-22 (thread «Andare avanti con Archivista»)
- Stato: PR 3 e PR 4 unite in `main` il 22/12 (871acf9, 107 test verdi in locale). Alla PR 4 il controllo Mac su GitHub è fallito per un errore di rete del runner (test mai partiti): guardare la build di `main`. Ramo locale `claude/funzioni-d131` per il passo dopo (solo questa consegna, non inviato). I sì e i no della passata stanno in `archivista.db`, legati all'impronta della foto; `gusto.json` non si legge più (un file vecchio non si importa e non si tocca).
- Checklist:
  - [x] Migrazione 2 (`impronte`, `risposte` a eventi, `passate`), schermata invariata → `nucleo/src/gusto.rs`, `db.rs`
  - [x] Due giri di revisione in contesto pulito; l'ultima correzione (copia di un file ritoccato vista prima dell'originale, `registra_tutte`) è coperta da un test ma non rivista; `cargo test -p nucleo` verde; app avviata su 3 foto finte con cartella utente a parte
  - [ ] Clic veri sulla passata nell'app (sì, no, «Scrivi»): coperti solo dai test del nucleo
- Scelte fatte qui, cambiabili: un file riscritto allo stesso posto (impronta mai vista) tiene le risposte; una foto nota che prende il nome di un'altra tiene le proprie; il «tolto» è un evento anche lui
- Già verificato (non rileggere): le regole per i percorsi e per `cambia_impronta` stanno nei commenti di `db.rs`
- Decisioni nuove: nessuna
- Limite noto: due file con stessa dimensione e stessa data che si scambiano il nome non vengono riletti, quindi i giudizi restano al percorso
- Limite noto: se il duplicato di un file ritoccato sta in un'altra cartella aperta prima dell'originale, le risposte non passano al file nuovo (restano nel database)
- Proposte aperte (in attesa del sì): impronta più robusta (due TIFF non compressi, stesse misure, bordo uguale e senza metadati oggi risultano la stessa foto; aggiungere un pezzo a metà file cambia il formato condiviso con FotoTag)
- Tasto «Dubbio» (D126), PR 4: ⇧clic o D (gesto scelto qui), non conta fra le proposte giudicate; 107 test verdi, schermata provata in un browser con risposte finte
- Difetto noto (criterio 23): togliere un giudizio non scala i conti delle proposte; se la foto torna fra le proposte conta due volte
- Prossimo passo (thread nuovo): le migrazioni delle funzioni D131-D160; il riconoscimento userà `registra` e `aggiorna` quando nascerà l'Analisi

## Consegna 2026-12-15 (thread «Riordinare consegne e stato di Archivista»)
- Stato: ramo `main` allineato con GitHub (storia riscritta il 15/12 senza dati personali: la PR #1 è il commit 8e9c385; backup locali `backup/*`, mai da inviare); v0.0.1 pubblicata con il .dmg per Mac. Repository, misura dello scorrimento e decisione su `lr:hierarchicalSubject` (D121) sono fatti. Consegne vecchie: docs/log-consegne.md
- Checklist:
  - [ ] Importa (unito in `main` il 20/12): nucleo (`nucleo/src/importa.rs`, criteri 2-9 coperti da test su cartelle finte) e prime schermate (`app/ui/importa.html`, ora pagina d'avvio; comandi in `app/src/importa.rs`) fatti il 20/12, provati in un browser con risposte finte; copia vera provata con `importa_prova` su 172 NEF (sha256 uguali, sorgente intatta, seconda importazione senza copie). Le schermate non hanno avuto una revisione in contesto pulito. Restano: prova dell'autore sull'app vera con una scheda finta, selezione a rettangolo, «Stacca le selezionate», scatto vuoto in Dividi, «Cerca fra le foto importate» (aspetta Cerca)
  - [ ] Codice di D118 (Cerca: parola incompleta trova le voci che cominciano così, accenti ignorati)
  - [ ] Codice di D121: scrivere le parole (anche le parole mie) pure in `lr:hierarchicalSubject`
  - [ ] D119 (HEIC nella v0.1): scegliere la via, la libreria image non li legge
  - [ ] Prove a schermo dell'autore: passata con foto verticali; una cartella di TIFF veri; prova del gusto sulle sue cartelle, poi leggere le tabelle `risposte` e `passate` di `archivista.db` (criterio 23)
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
