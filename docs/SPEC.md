# Archivista: specifica

> **Approvata dall'autore il 9/12/2026** (card «Approvo, mettila nel repo»). Prende il posto della SPEC di FotoTag del 31/10, ora in `docs/archivio/SPEC-fototag-2026-11.md`, ed è la SPEC anche della parte Importa che era di FotoOrdina. Le righe con **proposta** erano scelte fatte al posto dell'autore: approvate con la SPEC il 9/12; il segno resta per sapere da dove vengono. Aggiunta dopo l'approvazione: «Non importare» (D104, l'autore 9/12).

Le decisioni non si ricopiano: «D88» rimanda alla tabella Decisioni di `docs/INTENZIONI.md`, «N53» è una decisione di FotoOrdina per la parte Importa (D97): FotoOrdina è stata cancellata il 14/12/2026 con la sua tabella, e per quelle regole fa fede il testo di questa specifica. Il percorso passo per passo, con le parole dell'autore, è in `docs/PERCORSO.md`: questa specifica dice che cosa c'è in ogni schermata, come si comporta e come si prova. L'aspetto (colori, caratteri, spaziature) sta in `DESIGN.md`.

## 1. Obiettivo e perimetro

**Cosa fa.** Dà un posto alle foto quando arrivano (**Importa**) e le fa ritrovare quando servono (**Cerca**), da una finestra sola. Nasce dall'unione di FotoOrdina e FotoTag, col codice di FotoTag come base (D97).

**Chi la usa.** Un fotografo, digitale e pellicola, da solo sul suo Mac. App da pubblicare, per fotografi in generale (D94): il caso di partenza è l'autore, ma nulla dell'interfaccia dipende dal suo archivio (D38).

**Carico.** Mac, Windows e Linux su computer da scrivania, con la stessa interfaccia (D106; era «Mac con chip Apple e macOS 15»). Versioni minime dei tre sistemi da fissare con gli installatori (Aperta 12). Un'importazione è una scheda da qualche decina a qualche centinaio di file. L'archivio arriva a decine di migliaia di foto (riferimento: 87.791 foto in 3.557 cartelle). Un utente alla volta, nessun server.

**Tre posti** (D94), scelti nelle Impostazioni:
- l'**archivio**, una cartella su un disco o in rete, con la sua **copia di sicurezza** facoltativa su un altro disco;
- il **Mac** dove si apre la scheda;
- il **disco portatile** facoltativo, archivio parziale per lavorare fuori casa (N58).

**Destinazione.** La v0.1 (§9): il filo completo sul Mac principale. L'Analisi dell'archivio esistente è nella v0.1 (l'autore, card dell'8/12, dopo la rilettura: Cerca deve servire dal primo giorno). Il portatile, la sincronizzazione e la scadenza delle foto di altri arrivano nella v0.2, la pubblicazione nella v0.3 (l'autore, card dell'8/12: «Il filo sul Mac principale»).

**Fuori perimetro.** Analisi nel cloud (D2); eliminare file dell'utente, in qualsiasi forma (N8); riordinare o rinominare l'archivio esistente (D55); la copia periodica archivio → copia di sicurezza, che fa il Mac per conto suo (N51); ritocco, conversione dei negativi, caricamento su Instagram; Mac App Store (Aperta 12); telefoni (D106).

## 2. Regole che ogni schermata rispetta

1. **Nessun file si elimina** dall'app. Le foto di altri scadute si segnalano: eliminarle è una scelta dell'utente, nel Finder (N47).
2. **Nessun file si rinomina** e nessun file esistente si sovrascrive (N45, N49). Unica eccezione: le esportazioni «nome.nef.jpg» diventano «nome.jpg» (N50). I sidecar restano accanto alla foto con lo stesso nome.
3. **La scheda è in sola lettura** (E5 di FotoOrdina).
4. **Tutto in locale** (D2): l'unico traffico di rete è il download dei modelli.
5. **Le foto non cambiano mai da sole.** Copia, sincronizzazione e cartelle vuote creano file e cartelle nuove dove il percorso lo dice. L'app aggiorna da sola solo i sidecar `.xmp`: riconoscimento, correzioni e raccolte (§6, D99, D103); dentro una foto si scrive solo col via dell'utente (D4).
6. **Mai tutto insieme.** Ciò che lavora da solo si vede solo come una riga all'Inizio, che si apre a richiesta (D92). Ogni schermata ha un compito.
7. **«Inizio» da ogni passo** riporta alla scelta, senza perdere ciò che si stava facendo: un'importazione a metà riprende da dove era (D93). Scorciatoia ⌘0 *(proposta)*.
8. **Parole comuni** (D95), nessun nome di casa (D94), ogni testo nel catalogo delle traduzioni (D96).
9. **Si comporta come un'app Mac**: selezione con clic, ⌘ e ⇧, rettangolo, frecce, ⌘A, Esc; ogni comando ha la sua voce di menu.

## 3. Flusso

```
Inizio ─┬─ Importa: Scheda inserita → Dividi → Dettagli (un blocco alla volta) → Copia ─┬─ Mostra nel Finder
        │                                                                              └─ Cerca fra le foto importate ─┐
        └─ Cerca: Per tema | Per sessione → Risultati (Non è questo, Trova simili) → Raccolta → Zip | Al telefono   ◄──┘

Da soli, visibili come riga all'Inizio: Riconoscimento delle foto nuove e Analisi dell'archivio (v0.1) ·
Foto di altri in scadenza, Sincronizzazione (v0.2)
```

Un **blocco** è un rullino (pellicola) o una sessione (digitale): l'unità che l'utente nomina, che finisce in una cartella e che la ricerca per sessione ritrova.

## 4. Schermate

