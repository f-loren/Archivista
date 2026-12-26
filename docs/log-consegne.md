# Log delle consegne

Consegne vecchie di TODO.md, dalla più recente, copiate così com'erano. Le nuove scendono qui quando in cima a TODO.md arriva la consegna dopo.

## Consegna 2026-12-26 (thread «Adeguare l'interfaccia a PindotUI»)
- Stato: PR 9 unita in `main` il 26/12 su richiesta dell'autore. Libreria alla 2026.12.10; tolti `app/ui/app.js`, le miniature, la scelta, il taglio, il riquadro fisso e il campo a pillole scritti a mano: ora sono i pezzi di PindotUI
- Checklist:
  - [x] PR 8 unita (build Mac su macos-26-intel)
  - [x] Tre pagine sui pezzi nuovi; prova in Chromium e WebKitGTK con risposte finte (nessuno stile vecchio senza `app.js`)
  - [x] Due giri di revisione in contesto pulito (5 difetti corretti) e prova nell'app compilata per Linux: Importa fino alla copia, Cerca, nuova raccolta, trascinamento; l'ultima correzione (griglie riempite staccate, per le schede da migliaia di foto) è provata ma non rivista
  - [ ] Prova nell'app vera sul Mac mini: aspetto, ⌥clic, scelta con ⌘ e ⇧, trascinamento nella raccolta, «Prova scorrimento»
- Cambia rispetto a prima: col dito ogni tocco aggiunge o toglie; Spazio e Invio su una miniatura aggiungono o tolgono; i gruppi dei risultati stanno in una scheda sola; dopo Esc il ⇧clic parte ancora dall'ultima foto cliccata
- Limite noto (libreria): in Chromium (Windows) con 2000 foto in Dividi ogni clic costa circa 0,2 s
- Dalla PR 8 i test di `nucleo` non girano più sul Mac in GitHub: vanno eseguiti sul Mac mini prima di ogni versione
- Per PindotUI (approvata, note da inviare a quel progetto): miniatura non interattiva, ⌘A ed Esc fuori dalla griglia, ancora del ⇧clic, due comandi con lo stesso nome e il doppio clic, peso della regola del passaggio del mouse, lentezza con molte miniature
- Difetto noto: l'errore del riordino per trascinamento resta in cima alla raccolta e a pagina scorsa non si vede
- Prossimo passo: la prova sul Mac mini

## Consegna 2026-12-25 (thread «Adeguare l'interfaccia a PindotUI»)
- Stato: PR 7 unita in `main` il 25/12 su richiesta dell'autore. Le tre pagine usano PindotUI 2026.12.5 (`app/ui/pindot/`, non si modifica), `app/ui/app.css`, `app/ui/app.js` (ripiego WebKitGTK) e `docs/DESIGN.md` (D161)
- Checklist:
  - [x] Importa, Cerca/Raccolta e passata convertite, comandi invoke invariati; prova in Chromium con risposte finte (normale, caso peggiore, vuoto, errore, 900 px, zoom 2); review in contesto pulito per pagina
  - [x] Review del ramo e prova nell'app compilata per Linux (WebKitGTK): doppio clic su «Avanti» che avviava la copia, stili non ricalcolati, 12px di scorrimento, comandi sbagliati tornando all'Inizio a copia in corso; corretti e ricontrollati
  - [ ] Prova nell'app vera sul Mac mini (preparata, esito non riferito): aspetto, ⌥clic, trascinamento nella raccolta, «Prova scorrimento» (schede e sfocatura della barra possono cambiare i tempi)
- Il ramo `claude/analisi-archivio` non tocca le schermate: si unisce senza conflitti attesi, salvo TODO.md e log
- Difetto noto: l'errore del riordino per trascinamento resta in cima alla raccolta e a pagina scorsa non si vede
- Da mandare al progetto PindotUI: nota su pezzi mancanti, regole aggiunte e difetti visti
- Prossimo passo: PindotUI 2026.12.7 in una PR piccola (togliere il `flow-root` di `app.css`, tenere `app.js`)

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

## Consegna 2026-12-21 (thread «Scrivere le fondamenta di Archivista»)
- Stato: ramo `claude/fondamenta-db-impronta-xmp` (3 commit locali sopra `main` 7f783bd, NON inviato: push solo su «push» dell'autore). `cargo test -p nucleo`: 100 test nel nucleo + 1 d'insieme (`tests/fondamenta.rs`), verdi; due revisioni in contesto pulito con controllo avversario dei rilievi, corretti.
- Fatto: (1) `nucleo/src/db.rs` database SQLite con migrazioni (`user_version`), tabelle `foto` e `scritte`; (2) `nucleo/src/impronta.rs` impronta stabile, stesso formato di FotoTag; (3) `nucleo/src/xmp.rs` aggiornamento dei sidecar campo per campo (byte fuori dal campo toccato identici; provato su 56 copie di sidecar darktable veri con `tests/xmp_reali.rs`, ignorato, cartella da `ARCHIVISTA_XMP_COPIE`). L'app NON è collegata: `sidecar::scrivi` si comporta come prima (salta i sidecar di altri programmi).
- Scelte dell'autore 21/12: namespace `https://archivista.app/ns/1.0/` confermato; sidecar dei RAW `DSC_0412.xmp` come dice la SPEC (fatto in `sidecar::percorso`; i `.NEF.xmp` di darktable restano file a parte, Archivista non li aggiorna); il database di FotoTag si importa, non si riusa in loco (da scrivere); scrittura nei sidecar altrui nell'app: non ancora, prima il resoconto di D152.
- Regole per chi usa le fondamenta: percorsi sempre assoluti e scritti sempre allo stesso modo (la chiave è solo testo); `Db::cambia_impronta` va chiamata PRIMA di `registra` del file riscritto; ogni nuova tabella con colonna `impronta` va aggiunta a `cambia_impronta` (un test lo ricorda).
- Prossimo passo: collegare `registra`+`aggiorna` al riconoscimento e ai registri (gusto.json passa per impronta), poi le migrazioni delle funzioni D131-D160.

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

## Consegna 2026-12-13 (thread «Pubblicare Archivista su GitHub»)
- Stato: repository pubblico f-loren/Archivista, ramo `main` (versione anonimizzata, D117). Prova automatica su Windows, Linux (Ubuntu 24.04) e macOS passata. La cartella `AppFotoTag/Archivista` lavora su `main`.
- Il lavoro della notte del 13/12 (con le notti del 9 e 10/12) è portato su `main` come differenza, con il sì dell'autore del 13/12.
- Regola: `master` e `notte/*` fino al 13/12 sono storia privata, mai inviati. Le notti nuove partono da `main`.
- Proposte aperte: un LEGGIMI per la pagina GitHub.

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
