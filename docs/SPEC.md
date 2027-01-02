# Archivista: specifica

> **Superata in parte (2/1/2027).** Non valgono più lo stack Rust con Tauri e il primato dell'app da computer (D276, D281), né i percorsi e le schermate dove D182–D281 decidono altro. Il resto vale finché non è riscritta. Fa fede la tabella «Decisioni» di [INTENZIONI](INTENZIONI.md).

> **Approvata dall'autore il 9/12/2026** (card «Approvo, mettila nel repo»). Prende il posto della SPEC di FotoTag del 31/10, ora nel repository di FotoTag (`docs/archivio/SPEC-fototag-2026-11.md`), ed è la SPEC anche della parte Importa che era di FotoOrdina. Le righe con **proposta** erano scelte fatte al posto dell'autore: approvate con la SPEC il 9/12; il segno resta per sapere da dove vengono. Aggiunta dopo l'approvazione: «Non importare» (D104, l'autore 9/12).

Le decisioni non si ricopiano: «D88» rimanda alla tabella Decisioni di `docs/INTENZIONI.md` (D1-D96, dell'epoca FotoTag, in `docs/archivio/decisioni-fototag.md`), «N53» è una decisione di FotoOrdina per la parte Importa (D97): FotoOrdina è stata cancellata il 14/12/2026 con la sua tabella, e per quelle regole fa fede il testo di questa specifica. Il percorso passo per passo, con le parole dell'autore, è in `docs/PERCORSO.md`: questa specifica dice che cosa c'è in ogni schermata, come si comporta e come si prova. L'aspetto è in `docs/DESIGN.md` (PindotUI, D161); i mockup in `docs/mockup/` valgono per la disposizione delle parti non ancora costruite. I testi sono in tono neutro, mai colloquiali (D161).

## 1. Obiettivo e perimetro

**Cosa fa.** Dà un posto alle foto quando arrivano (**Importa**) e le fa ritrovare quando servono (**Cerca**), da una finestra sola. Nasce dall'unione di FotoOrdina e FotoTag, col codice di FotoTag come base (D97).

**Chi la usa.** Un fotografo, digitale e pellicola, da solo sul suo computer. App da pubblicare, per fotografi in generale (D94): il caso di partenza è l'autore, ma nulla dell'interfaccia dipende dal suo archivio (D38).

**Carico.** Mac, Windows e Linux su computer da scrivania, con la stessa interfaccia (D106; era «Mac con chip Apple e macOS 15»). Versioni minime dei tre sistemi da fissare con gli installatori (Aperta 12). Un'importazione è una scheda da qualche decina a qualche centinaio di file. L'archivio arriva a decine di migliaia di foto (riferimento: 87.791 foto in 3.557 cartelle). Un utente alla volta, nessun server.

**Tre posti** (D94), scelti nelle Impostazioni:
- l'**archivio**, una cartella su un disco o in rete, con la sua **copia di sicurezza** facoltativa su un altro disco;
- il **computer** dove si apre la scheda;
- il **disco portatile** facoltativo, archivio parziale per lavorare fuori casa (N58).

**Destinazione.** La v0.1 (§9): il filo completo sul Mac principale. L'Analisi dell'archivio esistente è nella v0.1 (l'autore, card dell'8/12, dopo la rilettura: Cerca deve servire dal primo giorno). Il portatile, la sincronizzazione e la scadenza delle foto di altri arrivano nella v0.2, la pubblicazione nella v0.3 (l'autore, card dell'8/12: «Il filo sul Mac principale»).

**Fuori perimetro.** Analisi nel cloud (D2); eliminare file dell'utente, in qualsiasi forma (N8); riordinare o rinominare l'archivio esistente (D55); la copia periodica archivio → copia di sicurezza, che fa il Mac per conto suo (N51); ritocco, conversione dei negativi, caricamento su Instagram; Mac App Store (Aperta 12); telefoni (D106).

## 2. Regole che ogni schermata rispetta

1. **Nessun file si elimina** dall'app. Le foto di altri scadute si segnalano: eliminarle è una scelta dell'utente, nel gestore dei file (N47).
2. **Nessun file si rinomina** e nessun file esistente si sovrascrive (N45, N49). Unica eccezione: le esportazioni «nome.nef.jpg» diventano «nome.jpg» (N50). I sidecar restano accanto alla foto con lo stesso nome.
3. **La scheda è in sola lettura** (E5 di FotoOrdina).
4. **Tutto in locale** (D2): il solo traffico di rete è il download dei modelli e la ricerca delle versioni nuove su GitHub (D162), che non manda niente dell'utente.
5. **Le foto non cambiano mai da sole.** Copia, sincronizzazione e cartelle vuote creano file e cartelle nuove dove il percorso lo dice. L'app aggiorna da sola solo i sidecar `.xmp`: riconoscimento, correzioni e raccolte (§6, D99, D103); dentro una foto si scrive solo col via dell'utente (D4).
6. **Mai tutto insieme.** Ciò che lavora da solo si vede solo come una riga all'Inizio, che si apre a richiesta (D92). Ogni schermata ha un compito. Unica eccezione: la riga di ripasso delle parole mie, che propone una cosa da fare (D148, §4.12).
7. **«Inizio» da ogni passo** riporta alla scelta, senza perdere ciò che si stava facendo: un'importazione a metà riprende da dove era (D93). Scorciatoia ⌘0 *(proposta)*.
8. **Parole comuni** (D95), nessun nome di casa (D94), ogni testo nel catalogo delle traduzioni (D96).
9. **Si comporta come un'app del sistema su cui gira** (D106): selezione con clic, ⌘ e ⇧, rettangolo, frecce, ⌘A, Esc; ogni comando ha la sua voce di menu. Le scorciatoie scritte con ⌘ valgono con Ctrl su Windows e Linux. Chiudere la finestra non ferma il lavoro in sottofondo: sul Mac la finestra si nasconde, su Windows e Linux resta l'icona nell'area di notifica; si esce solo dal menu (D155).

## 3. Flusso

```
Inizio ─┬─ Importa: Scheda inserita → Dividi → Dettagli (un blocco alla volta) → Copia ─┬─ Mostra nella cartella
        │                                                                              └─ Cerca fra le foto importate ─┐
        └─ Cerca: Per tema | Per sessione → Risultati (Non è questo, Trova simili) → Raccolta → Zip | Al telefono   ◄──┘

Da soli, visibili come riga all'Inizio: Riconoscimento delle foto nuove e Analisi dell'archivio (v0.1) ·
Foto di altri in scadenza, Sincronizzazione (v0.2)
```

Un **blocco** è un rullino (pellicola) o una sessione (digitale): l'unità che l'utente nomina, che finisce in una cartella e che la ricerca per sessione ritrova.

## 4. Schermate

### 4.1 Inizio (D88, D92)
- Titolo «Archivista», due comandi: **Importa** e **Cerca**. Con una scheda collegata, sotto Importa: «Scheda collegata: NIKON D750 · 23 foto · dal 14 al 16 nov 2025» e Importa è il pulsante predefinito (↩). L'app non passa mai da sola a Importa.
- Senza scheda, Importa apre il pannello di sistema per scegliere una scheda o una cartella.
- Sotto, al massimo una riga per ogni lavoro da solo, solo quando c'è qualcosa da dire: «Riconosciute 48 foto nuove», «2 rullini di altri si possono eliminare da domani. Vedi», «24 foto sincronizzate con l'archivio. Vedi», «Analisi dell'archivio: 12.400 di 87.791». Un clic apre la schermata del lavoro.
- **Primo avvio** *(proposta)*: la prima volta che si preme Importa o Cerca, l'app chiede la «Cartella dell'archivio» (pannello di sistema) e quella cartella diventa l'archivio. Copia di sicurezza e disco portatile restano facoltativi, nelle Impostazioni.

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
- **Tipo**: Personale (predefinito) | Lavoro. Lavoro chiede il **cliente** (obbligatorio, con suggerimenti dai clienti già usati) *(proposta)*.
- Solo per i rullini: **pellicola** (da cui bianco e nero o colore), **ISO** di esposizione, **sviluppo** e **diluizione**. Si propone l'ultimo valore usato.
- Solo per i rullini, facoltativi: **anno** (o anno e mese) in cui è stato scattato e **luogo**, scritti nel sidecar di ogni foto e cercabili; la cartella resta per data di scansione (D143, D55, D130).
- **Stacca le selezionate**: le miniature scelte diventano un blocco a sé, con gli stessi dati, da mandare a un altro progetto (N55).
- Pulsanti: «Rullino successivo» e **Copia**, sempre attivo; se a un lavoro manca il cliente, Copia porta a quel blocco e indica il campo.
- Il nome dato dopo l'importazione vive solo nel database e serve a Per sessione: la cartella non si rinomina (D55) *(proposta dalla rilettura)*.

### 4.5 Copia (N48, N56, N57, D91)
- Dal Mac principale copia ogni blocco nell'archivio e nella copia di sicurezza insieme, con un avanzamento per disco. Ogni file copiato si rilegge e si confronta (sha256) con l'originale della scheda.
- Senza l'archivio collegato Copia è spenta e dice perché. Si può saltare solo la copia di sicurezza: l'Inizio lo dice finché non è completa; «Completa la copia» copia dall'archivio quando il disco torna e confronta con gli sha256 presi dalla scheda all'importazione *(proposta dalla rilettura; dalla v0.2 la completa la sincronizzazione)*.
- Due blocchi non condividono mai una cartella: il secondo dello stesso giorno e nome va in «2025-11-16 (2)». Due file con lo stesso nome nello stesso blocco (due fotocamere, contatore ripartito) fermano la Copia prima che parta, col motivo; un file già presente con lo stesso sha256 si salta *(proposta dalla rilettura)*.
- Foto di altri: una copia sola, nella cartella scelta col pannello di sistema la prima volta che serve; restano fuori da Cerca.
- Scheda tolta a metà: la copia si ferma col messaggio; ricollegata, riprende senza doppioni (giornale di FotoOrdina).
- Alla fine: le cartelle pronte (§5), se ce ne sono «4 foto non importate restano solo sulla scheda» (D104), **Mostra nella cartella** e **Cerca fra le foto importate**, che apre i blocchi appena copiati come Per sessione (appena copiati sono RAW e scansioni, che non si riconoscono: le parole arrivano con le sviluppate).

### 4.6 Cerca (D84)
- Titolo «Cerca», un campo, la scelta **Per tema** | **Per sessione** (predefinito: Per tema).
- **Per tema**: due parole («bianco e nero natura») cercano in tutto l'archivio. Le parole cercate si riportano al dizionario (sinonimi, famiglie: «natura» trova anche «albero»); una foto corrisponde se ha tutte le parole. Una parola cercata che è l'inizio di più voci le cerca tutte («pesca» trova pesca e pesca sportiva, «tenda» tenda e tenda da campeggio); la voce intera cerca solo quella (l'autore 9/12). Le voci segnate `scrivi: false` (come «all'aperto») non si cercano. Una parola fuori dal dizionario cerca nelle didascalie e con SigLIP, alla soglia di oggi (1%, Aperta 10) *(proposta dalla rilettura)*. Anche una parola incompleta trova le voci che cominciano così («pesc» trova pesca), e gli accenti non contano («citta» trova città) (D118).
- **Escludere e alternative** (D131): «senza <voce>» e «<voce> o <voce>», solo con voci del dizionario; «senza persone» toglie anche ciò che sta sotto. «senza» e «o» non valgono come prefissi (D129).
- **Pastiglie** (D132): le voci scelte diventano pastiglie che si tolgono con un clic; con le voci del dizionario i risultati si aggiornano mentre si scrive.
- **Pellicola e anno** (D139) si cercano in Per tema («Portra 2019»); fotocamera e obiettivo restano a Sfoglia (D47). Per le sigle corte attenzione al prefisso (D129).
- **Per sessione**: quello che si ricorda («Circolo») trova rullini e sessioni per nome, con tipo e mese, senza aprire cartelle. Un clic apre le foto del blocco.
- Sotto il campo, vuoto: le ultime raccolte e i blocchi importati di recente. In Per tema, l'**albero delle parole** (D136): le famiglie del dizionario, attivi solo i rami con foto e il loro numero; un clic mette la voce come pastiglia. Non è una terza ricerca. A sinistra stanno le parole mie, le raccolte e i blocchi recenti, a destra le famiglie (D171).

### 4.7 Risultati (D83, D84)
- «126 foto in 9 sessioni»: tutte le foto che passano la soglia, raggruppate per blocco (nome, tipo, data), con il numero per gruppo. Nessun limite di numero: il conteggio dice che le hai viste tutte. Per le parole fuori dizionario le foto poco sopra soglia vanno in fondo, chiuse sotto «n risultati più deboli», e il titolo le conta (D140). Si aggiornano mentre si scrive (D132).
- **Mescola** (D141), voce di menu: rimescola i risultati senza gruppi per blocco; un comando torna all'ordine normale.
- **Aggiungi parola** (D147) sulle foto selezionate: una voce del dizionario, scritta nel sidecar e protetta dal riconoscimento. Le parole mie si aggiungono rispondendo sì, dubbio o no, mentre si cerca o nella passata (D166, §4.12).
- **Non è questo** sulle foto selezionate (anche ⌫): escono da questa combinazione di parole, ora e nelle ricerche dopo; le singole parole della foto non cambiano (§6).
- Nella **foto grande** le parole della foto hanno una ×: toglie la parola da quella foto e la segna come rifiutata, così il riconoscimento non la rimette (§6). Da tastiera (D150): le parole sono numerate, i tasti 1-9 le tolgono o le rimettono, Invio passa alla foto dopo, «Ripristina» torna alle parole del riconoscimento; ogni comando ha la sua voce di menu.
- La foto grande mostra anche le raccolte in cui sta (un clic apre la raccolta) e le risposte delle parole mie: sì, no, dubbio, con la data (D149). Ha un campo **nota** per la foto, come la raccolta (D146, §4.8).
- Spazio apre la foto grande; **Trova simili** (D79-D81) resta dal menu e dal clic destro, coi suoi limiti (300 foto, somiglianza 0,80). Oltre al blocco di partenza (D81) si possono nascondere i giorni vicini; «riparti da questa» rilancia da un risultato (D142).
- **Aggiungi alla raccolta** (⌘L) sulle foto selezionate: raccolta nuova o una esistente.

### 4.8 Raccolta (D85-D87)
- Nome, numero di foto, miniature. La raccolta punta alle foto dove sono: nessun file si copia. Le miniature si trascinano per dare l'ordine, che sta nel database (D144).
- **Crea zip**: le foto della raccolta così come sono, in uno zip nella cartella scelta *(predefinita: Download; proposta)*; davanti a ogni nome il numero d'ordine (`01_`, `02_`…), byte identici (D144).
- **Nota** (D146): un campo per il perché della raccolta (anche nella foto grande, per una foto), scritto nel sidecar in un campo `archivista:` e cercabile; `dc:description` non si tocca. Ogni nota è un evento datato (D123).
- **Al telefono**: aperta (Aperta 13); nella v0.1 c'è solo lo zip *(proposta)*.
- «3 foto nuove corrispondono alla raccolta. Guarda»: la raccolta ricorda la ricerca da cui è nata e conta le foto entrate dopo che le corrispondono; Guarda le mostra, una per una si aggiungono.
- **Nei sidecar** (D103, l'autore 8/12): ogni foto della raccolta ha `Serie|nome` nel suo `.xmp`, scritto da solo come il riconoscimento (D99); la raccolta sopravvive anche se si perde il database, e le serie già scritte da FotoTag diventano raccolte. Rinominare una raccolta riscrive da sola i sidecar delle sue foto; eliminarla toglie `Serie|nome` dai sidecar e non tocca le foto.
- **Segna come pubblicata** (D169, v0.2): un comando sulla raccolta; le sue foto contano come pubblicate nella vista del gusto (D127). Si può togliere *(proposta)*. Dove si scrive il segno, oltre al database: da decidere con la v0.2.
- La raccolta ricorda la prima ricerca per tema da cui ha preso foto; se non ne ha (nata da Per sessione o da Trova simili) non mostra la riga delle foto nuove *(proposta dalla rilettura)*.

### 4.9 Analisi dell'archivio (D82, D92; nella v0.1)
- Parte col pulsante «Analizza» di una schermata sua, aperta dall'Inizio (D164; il lavoro automatico di D154 viene dopo), su tutte le foto sviluppate e convertite (non RAW né scansioni negative, D63), e poi su ciò che vi entra da fuori.
- Lavora in coda quando il Mac è alimentato, riprende da dove era, non tocca le foto; scrive solo i sidecar (D99).
- La schermata dice quante foto sono analizzate e quante mancano, per pellicola, digitali e lavoro. All'Inizio una riga sola.
- I blocchi vecchi prendono il nome dalla loro cartella, letta coi profili (D54), così Per sessione li trova.
- Riprende ciò che FotoTag sa già: impronte SigLIP e tag, ricondotti alle parole del dizionario coi sinonimi.
- Aperta 13: se parte prima o dopo il riordino dell'archivio.
- **Quando lavora** (D154): di notte, nelle ore scelte nelle Impostazioni (predefinito 1:00-7:00), mai a batteria; fino a 50 foto nuove entrano subito ogni ora. Con la finestra chiusa continua (D155).
- La voce «**Senza parole (n)**» apre le foto a cui il riconoscimento non ha dato parole (D133).
- **Scanner** (D137): marca e modello dello scanner nell'EXIF sono un indizio di pellicola per l'archivio vecchio; il profilo dell'utente vince.
- **Resoconto prima della prima scrittura** (D152): quanti sidecar nuovi può creare, quante foto salta e perché; non chiede un via (D99). Si saltano le foto col sidecar di un altro programma o con dati propri dentro (D163); si trovano comunque in Cerca.
- Il riconoscimento gira nel processo aiutante (D153, §8): se si blocca o cade su una foto, quella risulta non letta e si riparte dalla successiva; dopo cinque cadute di fila l'analisi si ferma e lo dice, e «Riprendi» mette quelle foto in fondo. Dentro le librerie di Foto, Lightroom e Capture One non entra.
- **Schermata** (v0.0.4), un comando giallo alla volta: Scarica (modelli mancanti), Analizza (cartella scelta dall'utente, mai proposta la prima volta; resoconto, avviso su darktable), Ferma, poi Cerca o, se è rimasta a metà, Riprendi. Alla fine: foto analizzate, file .xmp creati, escluse, senza parole e non lette con «Mostra», quattro esempi. L'analisi continua cambiando schermata; chiusa l'app si ferma, e riprende da dove era quando si rilancia.
- Le parole riconosciute stanno anche nel database, per impronta e con la versione di dizionario e soglia: Cerca le trova appena la foto è fatta, anche se accanto non si scrive. Una parola tolta dal nostro sidecar in un altro programma sparisce da Cerca alla prossima analisi della cartella; se sono sparite tutte insieme no, perché darktable riscrive così il file quando per lui vale il catalogo.

### 4.10 Schermate della v0.2
- **Foto di altri** (N47): i blocchi di altri con il proprietario, la data e i giorni che mancano alla scadenza (predefinito 3, nelle Impostazioni). Mostra nella cartella; nessun pulsante elimina.
- **Sincronizzazione** (D89, N49, N50): che cosa è arrivato in archivio dal portatile o dal disco portatile, esportazioni comprese, che cosa è stato corretto («.nef.jpg» → «.jpg») e che cosa è rimasto fuori (stesso nome, contenuto diverso: segnalato, non sovrascritto). Sempre la riga «Niente è stato cancellato o sovrascritto».

### 4.11 Impostazioni
Generali: archivio, copia di sicurezza, disco portatile (v0.2), cartella Foto di altri e giorni di scadenza (v0.2), modello delle cartelle (§5). Riconoscimento: modelli scaricati e spazio occupato, lingua dei tag (D69). Profili: quelli di oggi (D54), che dicono come leggere i nomi delle cartelle vecchie. Analisi: ore di lavoro (D154). Parole mie: frequenza del ripasso, settimana, mese (predefinito) o mai, contando i giorni d'uso (D148).
- **Ripasso** (D148): una riga all'Inizio («Ancora calma?») propone di ripassare le foto col sì da più di un anno d'uso; la risposta nuova si aggiunge, la vecchia resta (D123, D124). È l'eccezione alla regola 6 (§2).
- **Ricollegare l'archivio** (D156): se il disco cambia nome o percorso, l'app confronta col database, mostra quante foto corrispondono e aggiorna i percorsi solo dopo il sì; nessun file si sposta.
- **Archivio staccato** (D157): Cerca, Risultati e Raccolte funzionano dal database e dalle miniature salvate; foto grande, zip e scritture aspettano il disco.

**Modelli di riconoscimento** (D111, D165), sezione dell'Inizio: nome, che cosa riconosce, licenza, dimensione e stato di ogni modello, e «Scarica» con quanto manca. Circa mezzo gigabyte, nella cartella `modelli` fra i dati dell'app. Ogni file ha sha256 fissato nel codice: se non coincide si butta. Uno scaricamento interrotto riprende dal punto in cui era; continua anche cambiando schermata, e intanto l'app non si aggiorna. Senza modelli la passata lo dice e rimanda qui.

**Informazioni** (D162), sezione dell'Inizio: versione in uso e «Cerca aggiornamenti». L'app cerca da sola una volta a ogni apertura, e senza rete non dice niente. Se c'è una versione nuova la sezione si apre e il pulsante diventa «Aggiorna e riavvia»: scarica, controlla la firma, sostituisce l'app e la riapre. Con un'importazione o una copia in corso non parte. Per ora solo sul Mac, l'unico sistema con le Release.

### 4.12 Parole mie e passata (D112-D114, D123-D128, D166-D168, D171; nella v0.1)
Il riconoscimento dice che cosa c'è in una foto; le **parole mie** dicono che cosa ne pensa l'utente («calma», «mio stile», «da stampare»). Non le indovina nessun modello: l'app le impara dagli esempi che l'utente segna. Mockup: `docs/mockup/passata.html` (del 12/12: i gesti sono superati da D167).
- **Quando si risponde** (D166): mentre si cerca e nella passata. Le risposte sono le stesse, vanno nello stesso registro (D123) e insegnano allo stesso modo.
- **Una griglia sola** (D167): Cerca e Passata usano la stessa griglia; cambia solo ciò che le sta accanto. Il clic seleziona sempre (⌘ e ⇧ come in §2, regola 9) e non dà mai una risposta. Si risponde coi pulsanti **Sì**, **Dubbio**, **No** sulla foto, o coi tasti **S**, **D**, **N** su tutte le foto selezionate; i tasti non valgono mentre si scrive in un campo, e ogni risposta ha la sua voce di menu. Un'azione su più foto si annulla in una volta con ⌘Z *(annulla: proposta)*.
- **Dove si apre**: «Passata…» sulle foto mostrate, in Cerca o in una raccolta (D171); anche dal menu Foto *(posizione: proposta)*. Alla fine si torna alle foto di prima.
- **Inizio della passata**: l'utente scrive fino a 7 parole, nuove o già sue (completamento dalle parole mie esistenti). Sopra, il registro di quella cartella: quali parole ci sono già passate e quando, con quante foto confermate («calma · 12/12 · 14 foto»). Una parola già passata si può ripassare.
- **Una parola alla volta**: la griglia della cartella con la parola in alto e «2 di 7». Si apre in griglia (D167) e si risponde come sopra; senza risposta la foto resta «non decisa». Le prime foto le sceglie l'utente; **da 3 sì** l'app mette in cima le foto che somigliano di più a quelle col sì e di meno a quelle col no, e le segna con un bordo tratteggiato «proposta» *(soglia e ordine: proposta)*. Le proposte restano ferme finché non sono tutte giudicate o non si preme «Aggiorna proposte» (D171). «Dubbio» registra la foto come dubbia: resta nel registro del gusto ma non insegna e non conta fra le proposte giudicate (D126) *(conto: proposta)*.
- **Due viste** (D167, D171): Griglia, quella d'apertura, e Una alla volta, con la foto grande e gli stessi pulsanti e tasti.
- **Perché una proposta** (D171): selezionata una foto proposta, il pannello mostra i sì a cui somiglia di più.
- **Fine di una parola**: «Parola successiva» o Invio. Si scrivono nel sidecar solo le foto col sì (D113). Il registro guadagna una riga: cartella o raccolta, parola, data, foto viste, sì, no.
- **Interrompere**: «Fine passata» in qualunque momento. Le parole già chiuse restano nel registro; quella in corso vi entra con le foto confermate fin lì, segnata «interrotta».
- **Con l'uso**: in Cerca una parola mia trova le foto confermate; sotto un divisorio «Forse (n)» mostra le foto di tutto l'archivio più vicine ai suoi esempi, con sì, dubbio e no come nella passata (D115, D166). Così la parola impara anche fuori dalla cartella dove è nata. Una foto col no non torna fra i «Forse».
- **Gruppi** (D125, D168): ogni parola mia sta in un gruppo: Composizione, Luce, Colore, Resa tecnica, Contenuto, Atmosfera, oppure **Uso** per le parole che dicono che cosa fare della foto («da stampare»). Una parola nuova resta «Da assegnare» finché l'utente non sceglie il gruppo *(proposta)*. Nel sidecar il gruppo sta nel mezzo: `Mie|Uso|da stampare`.
- **Nel sidecar**: `lr:hierarchicalSubject` con il ramo `Mie|Atmosfera|calma` e `dc:subject` con `calma`, accanto alle parole del dizionario; i no stanno in `archivista:rifiutate` come le correzioni (§6) *(nome del ramo: proposta; nelle Impostazioni si può cambiare)*.
- **Nel dizionario** (D101): una parola mia è una voce dell'utente senza regole: si accende solo con il sì. Ha i suoi sinonimi e si rinomina dalle Impostazioni (Dizionario); rinominarla aggiorna i sidecar, come le raccolte (D103).
- **Come impara**: confronta le impronte SigLIP (D105) delle foto col sì e col no con quelle delle altre, sul computer, senza un modello in più e senza rete (D2) *(proposta)*.

## 5. Cartelle e nomi (N45, N46, N56, N59)

- I file tengono il nome della fotocamera o dello scanner, estensione compresa (N45).
- **Modello Generico**, predefinito per tutti (D38, E1 di FotoOrdina, D130): `{Personale|Lavoro}/{Pellicola|Digitale}/{anno}/{mese}/{AAAA-MM-GG nome}/` con dentro `raw/` e `sviluppate/` (digitale) o `scansione/` e `conversione/` (pellicola); per un lavoro il nome della cartella è `{AAAA-MM-GG cliente - nome}`. Per i rullini la data è quella della scansione, l'unica certa. Senza nome: `{AAAA-MM-GG}`.
- **Modello dell'autore** (N46), nel suo profilo e non nell'app: `Personale/Analogiche/{anno}/{mese}/{AAAA-MM-GG nome}/scansione/` e `conversione/`; `Personale/Digitali/{anno}/{mese}/{uscita}/raw/` e `sviluppate/`; `Lavoro/{anno}/{AAAA-MM cliente - lavoro}/`. La cartella della consegna nasce solo quando serve (N59).
- I nomi delle cartelle si fissano nella lingua dell'interfaccia quando si sceglie l'archivio e non si ritraducono più. Nella v0.1 il modello si sceglie fra questi due, senza modello libero.
- Foto di altri: `{cartella Foto di altri}/{AAAA-MM-GG proprietario}/`, fuori dall'archivio.
- Le cartelle vuote `conversione/` e `sviluppate/` servono come destinazione delle esportazioni dei programmi di conversione e sviluppo (N56).

## 6. Riconoscimento, correzioni e file

- **Che cosa riconosce** (D82): bianco e nero o colore (saturazione media, come i tag fissi), i temi del contenuto (paesaggio, persone, natura, città…), più ciò che si sa dall'importazione senza chiederlo di nuovo: nome del blocco, data, lavoro o personale, cliente, pellicola.
- **Su che cosa**: le foto sviluppate e le conversioni, non i RAW né le scansioni negative (D63). Parte quando compaiono foto nuove in `sviluppate/` o `conversione/` di un blocco importato, mentre l'app è aperta o alla sua apertura.
- **Formati** (D48, D119, D158): JPG, TIFF (anche a 16 bit) e HEIC nella v0.1; gli HEIC si leggono con libheif (LGPL), inclusa negli installatori dei tre sistemi, data EXIF compresa.
- **Con che cosa** (D100, D109, D120): specialisti per immagini più un nostro interprete, tutti in ONNX e uguali su Mac, Windows e Linux (D106). Gli specialisti sono SigLIP 2 base a 384 px (D105; impronte calcolate in sottofondo, D65), Places365 per interno ed esterno (regole `scena`), un rilevatore di oggetti per albero e fiore (regole `oggetti`), YuNet per i volti (quanti, quanto spazio occupano), D-FINE crowd per le persone, anche di spalle, e la saturazione media per il bianco e nero (sotto 12, come i tag fissi). Le scritte (regole `testo`) non si leggono nella v0.1: manca uno specialista scelto *(proposta del tagliando del 14/12, approvata il 15/12)*. Trova simili resta sulle impronte SigLIP. L'**interprete** è codice nostro: legge le uscite degli specialisti e, con le regole del dizionario (§6 bis), le traduce sempre nello stesso modo in parole del dizionario, mai fuori lista.
- **Prima del codice, una prova senza Vision** (D109): sulle stesse 200 foto dell'archivio dell'autore etichettate a mano (criterio 13), gli specialisti in ONNX più l'interprete; si misurano parole giuste e secondi a foto sul Mac mini. *Storia:* la prova del 9/12 con Vision (`AppFotoTag/prova-D100/rapporto.md`, fuori dal repository) dava Vision + SigLIP 384 F1 0,913 a 0,28 s a foto contro Qwen3.5 2B 0,956 a 1,55 s, con SigLIP a 512 px peggio del 384. «Tag dettagliati…» con un modello che scrive (D105) è fuori dalla v0.1 (D109; Aperta 14). Per dopo: Xiaomi-Lens-0 (Apache 2.0, 4,6 miliardi di parametri, trova e ritaglia nella foto la cosa nominata) potrebbe evidenziare nella foto grande dove sta il soggetto cercato.
- **Licenze dei modelli** (D58, D111; l'app è GPL 3.0): l'app non contiene modelli, li scarica dall'Inizio mostrando nome e licenza di ognuno (§4.11). La parte di SigLIP per le immagini, con l'ingresso di forma fissa, e YOLOv8s in ONNX non esistono già pronti: stanno nella Release `modelli-1` del repository, con licenza, provenienza e script che li hanno prodotti. L'elenco è `nucleo::modelli`. Ammessi Apache 2.0, MIT, BSD e anche AGPL o GPL, compatibili con un'app GPL 3.0 aperta (per esempio YOLOv8s Open Images V7); un modello con licenza non commerciale si può scaricare con l'avviso «solo per ricerca». La licenza si verifica sulla pagina del modello prima di sceglierlo; di D-FINE si usano i pesi crowd, non quelli addestrati su Objects365, che il suo autore non dà per liberi.
- **Correzioni** (D83): «Non è questo» registra la combinazione di parole della ricerca; la × nella foto grande toglie una parola e la segna come rifiutata. Nel sidecar le parole rifiutate stanno in un campo di Archivista (spazio dei nomi XMP proprio, `archivista:rifiutate`), così il riconoscimento non le rimette; valgono anche dopo uno spostamento della foto (identità per impronta) *(campo: proposta dalla rilettura)*. Accanto, `archivista:trovate` e `archivista:messe` dicono quali parole il riconoscimento ha trovato e quali ha aggiunto lui: solo le seconde si possono togliere da sole, e una trovata che poi manca è rifiutata. Si aggiunge una parola dai Risultati (D147). Una voce del dizionario tolta in un altro programma si segna in `archivista:rifiutate` come con la ×: l'app rilegge i sidecar cambiati fuori (data di modifica) (D151); le parole mie tolte altrove: Aperta 16.
- **Dove si scrivono** riconoscimento e correzioni (D99, l'autore 8/12): da soli nel sidecar `.xmp` accanto alla foto, per tutti, senza impostazione e senza via; la foto non si tocca mai. Ogni parola, anche le parole mie, si scrive sia in `dc:subject` sia in `lr:hierarchicalSubject` (con la famiglia, §6 bis), perché darktable legge solo la gerarchia quando ci sono tutti e due (D121). Il database dell'app ne tiene una copia per cercare in fretta. Scrivere dentro JPG, TIFF e HEIC resta un comando esplicito (D4, «Scrivi nei file»).
- **Nome del sidecar** *(proposta)*: per i RAW `DSC_0412.xmp` come oggi (D18); per JPG, TIFF e HEIC `DSC_0412.jpg.xmp`, perché in una cartella con `DSC_0412.NEF` e `DSC_0412.jpg` lo stesso nome servirebbe a due foto. Un sidecar che esiste già (Lightroom, darktable, Capture One) per ora non si tocca: la foto si salta (D163).
- **Dati del rullino** (D145): pellicola, ISO, sviluppo e diluizione si scrivono nel sidecar `.xmp` creato all'importazione accanto alla scansione, e in quelli delle conversioni arrivate dopo: come rami in `lr:hierarchicalSubject` (`Pellicola|HP5`, `ISO|1600`, `Sviluppo|Rodinal 1+50`, nomi tradotti D96) e come parole semplici in `dc:subject`. Anno vero e luogo (D143) e la nota (D146) vanno nel sidecar anche loro.

## 6 bis. Dizionario (D101)

L'autore (8/12): un «dizionario univoco» che riconoscimento e modelli devono usare.
- **Una parola per concetto**, in italiano e in inglese (D96, D69). È l'unica fonte delle parole che Archivista scrive nei sidecar e che la ricerca per tema riconosce.
- Ogni voce ha: la **parola**, l'**inglese**, i **sinonimi** che portano lì (prende il posto di «Una forma sola», D78: le 123 righe del profilo dell'autore diventano sinonimi), la **famiglia** (natura › albero, bosco, montagna), le **regole** che la accendono dagli specialisti (es. «ritratto»: un volto oltre l'8% della foto; «montagna»: SigLIP sopra soglia; «bianco e nero»: saturazione sotto 12; «foto di servizio»: SigLIP «screenshot» o «document»).
- Le parole escluse (D76) non servono più: ciò che non è nel dizionario non esce.
- **Segnali interni** (l'autore 9/12): una voce con `scrivi: false` (oggi solo «all'aperto», dalla regola `scena` di Places365) l'interprete la può usare, ma non si scrive nei sidecar e non si cerca.
- **Parole di partenza** (l'autore 8/12): la prima stesura è nata dalle classi della classificazione di Vision (1.303 concetti nella prima revisione), tradotte in italiano e accorpate dove due classi dicono la stessa cosa, più le parole che la fotografia ha e Vision no (bianco e nero, ritratto, nebbia, controluce…); rivista con l'autore il 9/12. Senza Vision (D109) ogni voce si accende con le sue regole degli altri tipi.
- Dizionario di partenza per tutti; l'utente aggiunge parole e sinonimi nelle Impostazioni (Dizionario). Si esporta e importa come file, come i profili.
- **Un file di dati, fuori dal codice**: il dizionario è un file JSON (una voce per parola: parola, inglese, sinonimi, famiglia, regole), letto così com'è anche da altri programmi. Serve anche ad «Archivista server», lo stesso schema in un container (thread «Riconoscimento foto sul server dell'associazione»). Le regole sono scritte per tipo di segnale: `siglip` (frase breve: SigLIP 2 ne legge al massimo 64 token), `pixel` (saturazione per il bianco e nero, esposizione, nitidezza, grana, a piena risoluzione), `volti` (quanti, quanto spazio: YuNet, MIT), `persone` (un conteggio, anche di spalle: D-FINE crowd, Apache), `scena` (interno o esterno, da Places365) e `oggetti` (riquadri di oggetti, da YOLOv8s Open Images V7), questi due su tutti i sistemi (D120), perché rimediano a interno, albero e fiore che SigLIP da solo vede male (prova v3, 9/12); `testo` (scritte lette) resta nel file ma non si usa nella v0.1 (§6). Il tipo `vision` resta nel file per le voci nate da Vision, e l'interprete lo ignora (D109); per questo ogni parola nata da una classe di Vision ha anche una regola `siglip` (la stessa parola come frase). L'elenco resta aperto ad altri tipi: dove uno specialista manca, l'interprete ignora le sue regole e usa le altre. Una voce può chiedere due indizi di tipo diverso insieme (D138), nella stessa forma per app e server.
- **Colore e formato** (D134, D135): voci con regola `pixel`. Colore: famiglia Colore («rosso», «blu», «poco colore»…), con i TIFF ProPhoto portati in sRGB prima di misurare. Formato: proporzione dei pixel portata alla più vicina fra 1:1, 5:4, 4:3, 3:2, 7:6 e panoramica, più «verticale» o «orizzontale» («quadrata» per 1:1); «panoramica» si unisce a «panorama».
- **Archivista server** (crate `prova/tappa0/server`, Dockerfile accanto; senza schermo, senza login: si raggiunge solo dalla rete interna). Usa `nucleo` e il dizionario. Variabili: `ARCHIVISTA_INDIRIZZO` (default `0.0.0.0:8095`), `ARCHIVISTA_MODELLI` (default `/modelli`: al primo avvio scarica SigLIP 2 384 da Hugging Face a una revisione fissa, con sha256 controllato), `ARCHIVISTA_SOGLIA` (default 0,01), `ARCHIVISTA_THREAD` (default 2). Una richiesta alla volta sul modello. Tre rotte, JSON in UTF-8:
  - `GET /stato`: 200 `{"pronto": true, "modello", "versione": 1, "coseno_min"}`, 503 con `pronto: false` finché scarica o carica. `coseno_min` è il coseno che corrisponde alla soglia: probabilità = sigmoide(exp(logit_scale)·coseno + logit_bias), costanti del modello.
  - `POST /foto` (corpo: JPEG, PNG o TIFF, al massimo 64 MB, oltre 413; illeggibile 400): `{"impronta": [768 numeri], "parole": [{"id", "it", "famiglia", "punteggio"}]}`. Le parole sono le voci con `scrivi` vero la cui regola `siglip` più alta ha probabilità ≥ soglia, al massimo 8; orientamento EXIF rispettato.
  - `POST /testo` (corpo `{"frase": "..."}`, al massimo 200 caratteri): `{"impronta": [768 numeri], "parole": ["collina", ...]}` con le voci italiane trovate da `Dizionario::cerca` e tutte quelle sotto.
  Gli specialisti (volti, persone, scena, oggetti, pixel: `nucleo::specialisti`) girano a ogni foto, e `nucleo::interprete` accende le voci con le regole del dizionario. In `/foto` le parole sono quelle di SigLIP (al massimo 8, dalla più alta) più le voci accese dagli specialisti che non ci sono già, senza limite e senza le voci con `scrivi: falso`. `punteggio` è la probabilità SigLIP; per una voce accesa solo da uno specialista, che non dà un punteggio, vale 1.0. Uno specialista che fallisce spegne solo le sue regole. YOLOv8s-OIV7 non si scarica: lo esporta `prova/tappa0/server/esporta_oiv7.sh` in uno stadio del Dockerfile.
  Errori: `{"errore": "..."}`. Le frasi `siglip` del dizionario si codificano una volta (circa 2 minuti) e restano in `/modelli` con la versione del dizionario e l'impronta delle frasi nel nome.
- **Lingua nei sidecar** (l'autore 8/12): la parola si scrive nella lingua dei tag scelta nelle Impostazioni (D69); la ricerca dell'app trova lo stesso le due lingue, perché il dizionario le lega.
- **Famiglie** (l'autore 8/12): tanti livelli quanti ne servono (natura › pianta › albero › quercia). Nel sidecar la parola si scrive con tutta la sua famiglia in `lr:hierarchicalSubject` (`natura|pianta|albero|quercia`) e da sola in `dc:subject`; cercare una parola trova anche tutto ciò che sta sotto. Le famiglie di partenza riprendono la gerarchia delle classi di Vision, accorciando i rami che a un fotografo non servono *(proposta)*.

## 7. Dati

Tutto nella cartella dati che Tauri dà all'app su ogni sistema (sul Mac `~/Library/Application Support/<id dell'app>/`, nella prova di oggi `org.archivista.tappa0`; D106) *(proposta: alla prima apertura l'app riprende il database di FotoTag, se c'è, con analisi, tag, serie e indice di ricerca)*. Il database è `archivista.db` (SQLite, tabelle in `nucleo/src/db.rs`); le importazioni stanno per ora in un file a parte, `importa.json`.

| Tabella | Cosa tiene |
|---|---|
| `foto` | Percorso, impronta, dimensione e date del file e del sidecar |
| `scritte` | Per impronta, le parole scritte nei sidecar, campo per campo |
| `impronte` | Le impronte già viste, per distinguere un file riscritto da una foto che ha cambiato nome |
| `risposte` | Un evento per ogni risposta: foto (impronta), parola, sì, no, dubbio o tolto, data; mai cancellato (D123, §4.12) |
| `passate` | Cartella o raccolta, parola, data, foto viste, sì, no, proposte giudicate, interrotta (§4.12) |
| `raccolte`, `raccolta_foto` | Nome, data, ricerca d'origine; foto per impronta, con l'ordine (D144) |

In `importa.json`: gli scatti importati, quelli lasciati fuori con «Non importare» (D104), i blocchi (rullino o sessione, coi loro dati) e l'importazione da riprendere (D93).

`parole_mie` tiene la parola e il suo gruppo (D168); i sinonimi mancano ancora. Da creare: `correzioni` (foto, tema, tolta).

## 8. Architettura

**La decisione che conta: un'app sola** (D97), scritta in Rust con Tauri 2 (D107, D108): la parte che lavora sta in `nucleo`, le schermate sono HTML. Il codice Swift di FotoTag resta come riferimento: i suoi test dicono come si devono comportare le parti; il modulo Importa si scrive dalle sezioni 4 e 5 (FotoOrdina è stata cancellata il 14/12/2026). Il riconoscimento gira in un processo aiutante (lo stesso programma), riavviato se si blocca con un limite ai riavvii: un errore del modello non chiude l'app né perde la coda (D153). Si fa prima dell'Analisi, ed è da unire all'aiutante della v0.2 (D89). I modelli restano sul computer (D2).

```
Archivista (Tauri 2, schermate HTML): Inizio · Importa · Cerca · Raccolta · Impostazioni
        │
nucleo (Rust, senza interfaccia)
  Importa                          scheda, tagli, copia e verifica, giornale (§4, §5)
  Indicizzatore, Archivio cartelle, SQLite
  Specialisti (ONNX)               SigLIP, Places365, oggetti, YuNet, D-FINE: segnali per ogni foto (processo aiutante, D153)
  Interprete + Dizionario          segnali → parole, sempre nella lista
  Ricerca, Simili                  impronte, somiglianza
  Sidecar XMP, Scrittura           file dell'utente
        │
dopo la v0.1: modello che scrive per «Tag dettagliati…» (D109)
v0.2: aiutante in sottofondo (avvio con la sessione)   sincronizzazione ad app chiusa (D89)
```

**Seconda decisione, nella v0.2:** la sincronizzazione ad app chiusa (D89) chiede un piccolo aiutante che parte con la sessione dell'utente su ciascun sistema, che si sveglia quando compare il volume dell'archivio o del disco portatile.

**Che cosa resta di FotoTag di oggi** (D102, l'autore 8/12: «Solo ciò che serve al filo»; mockup (documento non pubblico)):

| Funzione di FotoTag | In Archivista |
|---|---|
| Albero delle cartelle (barra laterale) | Esce. Al suo posto Cerca per sessione; accessi ai dischi e indice restano dietro |
| Analizza, Rivedi, Conferma tag | Esce. Riconoscimento automatico; si correggono solo gli errori (Non è questo, × sulle parole nella foto grande) |
| Analisi con Qwen | Cambia: Foto ▸ Tag dettagliati… a richiesta, sulle foto scelte, risultato nel sidecar; dopo la v0.1 (D109) |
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
13. Sulle 200 foto della prova (D100), etichettate a mano per 10 parole del dizionario, per ogni parola il riconoscimento scelto ha ragione (sì giusti più no giusti) almeno il 90% delle volte, contando solo le foto non incerte *(soglia: proposta)*. Regola della prova: vincono gli specialisti se arrivano almeno al 90% delle risposte giuste del miglior modello che scrive *(proposta)*. La misura del 9/12 (Vision + SigLIP 384: sopra il 90% su 9 parole, regola della prova soddisfatta, «albero» all'85,8%) valeva con Vision: senza Vision (D109) va rifatta, e il criterio resta aperto finché non passa.
14. Su un archivio di prova di 1.000 foto già riconosciute, con 40 foto in bianco e nero di natura sparse in 12 cartelle, «bianco e nero natura» ne trova almeno 36 su 40, fra i risultati ci sono al massimo 10 foto sbagliate, e il titolo dice quante foto e in quante sessioni *(soglie: proposta)*.
15. «Non è questo» su una foto: sparisce dai risultati, non torna ripetendo la ricerca né dopo aver chiuso e riaperto l'app.
16. Una raccolta di 12 foto c'è ancora dopo la riapertura; nell'archivio non c'è nessun file nuovo oltre ai sidecar, e le 12 foto hanno byte identici a prima; ognuno dei 12 sidecar contiene `Serie|` col nome della raccolta; rinominata la raccolta, i 12 sidecar hanno il nome nuovo; lo zip contiene 12 file identici agli originali, con i nomi preceduti dal numero d'ordine della raccolta (`01_`…`12_`, D144).
17. Esportate in `sviluppate/` 5 foto nuove che corrispondono alla ricerca di una raccolta, la raccolta dice «5 foto nuove corrispondono».
18. Da ogni schermata «Inizio» (e ⌘0) riporta alla scelta; tornando a Importa la scheda riprende dal blocco dov'era.
19. Senza il profilo dell'autore, nessuna cartella né testo dell'interfaccia contiene nomi presi dall'archivio dell'autore (dischi, associazioni, nomi propri, parole del suo profilo; elenco tenuto fuori dal repository); il controllo vale per i testi dell'interfaccia, non per il dizionario (l'autore 9/12). Avviata con una lingua di prova a doppia lunghezza (ogni testo del catalogo ripetuto due volte), ogni testo dell'interfaccia appare allungato: nessuno resta fuori dal catalogo.
20. Sul Mac mini M2 Pro, con 80.000 foto già riconosciute, la lista intera di «bianco e nero natura» compare in meno di 2 secondi alla seconda ricerca dopo l'avvio.
21. Sull'archivio vero, scelto l'archivio e lasciato il Mac mini acceso una notte, l'Analisi dell'archivio arriva in fondo (o dice a che punto è e quanto manca); poi «Pratomagno», un rullino importato prima di Archivista, si trova Per sessione.
22. Passata su una cartella di 60 foto con 3 parole: dopo «Fine passata», le foto col sì hanno nel sidecar `Mie|<gruppo>|parola`, quelle col no o non decise no; il registro della cartella mostra le 3 righe con data e numeri, e c'è ancora dopo la riapertura.
23. Usando la passata sulle foto dell'autore (D116), per 3 parole sue con almeno 10 sì ciascuna, il registro mostra che almeno metà delle proposte giudicate ha avuto il sì *(soglia: proposta)*. Se non ci arriva, si ridiscute come impara.
24. Interrotta la passata alla parola 2 di 3, la parola 1 è nel registro, la 2 è segnata «interrotta» con le sue foto confermate, la 3 non c'è.
25. Nessuna parola mia finisce in un sidecar senza un sì (D113): con 3 esempi di «calma», dopo un'Analisi dell'archivio intera nessun sidecar nuovo contiene `Mie|Atmosfera|calma`.
26. In Cerca e nella passata, un clic su una foto la seleziona e non aggiunge righe al registro; selezionate 3 foto e premuto S, il registro ha 3 sì in più. Lo stesso con D (dubbio) e N (no). Con il cursore nel campo di ricerca, S scrive una «s» e non risponde (D167).
27. Cercata «calma» in Cerca, il sì a una foto sotto «Forse» la porta fra le confermate senza aprire una passata; riaperta l'app è ancora lì (D166).
28. Con almeno 5 proposte, il sì a una di loro non sposta le altre; giudicate tutte, o premuto «Aggiorna proposte», ne arrivano di nuove (D171).
29. Cercato un tema, «Passata…» lavora sulle foto trovate e «Fine passata» riporta agli stessi risultati (D171).

### v0.2: il portatile e ciò che lavora da solo
Importazione dal portatile sul disco portatile (D90), disco portatile allineato all'archivio (N58), sincronizzazione ad app chiusa (D89, N49, N50), Foto di altri con la scadenza, il telefono. Criteri da scrivere a fine v0.1.

### Dopo la v0.1
La schermata «**Parole mie**» (D172): le parole divise per gruppo, i sì nel tempo, le risposte cambiate, il ripasso; con D127 la quota di foto poi pubblicate.

Le funzioni pesanti valutate il 21/12 restano tutte dopo la v0.1 (D159). Fra queste la **Tavola della raccolta** (D160): due viste, Griglia e Tavola; sulla tavola le foto si spostano, si ingrandiscono, si mettono sopra o sotto, si bloccano, F inquadra tutto; la posizione di ogni foto si scrive nel suo sidecar in un campo `archivista:`, come `Serie|nome` (D103); niente testi liberi.

Il «**Quoziente Archivista**» (D175-D177): nel pannello della foto, voci separate e col nome del modello, senza totale né media; i modelli possono guardare tutto l'archivio (D180). Le stesse voci servono a **ordinare** le foto (D178), poi a proporre **abbinamenti** per una raccolta (D179).

### v0.3: la pubblicazione
Inglese completo, ricerca sui marchi per il nome (D98; nome e repository pubblico già fatti, D117), firma e notarizzazione, installazione su un computer pulito per ognuno dei tre sistemi. Distribuzione: Release su GitHub con gli installatori creati dal workflow, dalla v0.0.1 (D122, supera D56 e D64); restano da decidere firma e notarizzazione (Aperta 12).

## 10. Aperte

Le decisioni prese stanno nella tabella Decisioni di `docs/INTENZIONI.md`; il testo intero delle aperte nella sua sezione «Aperte». Restano aperte:
- Aperta 12: firma e notarizzazione delle versioni (la distribuzione la decide D122).
- Aperta 13: analisi prima o dopo il riordino, telefono (sviluppo e diluizione nel sidecar: chiusi da D145); il riconoscimento in locale ha la via in D109, con la prova del criterio 13 da rifare.
- Aperta 14: Qwen al momento della ricerca, dopo la v0.1 (D109).
- Aperta 16: parole mie tolte in un altro programma (D151).