### 4.1 Inizio (D88, D92)
- Titolo «Che cosa vuoi fare?», due pulsanti: **Importa** e **Cerca**. Con una scheda collegata, sotto Importa: «Scheda collegata: NIKON D750 · 23 foto · dal 14 al 16 nov 2025» e Importa è il pulsante predefinito (↩). L'app non passa mai da sola a Importa.
- Senza scheda, Importa apre il pannello di macOS per scegliere una scheda o una cartella.
- Sotto, al massimo una riga per ogni lavoro da solo, solo quando c'è qualcosa da dire: «Riconosciute 48 foto nuove», «2 rullini di altri si possono eliminare da domani. Vedi», «24 foto sincronizzate con l'archivio. Vedi», «Analisi dell'archivio: 12.400 di 87.791». Un clic apre la schermata del lavoro.
- **Primo avvio** *(proposta)*: la prima volta che si preme Importa o Cerca, l'app chiede «Dove tieni le tue foto?» (pannello di macOS) e quella cartella diventa l'archivio. Copia di sicurezza e disco portatile restano facoltativi, nelle Impostazioni.

### 4.2 Scheda inserita (N54)
- Miniature della scheda, data del primo e dell'ultimo scatto, modello della fotocamera.
- Una domanda sola per scheda: **Scansioni di pellicola** o **Foto digitali**, senza scelta predefinita (dai file non si capisce). Avanti si accende dopo la scelta.
- Gli scatti già importati prima sono segnati e non si ricopiano (registro `importati`). Quelli lasciati fuori con «Non importare» (§4.3) sono segnati come non importati e restano fuori anche questa volta, finché non si sceglie «Importa lo stesso» *(proposta)*.
- Valgono ancora le regole di FotoOrdina che proteggono i file *(proposta dalla rilettura)*: i video si copiano col loro blocco (N42); uno scatto senza data non ha cartella e si segnala (N35); prima della copia un riepilogo dice quanti file e quanti byte (N36); una scheda che non torna si chiude con «Chiudi senza riprendere» (N43).

### 4.3 Dividi (N53, N55, D104)
- Tutte le miniature in fila, nell'ordine di scatto, con i tagli già proposti: pausa fra due scatti oltre 10 minuti per le scansioni, oltre 3 ore per il digitale (valori di `Importazione.pausa`), cambio di giorno, scatto vuoto (fotogramma quasi uniforme: la fonte luminosa fra due rullini) *(soglia dello scatto vuoto: proposta, da provare su una scheda vera)*.
- Un clic fra due foto mette o toglie un taglio. Titolo «Divise in 3 sessioni» (o «3 rullini»), che si aggiorna.
- **Non importare** (D104): sulle miniature selezionate (clic, ⌘, ⇧, rettangolo) il pulsante e la voce di menu le lasciano fuori dalla copia. Restano nella fila, attenuate e barrate, e lo stesso comando su di loro diventa «Importa lo stesso»; il titolo aggiunge «· 4 foto non importate». La scheda non cambia (regola 3): le foto non importate restano solo lì *(aspetto e testi: proposta)*.
- Nessun criterio, profilo o impostazione in questa schermata.

### 4.4 Dettagli (N47, N54, N55, N59)
Un blocco alla volta, «Rullino 2 di 3». Tutto facoltativo tranne quanto detto sotto.
- **Nome**: senza nome la cartella prende il solo giorno.
- **Di chi**: Mie (predefinito) | Di altri. Di altri: il nome è quello del proprietario e il blocco va in Foto di altri, mai nell'archivio.
- **Che cosa**: Personale (predefinito) | Lavoro. Lavoro chiede il **cliente** (obbligatorio, con suggerimenti dai clienti già usati) *(proposta)*.
- Solo per i rullini: **pellicola** (da cui bianco e nero o colore), **ISO** di esposizione, **sviluppo** e **diluizione**. Si propone l'ultimo valore usato.
- **Stacca le selezionate**: le miniature scelte diventano un blocco a sé, con gli stessi dati, da mandare a un altro progetto (N55).
- Pulsanti: «Rullino dopo» e **Copia**, sempre attivo; se a un lavoro manca il cliente, Copia porta a quel blocco e indica il campo.
- Il nome dato dopo l'importazione vive solo nel database e serve a Per sessione: la cartella non si rinomina (D55) *(proposta dalla rilettura)*.

### 4.5 Copia (N48, N56, N57, D91)
- Dal Mac principale copia ogni blocco nell'archivio e nella copia di sicurezza insieme, con un avanzamento per disco. Ogni file copiato si rilegge e si confronta (sha256) con l'originale della scheda.
- Senza l'archivio collegato Copia è spenta e dice perché. Si può saltare solo la copia di sicurezza: l'Inizio lo dice finché non è completa; «Completa la copia» copia dall'archivio quando il disco torna e confronta con gli sha256 presi dalla scheda all'importazione *(proposta dalla rilettura; dalla v0.2 la completa la sincronizzazione)*.
- Due blocchi non condividono mai una cartella: il secondo dello stesso giorno e nome va in «2025-11-16 (2)». Due file con lo stesso nome nello stesso blocco (due fotocamere, contatore ripartito) fermano la Copia prima che parta, col motivo; un file già presente con lo stesso sha256 si salta *(proposta dalla rilettura)*.
- Foto di altri: una copia sola, nella cartella scelta col pannello di macOS la prima volta che serve; restano fuori da Cerca.
- Scheda tolta a metà: la copia si ferma col messaggio; ricollegata, riprende senza doppioni (giornale di FotoOrdina).
- Alla fine: le cartelle pronte (§5), se ce ne sono «4 foto non importate restano solo sulla scheda» (D104), **Mostra nel Finder** e **Cerca fra le foto importate**, che apre i blocchi appena copiati come Per sessione (appena copiati sono RAW e scansioni, che non si riconoscono: le parole arrivano con le sviluppate).

### 4.6 Cerca (D84)
- Titolo «Che cosa cerchi?», un campo, la scelta **Per tema** | **Per sessione** (predefinito: Per tema).
- **Per tema**: due parole («bianco e nero natura») cercano in tutto l'archivio. Le parole cercate si riportano al dizionario (sinonimi, famiglie: «natura» trova anche «albero»); una foto corrisponde se ha tutte le parole. Una parola cercata che è l'inizio di più voci le cerca tutte («pesca» trova pesca e pesca sportiva, «tenda» tenda e tenda da campeggio); la voce intera cerca solo quella (l'autore 9/12). Le voci segnate `scrivi: false` (come «all'aperto») non si cercano. Una parola fuori dal dizionario cerca nelle didascalie e con SigLIP, alla soglia di oggi (1%, Aperta 10) *(proposta dalla rilettura)*. Anche una parola incompleta trova le voci che cominciano così («pesc» trova pesca), e gli accenti non contano («citta» trova città) (D118).
- **Per sessione**: quello che si ricorda («Circolo») trova rullini e sessioni per nome, con tipo e mese, senza aprire cartelle. Un clic apre le foto del blocco.
- Sotto il campo, vuoto: le ultime raccolte e i blocchi importati di recente.

### 4.7 Risultati (D83, D84)
- «126 foto in 9 sessioni»: tutte le foto che passano la soglia, raggruppate per blocco (nome, tipo, data), con il numero per gruppo. Nessun limite di numero: il conteggio dice che le hai viste tutte.
- **Non è questo** sulle foto selezionate (anche ⌫): escono da questa combinazione di parole, ora e nelle ricerche dopo; le singole parole della foto non cambiano (§6).
- Nella **foto grande** le parole della foto hanno una ×: toglie la parola da quella foto e la segna come rifiutata, così il riconoscimento non la rimette (§6).
- Spazio apre la foto grande; **Trova simili** (D79-D81) resta dal menu e dal clic destro, coi suoi limiti (300 foto, somiglianza 0,80).
- **Aggiungi alla raccolta** (⌘L) sulle foto selezionate: raccolta nuova o una esistente.

### 4.8 Raccolta (D85-D87)
- Nome, numero di foto, miniature. La raccolta punta alle foto dove sono: nessun file si copia.
- **Crea zip**: le foto della raccolta così come sono, in uno zip nella cartella scelta *(predefinita: Download; proposta)*.
- **Al telefono**: aperta (Aperta 13); nella v0.1 c'è solo lo zip *(proposta)*.
- «3 foto nuove corrispondono alla raccolta. Guarda»: la raccolta ricorda la ricerca da cui è nata e conta le foto entrate dopo che le corrispondono; Guarda le mostra, una per una si aggiungono.
- **Nei sidecar** (D103, l'autore 8/12): ogni foto della raccolta ha `Serie|nome` nel suo `.xmp`, scritto da solo come il riconoscimento (D99); la raccolta sopravvive anche se si perde il database, e le serie già scritte da FotoTag diventano raccolte. Rinominare una raccolta riscrive da sola i sidecar delle sue foto; eliminarla toglie `Serie|nome` dai sidecar e non tocca le foto.
- La raccolta ricorda la prima ricerca per tema da cui ha preso foto; se non ne ha (nata da Per sessione o da Trova simili) non mostra la riga delle foto nuove *(proposta dalla rilettura)*.

### 4.9 Analisi dell'archivio (D82, D92; nella v0.1)
- Parte da sola dopo che l'archivio è scelto, su tutte le foto sviluppate e convertite (non RAW né scansioni negative, D63), e poi su ciò che vi entra da fuori.
- Lavora in coda quando il Mac è alimentato, riprende da dove era, non tocca le foto; scrive solo i sidecar (D99).
- La schermata dice quante foto sono analizzate e quante mancano, per pellicola, digitali e lavoro. All'Inizio una riga sola.
- I blocchi vecchi prendono il nome dalla loro cartella, letta coi profili (D54), così Per sessione li trova.
- Riprende ciò che FotoTag sa già: impronte SigLIP e tag, ricondotti alle parole del dizionario coi sinonimi.
- Aperta 13: se parte prima o dopo il riordino dell'archivio.

### 4.10 Schermate della v0.2
- **Foto di altri** (N47): i blocchi di altri con il proprietario, la data e i giorni che mancano alla scadenza (predefinito 3, nelle Impostazioni). Mostra nel Finder; nessun pulsante elimina.
- **Sincronizzazione** (D89, N49, N50): che cosa è arrivato in archivio dal portatile o dal disco portatile, esportazioni comprese, che cosa è stato corretto («.nef.jpg» → «.jpg») e che cosa è rimasto fuori (stesso nome, contenuto diverso: segnalato, non sovrascritto). Sempre la riga «Niente è stato cancellato o sovrascritto».

### 4.11 Impostazioni
Generali: archivio, copia di sicurezza, disco portatile (v0.2), cartella Foto di altri e giorni di scadenza (v0.2), modello delle cartelle (§5). Riconoscimento: modelli scaricati e spazio occupato, lingua dei tag (D69). Profili: quelli di oggi (D54), che dicono come leggere i nomi delle cartelle vecchie.

### 4.12 Parole mie e passata (D112-D114; nella v0.1)
Il riconoscimento dice che cosa c'è in una foto; le **parole mie** dicono che cosa ne pensa l'utente («calma», «mio stile», «da stampare»). Non le indovina nessun modello: l'app le impara dagli esempi che l'utente segna. Mockup: `docs/mockup/passata.html`.
- **Dove si apre**: dalla Raccolta e dai Risultati di Cerca per sessione, «Passata…» sulla cartella o sulla raccolta mostrata; anche dal menu Foto *(posizione: proposta)*.
- **Inizio della passata**: l'utente scrive fino a 7 parole, nuove o già sue (completamento dalle parole mie esistenti). Sopra, il registro di quella cartella: quali parole ci sono già passate e quando, con quante foto confermate («calma · 12/12 · 14 foto»). Una parola già passata si può ripassare.
- **Una parola alla volta**: la griglia della cartella con la parola in alto e «2 di 7». Un clic (o Spazio) segna sì; ⌥clic segna no; senza segno resta «non deciso». Le prime foto le sceglie l'utente; **da 3 sì** l'app mette in cima le foto che somigliano di più a quelle col sì e di meno a quelle col no, e le segna con un bordo tratteggiato «proposta» *(soglia e ordine: proposta)*. Ogni sì o no rifà l'ordine.
- **Fine di una parola**: «Parola dopo» o Invio. Si scrivono nel sidecar solo le foto col sì (D113). Il registro guadagna una riga: cartella o raccolta, parola, data, foto viste, sì, no.
- **Interrompere**: «Fine passata» in qualunque momento. Le parole già chiuse restano nel registro; quella in corso vi entra con le foto confermate fin lì, segnata «interrotta».
- **Con l'uso**: in Cerca una parola mia trova le foto confermate; sotto un divisorio «Forse (n)» mostra le foto di tutto l'archivio più vicine ai suoi esempi, con sì e no come nella passata *(proposta)*. Così la parola impara anche fuori dalla cartella dove è nata. Una foto col no non torna fra i «Forse».
- **Nel sidecar**: `lr:hierarchicalSubject` con il ramo `Mie|calma` e `dc:subject` con `calma`, accanto alle parole del dizionario; i no stanno in `archivista:rifiutate` come le correzioni (§6) *(nome del ramo: proposta; nelle Impostazioni si può cambiare)*.
- **Nel dizionario** (D101): una parola mia è una voce dell'utente senza regole: si accende solo con il sì. Ha i suoi sinonimi e si rinomina dalle Impostazioni (Dizionario); rinominarla aggiorna i sidecar, come le raccolte (D103).
- **Come impara**: confronta le impronte SigLIP (D105) delle foto col sì e col no con quelle delle altre, sul computer, senza un modello in più e senza rete (D2) *(proposta)*.

## 5. Cartelle e nomi (N45, N46, N56, N59)

- I file tengono il nome della fotocamera o dello scanner, estensione compresa (N45).
- **Modello Generico**, predefinito per tutti (D38, E1 di FotoOrdina) *(proposta dalla rilettura)*: `{anno}/{AAAA-MM-GG nome}/` con dentro `raw/` e `sviluppate/` (digitale) o `scansione/` e `conversione/` (pellicola); per un lavoro `{anno}/{AAAA-MM-GG cliente - nome}/`. Per i rullini la data è quella della scansione, l'unica certa. Senza nome: `{AAAA-MM-GG}`.
- **Modello dell'autore** (N46), nel suo profilo e non nell'app: `Personale/Analogiche/{anno}/{mese}/{AAAA-MM-GG nome}/scansione/` e `conversione/`; `Personale/Digitali/{anno}/{mese}/{uscita}/raw/` e `sviluppate/`; `Lavoro/{anno}/{AAAA-MM cliente - lavoro}/`. La cartella della consegna nasce solo quando serve (N59).
- I nomi delle cartelle si fissano nella lingua dell'interfaccia quando si sceglie l'archivio e non si ritraducono più. Nella v0.1 il modello si sceglie fra questi due, senza modello libero.
- Foto di altri: `{cartella Foto di altri}/{AAAA-MM-GG proprietario}/`, fuori dall'archivio.
- Le cartelle vuote `conversione/` e `sviluppate/` servono come destinazione delle esportazioni dei programmi di conversione e sviluppo (N56).

## 6. Riconoscimento, correzioni e file

- **Che cosa riconosce** (D82): bianco e nero o colore (saturazione media, come i tag fissi), i temi del contenuto (paesaggio, persone, natura, città…), più ciò che si sa dall'importazione senza chiederlo di nuovo: nome del blocco, data, lavoro o personale, cliente, pellicola.
- **Su che cosa**: le foto sviluppate e le conversioni, non i RAW né le scansioni negative (D63). Parte quando compaiono foto nuove in `sviluppate/` o `conversione/` di un blocco importato, mentre l'app è aperta o alla sua apertura.
- **Formati** (D48, D119): JPG, TIFF (anche a 16 bit) e HEIC nella v0.1; per gli HEIC la libreria immagini di oggi non basta, la via è da scegliere.
- **Con che cosa** (D100, l'autore 8/12; supera la prima risposta «solo SigLIP» dello stesso giorno): specialisti per immagini più un nostro interprete. Gli specialisti sono SigLIP 2 base a 384 px (D105; D20, impronte già calcolate in sottofondo, D65) e il framework Vision di macOS: classificazione in 1.303 concetti (prima revisione) con la loro sicurezza, volti e persone (quanti, quanto spazio occupano), animali, orizzonte; da macOS 15 anche il punteggio estetico e se una foto è «di servizio» (schermate, documenti, ricevute). Il bianco e nero viene dalla saturazione media (sotto 12, come i tag fissi). Le scritte (regole `testo`) si leggono con Vision solo sulle foto di servizio o dove si vede del testo, perché leggerle costa più di tutto il resto *(proposta)*. Trova simili resta sulle impronte SigLIP: l'impronta di Vision risente del bianco e nero. L'**interprete** è codice nostro: legge le uscite degli specialisti e, con le regole del dizionario (§6 bis), le traduce sempre nello stesso modo in parole del dizionario, mai fuori lista.
- **Prima del codice, una prova** (D100): su 200 foto dell'archivio dell'autore etichettate a mano, specialisti più interprete contro tre modelli che scrivono, vincolati al dizionario: Qwen3.5 2B, VisionPsy2-850M (Qwen3.5 0,8B migliorato, uscito il 3/12/2026) e MiniCPM-V 4.6 (circa un miliardo di parametri, SigLIP 2 più Qwen3.5 0,8B), tutti Apache 2.0 *(MiniCPM-V 4.6: proposta dalla ricerca dell'8/12)*; si misurano parole giuste e secondi a foto sul Mac mini, e se Vision trova anche le persone di spalle (se no, un rilevatore di persone in Core ML). Un'anteprima nel cloud dell'8/12 (50 foto pubbliche COCO, 25 parole, senza Vision; `prova-modelli-cloud/rapporto.md`) dà Qwen3.5 2B primo (F1 0,84), SigLIP 2 più interprete subito dietro (0,78-0,81) e circa 27 volte più veloce nella taglia base; VisionPsy2 0,70, Qwen3.5 0,8B 0,68, MiniCPM-V 4.6 0,63. Nel secondo giro (candidati della ricerca: EmbeddingGemma 2, CLIP di Friburgo, SigLIP 2 NaFlex, Qwen3-VL 2B, North-Micro-Vision, Granite Vision 3.3 e 4.0, Ovis2.5, SigLIP 2 a 384 e 512 px) nessuno ha battuto SigLIP 2 base né Qwen3.5 2B; il meglio è venuto dall'imbuto. **Esito della prova sul Mac** (9/12, `AppFotoTag/prova-D100/rapporto.md`, 200 foto casuali più 30 mirate): Vision + SigLIP 384 F1 0,913 a 0,28 s a foto, contro Qwen3.5 2B 0,956 a 1,55 s, VisionPsy2-850M 0,906 e MiniCPM-V 4.6 0,876; SigLIP a 512 px va peggio del 384 (0,900 con Vision). Vision trova 14 persone di spalle su 17 con le sagome, quindi il rilevatore in Core ML non serve. **«Tag dettagliati…»** (D105) dà a Qwen3.5 2B le voci generali del dizionario (quelle con almeno 5 voci sotto di sé *(proposta)*), le 10 candidate di SigLIP 384 con le loro famiglie e le voci fisse accese, mai tutto il dizionario: con le sole candidate Qwen non vede quasi mai albero, interno e fiore, perché SigLIP mette in testa le voci specifiche (F1 0,80); con le voci generali sale a 0,81 ma accende parole di troppo, quindi lista e richiesta vanno rifinite prima del codice. Qwen3-VL 8B non si scarica più da solo: «Tag dettagliati…» resta un comando a richiesta su foto scelte, col modello che esce dalla prova. Amazon Nova esiste solo nel cloud (D2). Per dopo: Xiaomi-Lens-0 (Apache 2.0, 4,6 miliardi di parametri, trova e ritaglia nella foto la cosa nominata) potrebbe evidenziare nella foto grande dove sta il soggetto cercato.
- **Licenze dei modelli** (D58, l'app è GPL 3.0) *(proposta dalla ricerca dell'8/12)*: ogni modello che l'app scarica ha licenza Apache 2.0, MIT o BSD, libera anche per uso commerciale, verificata sulla pagina del modello prima di sceglierlo. Esclusi: licenze solo ricerca o non commerciali (FastVLM e MobileCLIP2 di Apple, MetaCLIP 2, i modelli di qualità della raccolta pyiqa); AGPL, che porterebbe obblighi in più alla versione server (YOLO di Ultralytics, Aesthetic Predictor v2.5); le taglie di RF-DETR con licenza PML; i pesi addestrati su Objects365, che l'autore di D-FINE non dà per liberi. Vision è una parte di macOS e non si scarica. Il modello di Apple sul dispositivo (Foundation Models) legge le foto solo da macOS 27 e ha condizioni d'uso proprie di Apple: resta fuori, al più facoltativo più avanti.
- **Correzioni** (D83): «Non è questo» registra la combinazione di parole della ricerca; la × nella foto grande toglie una parola e la segna come rifiutata. Nel sidecar le parole rifiutate stanno in un campo di Archivista (spazio dei nomi XMP proprio, `archivista:rifiutate`), così il riconoscimento non le rimette; valgono anche dopo uno spostamento della foto (identità per impronta) *(campo: proposta dalla rilettura)*.
- **Dove si scrivono** riconoscimento e correzioni (D99, l'autore 8/12): da soli nel sidecar `.xmp` accanto alla foto, per tutti, senza impostazione e senza via; la foto non si tocca mai. Il database dell'app ne tiene una copia per cercare in fretta. Scrivere dentro JPG, TIFF e HEIC resta un comando esplicito (D4, «Scrivi nei file»).
- **Nome del sidecar** *(proposta)*: per i RAW `DSC_0412.xmp` come oggi (D18); per JPG, TIFF e HEIC `DSC_0412.jpg.xmp`, perché in una cartella con `DSC_0412.NEF` e `DSC_0412.jpg` lo stesso nome servirebbe a due foto. Un sidecar che esiste già (Lightroom, darktable, Capture One) si aggiorna toccando solo i campi di Archivista, come oggi (§6 della SPEC di FotoTag).
- **Dati del rullino**: pellicola, ISO, sviluppo e diluizione si scrivono nel sidecar `.xmp` creato all'importazione accanto alla scansione. In quali campi: Aperta 13.

## 6 bis. Dizionario (D101)

L'autore (8/12): un «dizionario univoco» che riconoscimento e modelli devono usare.
- **Una parola per concetto**, in italiano e in inglese (D96, D69). È l'unica fonte delle parole che Archivista scrive nei sidecar e che la ricerca per tema riconosce.
- Ogni voce ha: la **parola**, l'**inglese**, i **sinonimi** che portano lì (prende il posto di «Una forma sola», D78: le 123 righe del profilo dell'autore diventano sinonimi), la **famiglia** (natura › albero, bosco, montagna), le **regole** che la accendono dagli specialisti (es. «ritratto»: un volto oltre l'8% della foto; «montagna»: Vision «mountain» o SigLIP sopra soglia; «bianco e nero»: saturazione sotto 12; «foto di servizio»: Vision la dice di servizio, o SigLIP «screenshot» o «document»).
- Le parole escluse (D76) non servono più: ciò che non è nel dizionario non esce.
- **Segnali interni** (l'autore 9/12): una voce con `scrivi: false` (oggi solo «all'aperto», classe `outdoor` di Vision) l'interprete la può usare, ma non si scrive nei sidecar e non si cerca.
- **Parole di partenza** (l'autore 8/12): dalle classi della classificazione di Vision (1.303 concetti nella prima revisione, elenco letto sul Mac con `supportedIdentifiers`), tradotte in italiano e accorpate dove due classi dicono la stessa cosa; ogni classe di Vision accende così la sua parola senza regole a mano. Si aggiungono le parole che Vision non ha ma la fotografia sì (bianco e nero, ritratto, nebbia, controluce…), accese da saturazione, volti o SigLIP. Prima stesura: Claude; revisione: L'autore *(proposta)*.
- Dizionario di partenza per tutti; l'utente aggiunge parole e sinonimi nelle Impostazioni (Dizionario). Si esporta e importa come file, come i profili.
- **Un file di dati, fuori dal codice Swift**: il dizionario è un file JSON (una voce per parola: parola, inglese, sinonimi, famiglia, regole), letto così com'è anche da altri programmi. Serve anche ad «Archivista server», lo stesso schema in un container per un server senza macOS (thread «Riconoscimento foto sul server dell'associazione»). Le regole sono scritte per tipo di segnale: `vision` (classi), `siglip` (frase breve: SigLIP 2 ne legge al massimo 64 token), `pixel` (saturazione per il bianco e nero, esposizione, nitidezza, grana, a piena risoluzione), `volti` (quanti, quanto spazio), `persone` (un conteggio, anche di spalle), `testo` (scritte lette), `scena` (interno o esterno, da Places365) e `oggetti` (riquadri di oggetti, da YOLOv8s Open Images V7), questi due solo sul server, dove rimediano a interno, albero e fiore che SigLIP da solo vede male (prova v3, 9/12); sul Mac volti e persone vengono da Vision, sul server da specialisti con licenza libera (per esempio YuNet, MIT, per i volti) scelti nel thread del server; l'elenco resta aperto ad altri tipi: dove uno specialista non c'è (sul server manca Vision) l'interprete ignora le sue regole e usa le altre. Per questo ogni parola nata da una classe di Vision ha anche una regola `siglip` (la stessa parola come frase), così si accende anche senza Vision.
- **Lingua nei sidecar** (l'autore 8/12): la parola si scrive nella lingua dei tag scelta nelle Impostazioni (D69); la ricerca dell'app trova lo stesso le due lingue, perché il dizionario le lega.
- **Famiglie** (l'autore 8/12): tanti livelli quanti ne servono (natura › pianta › albero › quercia). Nel sidecar la parola si scrive con tutta la sua famiglia in `lr:hierarchicalSubject` (`natura|pianta|albero|quercia`) e da sola in `dc:subject`; cercare una parola trova anche tutto ciò che sta sotto. Dove Vision ha già una gerarchia la si riprende, accorciando i rami che a un fotografo non servono *(proposta)*.

## 7. Dati

Tutto in `~/Library/Application Support/Archivista/` *(proposta: alla prima apertura l'app riprende il database di FotoTag, se c'è, con analisi, tag, serie e indice di ricerca)*. Tabelle di oggi: `accessi`, `cartelle`, `foto`, `originali`, `importati` (che tiene anche gli scatti lasciati fuori con «Non importare», D104). Nuove:

| Tabella | Cosa tiene |
|---|---|
| `blocchi` | Rullino o sessione: nome, tipo, data, mie o di altri, personale o lavoro, cliente, pellicola, ISO, sviluppo, diluizione, cartella |
| `raccolte`, `raccolta_foto` | Nome, data, ricerca d'origine; foto per impronta |
| `correzioni` | Foto, tema, tolta |
| `copie` | Per blocco e destinazione: completa o da completare |
| `parole_mie`, `esempi` | Parola, sinonimi, data; per foto (impronta) e parola: sì o no, data (§4.12) |
| `passate` | Cartella o raccolta, parola, data, foto viste, sì, no, interrotta (§4.12) |

## 8. Architettura

**La decisione che conta: un'app sola sul codice di FotoTag** (D97). `FotoTagCore` diventa `ArchivistaCore`; `Importazione`, `Giornale`, `Criterio` e `ProfiloOrdina` di FotoOrdinaCore entrano come modulo `Importa` *(nomi: proposta)*. *14/12/2026: FotoOrdinaCore è stato cancellato con FotoOrdina; il modulo Importa si scrive dalle sezioni 4 e 5.* Tutto gira nel processo dell'app, con i modelli sul Mac (D13).

```
Archivista (SwiftUI): Inizio · Importa · Cerca · Raccolta · Impostazioni
        │
ArchivistaCore (senza SwiftUI)
  Importa (da FotoOrdinaCore)     scheda, tagli, copia e verifica, giornale
  Indicizzatore, Albero, Archivio cartelle, SQLite
  Specialisti (Vision, SigLIP)     segnali per ogni foto
  Interprete + Dizionario          segnali → parole, sempre nella lista
  Ricerca, Simili                  impronte, somiglianza
  Tagger (modello che scrive, MLX) solo a richiesta, fra le candidate di SigLIP
  SidecarXMP, Scrittura            file dell'utente
        │
v0.2: aiutante in sottofondo (elemento di login)   sincronizzazione ad app chiusa (D89)
```

**Seconda decisione, nella v0.2:** la sincronizzazione ad app chiusa (D89) chiede un piccolo aiutante registrato come elemento di login, che si sveglia quando compare il volume dell'archivio o del disco portatile.

**Che cosa resta di FotoTag di oggi** (D102, l'autore 8/12: «Solo ciò che serve al filo»; mockup (documento non pubblico)):

| Funzione di FotoTag | In Archivista |
|---|---|
| Albero delle cartelle (barra laterale) | Esce. Al suo posto Cerca per sessione; accessi ai dischi e indice restano dietro |
| Analizza, Rivedi, Conferma tag | Esce. Riconoscimento automatico; si correggono solo gli errori (Non è questo, × sulle parole nella foto grande) |
| Analisi con Qwen | Cambia: Foto ▸ Tag dettagliati… a richiesta, sulle foto scelte, risultato nel sidecar |
| Scrivi nei file (dentro i JPG) | Resta come voce di menu (Foto ▸ Scrivi dentro i file…, ⌘S), fuori dal filo |
| Serie | Diventa la Raccolta: una raccolta si scrive da sola nel sidecar come `Serie\|nome` (D103), le serie esistenti diventano raccolte |
| Stato | Esce dall'interfaccia; ciò che è già scritto nei file resta |
| Trova simili | Resta: Risultati, clic destro, ⌥⌘F; allarga anche una raccolta (D87) |
| Forma unica e parole escluse | Diventano il Dizionario (§6 bis) |
| Profili | Restano nelle Impostazioni, per le cartelle vecchie (Analisi dell'archivio) |
| Collegamento JPG e RAW | Resta, automatico e senza schermata |
| Foto grande, zoom, ⌘Z, scorciatoie | Restano |

Il codice tolto resta nella storia git.

## 9. Versioni e criteri di accettazione

### v0.1: il filo sul Mac principale
Inizio, Importa con copia e verifica nell'archivio e nella copia di sicurezza, Foto di altri come cartella a parte (senza la riga della scadenza), riconoscimento delle foto nuove, Analisi dell'archivio esistente, Cerca per tema e per sessione, Risultati, Raccolta con zip, parole mie con la passata (D114). Testi nel catalogo, interfaccia in italiano.

Criteri, da provare a mano su una scheda di prova e su un archivio di prova:
1. Con una scheda di 23 foto collegata, all'apertura l'Inizio mostra modello, «23 foto» e le date, con Importa e Cerca; l'app resta sull'Inizio finché non si sceglie.
2. Una scheda digitale con tre sessioni dello stesso giorno separate da più di 3 ore: Dividi propone 3 sessioni. Un clic fra due foto le fa diventare 4, un secondo clic 3.
3. Una scheda di scansioni con tre rullini separati da pause di più di 10 minuti: Dividi propone 3 rullini.
4. Dopo la copia, ogni file ha lo stesso sha256 nell'archivio, nella copia di sicurezza e sulla scheda; i nomi sono quelli della scheda (`DSC_0412.NEF` resta `DSC_0412.NEF`); sulla scheda l'elenco dei file e i loro sha256 sono identici a prima (esclusi i file nascosti di sistema).
5. Un rullino «Casentino» scansionato il 16/11/2025 finisce in `Personale/Pellicola/2025/11/2025-11-16 Casentino/scansione/`, con `conversione/` vuota accanto; un blocco senza nome in una cartella col solo giorno.
6. Importando di nuovo la stessa scheda, tutte le foto sono segnate come già importate e Copia non ricopia nulla.
7. In Dividi, selezionate 3 foto di 23 e scelto «Non importare»: la copia porta le altre 20 e alla fine dice «3 foto non importate restano solo sulla scheda»; sulla scheda niente è cambiato. Importando di nuovo la scheda, le 3 sono segnate come non importate e Copia non le copia; «Importa lo stesso» su una di loro e Copia copia solo quella.
8. Con la copia di sicurezza staccata, la copia nell'archivio va a buon fine e l'Inizio dice che la copia di sicurezza è da completare; ricollegato il disco, «Completa la copia» la finisce e la riga sparisce.
9. Staccando la scheda a metà copia la copia si ferma col messaggio; ricollegata, riprende e alla fine non ci sono doppioni.
10. «Cerca fra le foto importate» mostra solo i blocchi appena copiati, con le loro foto.
11. Esportate 20 foto (10 in bianco e nero) in `sviluppate/`, con l'app aperta entro 5 minuti «bianco e nero» le trova tutte e 10 e nessuna delle altre 10 *(tempo: proposta)*.
12. Per sessione, «Casentino» trova il rullino del criterio 5 con tipo e mese, senza aprire cartelle.
13. Sulle 200 foto della prova (D100), etichettate a mano per 10 parole del dizionario, per ogni parola il riconoscimento scelto ha ragione (sì giusti più no giusti) almeno il 90% delle volte, contando solo le foto non incerte *(soglia: proposta)*. Regola della prova: vincono gli specialisti se arrivano almeno al 90% delle risposte giuste del miglior modello che scrive *(proposta)*. Misura del 9/12 con Vision + SigLIP 384: sopra il 90% su 9 parole, regola della prova soddisfatta (1.868 risposte giuste contro 1.895 di Qwen3.5 2B, il 98,6%); **limite noto**: «albero» all'85,8%, da rivedere con il dizionario.
14. Su un archivio di prova di 1.000 foto già riconosciute, con 40 foto in bianco e nero di natura sparse in 12 cartelle, «bianco e nero natura» ne trova almeno 36 su 40, fra i risultati ci sono al massimo 10 foto sbagliate, e il titolo dice quante foto e in quante sessioni *(soglie: proposta)*.
15. «Non è questo» su una foto: sparisce dai risultati, non torna ripetendo la ricerca né dopo aver chiuso e riaperto l'app.
16. Una raccolta di 12 foto c'è ancora dopo la riapertura; nell'archivio non c'è nessun file nuovo oltre ai sidecar, e le 12 foto hanno byte identici a prima; ognuno dei 12 sidecar contiene `Serie|` col nome della raccolta; rinominata la raccolta, i 12 sidecar hanno il nome nuovo; lo zip contiene 12 file identici agli originali.
17. Esportate in `sviluppate/` 5 foto nuove che corrispondono alla ricerca di una raccolta, la raccolta dice «5 foto nuove corrispondono».
18. Da ogni schermata «Inizio» (e ⌘0) riporta alla scelta; tornando a Importa la scheda riprende dal blocco dov'era.
19. Senza il profilo dell'autore, nessuna cartella né testo dell'interfaccia contiene nomi presi dall'archivio dell'autore (dischi, associazioni, nomi propri, parole del suo profilo; elenco tenuto fuori dal repository); il controllo vale per i testi dell'interfaccia, non per il dizionario (l'autore 9/12). Avviata con la lingua di prova a doppia lunghezza di Xcode, ogni testo dell'interfaccia appare allungato: nessuno resta fuori dal catalogo.
20. Sul Mac mini M2 Pro, con 80.000 foto già riconosciute, la lista intera di «bianco e nero natura» compare in meno di 2 secondi alla seconda ricerca dopo l'avvio.
21. Sull'archivio vero, scelto l'archivio e lasciato il Mac mini acceso una notte, l'Analisi dell'archivio arriva in fondo (o dice a che punto è e quanto manca); poi «Pratomagno», un rullino importato prima di Archivista, si trova Per sessione.
22. Passata su una cartella di 60 foto con 3 parole: dopo «Fine passata», le foto col sì hanno nel sidecar `Mie|parola`, quelle col no o non decise no; il registro della cartella mostra le 3 righe con data e numeri, e c'è ancora dopo la riapertura.
23. Usando la passata sulle foto dell'autore (D116), per 3 parole sue con almeno 10 sì ciascuna, il registro mostra che almeno metà delle proposte giudicate ha avuto il sì *(soglia: proposta)*. Se non ci arriva, si ridiscute come impara.
24. Interrotta la passata alla parola 2 di 3, la parola 1 è nel registro, la 2 è segnata «interrotta» con le sue foto confermate, la 3 non c'è.
25. Nessuna parola mia finisce in un sidecar senza un sì (D113): con 3 esempi di «calma», dopo un'Analisi dell'archivio intera nessun sidecar nuovo contiene `Mie|calma`.

### v0.2: il portatile e ciò che lavora da solo
Importazione dal portatile sul disco portatile (D90), disco portatile allineato all'archivio (N58), sincronizzazione ad app chiusa (D89, N49, N50), Foto di altri con la scadenza, il telefono. Criteri da scrivere a fine v0.1.

### v0.3: la pubblicazione
Inglese completo, nome e repository «Archivista» con ricerca sui marchi (D98), firma e notarizzazione, installazione su un Mac pulito. Da decidere prima: la distribuzione (Aperta 12), che contraddice «niente DMG, si compila dal repository» (D56, D64).

## 10. Aperte

Scritte in `docs/INTENZIONI.md` col sì alla SPEC (9/12):
- D99: riconoscimento e correzioni da soli nel sidecar, per tutti (card dell'8/12); supera D4 per i sidecar, precisa D83.
- D100: riconoscimento con specialisti (Vision di macOS, SigLIP 2) e interprete nostro verso il dizionario; prova su 200 foto contro Qwen3.5 2B, VisionPsy2-850M e MiniCPM-V 4.6; il modello che scrive solo a richiesta e solo fra le parole candidate di SigLIP; licenze dei modelli Apache 2.0, MIT o BSD; requisito macOS 15 o successivo, al posto di macOS 14 (card e ricerche dell'8/12). Precisa D13 e D82, risponde in parte all'Aperta 13.
- D101: il dizionario univoco (§6 bis); supera D76 e assorbe D78.
- D102: che cosa resta di FotoTag (§8); supera D28 e D34 per la revisione, D71-D73 e D77 per Serie e Stato nell'interfaccia.
- D103: la raccolta si scrive da sola nei sidecar come `Serie|nome` (card dell'8/12); precisa D85 e D86.
- D104: all'importazione si possono lasciare fuori delle foto con «Non importare» in Dividi (l'autore 9/12, chat del progetto: «si»).
- Da registrare come superate: D19 (gruppi solo a mano: superata da N53 e N55), D9 per il nome dei file (N45).

Restano aperte:
- Aperta 12 (distribuzione e licenza), Aperta 13 (sviluppo e diluizione nel sidecar, riconoscimento per «natura» e «persone», analisi prima o dopo il riordino, telefono).
- Aperta 14: Qwen al momento della ricerca. Cercando una parola, gli specialisti propongono le foto e Qwen controlla solo quelle per quella parola (prova D100: Qwen su poche parole precise F1 0,956; con liste lunghe 0,81; come conferma 0,906).
- Aperta 15: chiusa da D115 e D116.
