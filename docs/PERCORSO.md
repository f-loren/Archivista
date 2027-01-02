# Archivista

> **Superato in gran parte (2/1/2027).** L'esperienza è stata ripensata (D182–D281, in particolare D228): i passi qui sotto descrivono l'app Rust, ferma. Fa fede la tabella «Decisioni» di [INTENZIONI](INTENZIONI.md).

> Dare un posto alle foto quando arrivano e ritrovarle quando servono, da una finestra sola.

Un'app per fotografi, digitale e pellicola, da pubblicare: nasce dall'unione di FotoOrdina e FotoTag, col codice di FotoTag come base. Due momenti: Importa (scheda, divisione in rullini o sessioni, nome, lavoro o personale, copia) e Cerca (per tema o per sessione, raccolte). All'apertura scegli tu quale; quello che lavora da solo (sincronizzazione col disco portatile, analisi dell'archivio, foto di altri) si vede solo come una riga, e si apre a richiesta. Il caso di partenza è l'autore: le righe «dici» sono sue. Unisce i percorsi approvati l'8/12/2026 di FotoOrdina (N45-N59) e FotoTag (T1-T6). Decisioni U1-U9 prese dall'autore l'8/12; il nome è stato scelto lo stesso giorno.

## Passi

### Apri l'app
- posto: Mac principale o portatile
- fa: Una finestra con due sole scelte, Importa e Cerca. Se c'è una scheda collegata, sotto Importa leggi quante foto ha. Sotto, una riga per ciò che è successo da solo: foto sincronizzate, foto di altri da eliminare, analisi dell'archivio.
- dici: decidere io
- dici: dove metto le foto sul pc?
- vincolo: Più immediata del Finder, o non si usa
- vincolo: Mai mostrare tutto insieme: il filo, il resto a richiesta
- vincolo: Parole che capisce qualsiasi fotografo, niente nomi di casa
- schermata: Inizio
- decisioni: U1, U2, U5, U7, U8, U9

### Importa o Cerca?
- tipo: domanda
- posto: Mac principale o portatile
- fa: Scegli tu, anche con la scheda dentro. Da qualsiasi passo torni qui con «Inizio».
- dici: ovvero? scelgo come prima schermata?
- schermata: Inizio
- decisioni: U1, U6

### Scansioni o digitali?
- tipo: domanda
- posto: Mac principale o portatile
- fa: Una domanda sola per scheda: le scansioni di pellicola fatte con la fotocamera sono file RAW come gli altri, e dai file non si capisce.
- dici: Scansioni analogica o Digitali?
- schermata: Scheda inserita
- decisioni: N54

### Dividi in rullini o sessioni
- posto: Mac principale o portatile
- fa: L'app propone dove finisce un rullino o una sessione: pause fra gli scatti (10 minuti per i rullini, 3 ore per il digitale), scatti vuoti, giorni diversi. Tu sposti i tagli sulle miniature.
- dici: i fotogrammi sono tutti di seguito
- vincolo: Più immediata del Finder, o non si usa
- dietro: Calcola le pause fra gli scatti
- schermata: Dividi
- decisioni: N53, N55

### Nome e dettagli
- posto: Mac principale o portatile
- fa: Nome facoltativo: senza nome va col solo giorno. Per i rullini pellicola, ISO, sviluppo e diluizione, facoltativi e con l'ultimo valore già scritto.
- dici: sono cosciente di quello che c'è sulla pellicola
- dietro: Ricorda gli ultimi valori del rullino
- schermata: Dettagli
- decisioni: N53, N54, D145

### Tue o di altri?
- tipo: domanda
- posto: Mac principale o portatile
- fa: Le scansioni fatte per altri non entrano mai nell'archivio.
- dici: non sono fotografie mie
- schermata: Dettagli
- decisioni: N47

### Foto di altri
- posto: Mac principale o portatile
- ramo: se di altri
- fa: Una cartella a parte con la data dopo cui si possono eliminare. All'apertura una riga dice che cosa è in scadenza; eliminare resta una tua scelta.
- dici: dopo 3 giorni io elimino tutto
- vincolo: Nessun file si cancella dall'app
- dietro: Conta i giorni alla scadenza
- schermata: Foto di altri
- decisioni: N47, U5

### Lavoro o personale?
- tipo: domanda
- posto: Mac principale o portatile
- fa: Per un lavoro basta il cliente; consegna e documenti arrivano dopo. Un rullino va intero in un posto, e solo se serve se ne stacca una parte.
- dici: Se lavoro che progetto?
- schermata: Dettagli
- decisioni: N55, N59

### Copia e verifica
- posto: Mac principale o portatile
- fa: Dal Mac principale copia nell'archivio e nella copia di sicurezza insieme, e sul disco portatile se è collegato. Dal portatile, in viaggio, copia sul disco portatile con le stesse cartelle; a casa ci pensa la sincronizzazione. Ogni copia si verifica.
- dici: devo ricopiare sia RAW che JPEG su B-Station
- vincolo: Tre posti: il Mac, l'archivio con la sua copia di sicurezza, il disco portatile
- vincolo: Niente cloud, niente chiavi API
- dietro: Copia su ogni disco visibile e confronta
- schermata: Copia
- decisioni: N48, N57, U3, U4

### Cartelle pronte
- posto: Archivio = copia di sicurezza
- fa: Il rullino o la sessione è al suo posto con i nomi originali dei file, e accanto ci sono già «conversione» o «sviluppate» vuote dove esportare.
- dici: posso scegliere la cartella
- vincolo: Le foto non si rinominano: i sidecar restano accanto con lo stesso nome
- vincolo: Meno cartelle possibile
- dietro: Crea conversione e sviluppate vuote
- schermata: Copia
- decisioni: N45, N46, N56

### Riconoscimento
- posto: Mac principale
- fa: Appena ci sono sviluppate nuove, l'app riconosce da sola bianco e nero, paesaggio o persone. Nome, data, lavoro o personale e pellicola li sa già dall'importazione, senza chiederli di nuovo.
- dici: troppo lavoro da fare come tempi
- vincolo: Nessun tag da mettere a mano
- vincolo: Tutto in locale sul Mac, niente cloud
- dietro: Riconosce colore e soggetto; legge nome e dati del rullino
- decisioni: T1, T2, D109

### Analisi dell'archivio
- posto: Mac principale
- ramo: una volta sola
- fa: Lo stesso riconoscimento passa su tutto l'archivio già ordinato, di notte, senza toccare i file. Le sessioni vecchie prendono il nome dalla loro cartella. All'apertura una riga dice a che punto è.
- dici: disordine nelle cartelle che stiamo adesso risolvendo
- vincolo: Le foto non si rinominano: i sidecar restano accanto con lo stesso nome
- dietro: Lavora in coda e riprende da dove si era fermato
- schermata: Analisi dell'archivio
- decisioni: T1, U5
- aperto: Parte solo dopo il riordino dell'archivio, o anche prima sulle cartelle già a posto

### Disco portatile
- posto: Portatile e disco
- fa: Sempre tutte le sviluppate, con le stesse cartelle dell'archivio; i raw solo dei lavori in corso.
- dici: per costruire fotolibri oppure post su Instagram
- vincolo: Tre posti: il Mac, l'archivio con la sua copia di sicurezza, il disco portatile
- dietro: Tiene il disco allineato all'archivio
- decisioni: N58

### Modifichi ed esporti
- posto: Portatile e disco
- fa: Lavori offline dal disco. Le esportazioni vanno nella cartella del rullino o della sessione, non sul desktop.
- dici: la connessione non è sufficiente
- decisioni: N56

### Sincronizza
- posto: Portatile e disco
- fa: Quando il portatile o il disco vedono l'archivio, il nuovo ci arriva da solo, anche ad app chiusa: esportazioni comprese, «.nef.jpg» corretto, niente cancellato o sovrascritto. Alla prossima apertura una riga dice che cosa è stato sincronizzato.
- dici: se mi ricordo
- vincolo: Le foto non si rinominano: i sidecar restano accanto con lo stesso nome
- vincolo: Nessun file si cancella dall'app
- dietro: Vede l'archivio e ci copia il nuovo
- schermata: Sincronizzazione
- decisioni: N49, N50, U2

### Tema o sessione?
- tipo: domanda
- posto: Mac principale o portatile
- fa: Due ricerche diverse. Per tema scrivi due parole («bianco e nero natura») e cerchi in tutto l'archivio. Per sessione scrivi quello che ricordi («Circolo») e trovi rullini e sessioni col loro nome e mese, senza aprire cartelle.
- dici: mi oriento a naso e ci vuole molto tempo
- dici: ricordare cosa avevo inteso all'epoca come titolo della cartella
- vincolo: Più immediata del Finder, o non si usa
- vincolo: Sul portatile basta il disco portatile: lì ci sono tutte le sviluppate
- schermata: Cerca
- decisioni: T3

### Tutto quello che c'è
- posto: Mac principale o portatile
- fa: L'app mostra tutte le foto che corrispondono, raggruppate per rullino o sessione, e dice quante sono. Sai di averle viste tutte, invece di accontentarti.
- dici: probabilmente non ho trovato tutto quello che avrei potuto
- dietro: Cerca fra riconoscimento, nomi e date
- schermata: Risultati

### Correggi
- posto: Mac principale o portatile
- fa: Se una foto è riconosciuta male la togli dal tema con un tocco. La correzione resta e vale per le ricerche dopo.
- dici: sì mi fiderei
- vincolo: Le foto non si rinominano: i sidecar restano accanto con lo stesso nome
- dietro: Scrive la correzione nel sidecar accanto alla foto
- schermata: Risultati
- decisioni: T2

### Passata delle parole mie
- posto: Mac principale o portatile
- ramo: quando vuoi
- fa: Dalle foto trovate, da una cartella o da una raccolta scegli fino a 7 parole tue, poi lavori una parola alla volta sulla stessa griglia di Cerca: il clic seleziona, i pulsanti o i tasti S, D, N rispondono sì, dubbio o no. Le stesse risposte si danno anche mentre cerchi. Dopo i primi sì l'app propone le foto che somigliano; nel sidecar va solo ciò che confermi.
- dietro: Ricorda le risposte e quali parole sono già passate su quale cartella
- schermata: Passata
- decisioni: D112, D113, D123, D126, D166, D167, D171

### Raccolta
- posto: Mac principale o portatile
- fa: Le foto scelte vanno in una raccolta con un nome. Niente copie sul desktop: la raccolta punta alle foto dove sono.
- dici: copiare il singolo file che mi serviva sul desktop
- vincolo: Meno cartelle possibile
- vincolo: Nessun file si cancella dall'app
- schermata: Raccolta
- decisioni: T4

### Zip o telefono?
- tipo: domanda
- posto: Mac principale o portatile
- fa: Dalla raccolta, uno zip pronto da mandare per mail o WhatsApp, oppure le foto sul telefono per modificarle per Instagram.
- dici: o le invio via mail/whatsapp zippate oppure le edito con il cellulare
- schermata: Raccolta
- decisioni: T5
- aperto: Come arrivano sul telefono: AirDrop, cartella condivisa o altro

### Ritrovi la raccolta
- posto: Mac principale o portatile
- fa: Mesi dopo la raccolta è ancora lì. La riapri, la allarghi con le foto nuove che corrispondono, o la rifai partendo da quella.
- dici: sono ripartito da zero anche perché poi avevo eliminato quella selezione
- schermata: Raccolta
- decisioni: T4, T6

## Schermate

### Inizio
- descrizione: Due scelte, Importa e Cerca; sotto Importa la scheda se c'è; sotto, una riga per ciò che ha lavorato da solo.
- titolo: Che cosa vuoi fare?
- testo: Scheda collegata: NIKON D750 · 23 foto · dal 14 al 16 nov 2025
- pulsanti: →*Importa | Cerca
- avviso: 24 foto sincronizzate con l'archivio. | Vedi
- avviso: 2 rullini di altri si possono eliminare da domani. | Vedi

### Scheda inserita
- descrizione: Le miniature della scheda appena collegata e una domanda: scansioni o digitali.
- titolo: Scheda inserita
- testo: NIKON D750 · 23 foto · dal 14 al 16 nov 2025
- scelta: Scansioni di pellicola | Foto digitali
- griglia: Sulla scheda (14–16 nov 2025): 23 colore
- pulsanti: →Avanti

### Dividi
- descrizione: Tutte le miniature in fila con i tagli proposti; un clic fra due foto sposta un taglio.
- titolo: Divise in {blocchi} sessioni
- testo: Taglio dove fra due scatti passano più di 3 ore. Fai clic fra due foto per mettere o togliere un taglio.
- striscia: 9 | 8 | 6

### Dettagli
- descrizione: Nome facoltativo, tue o di altri, lavoro e cliente o personale; per i rullini pellicola, ISO, sviluppo.
- titolo: Sessione 1 di {blocchi}
- testo: Tutto facoltativo: senza nome resta il solo giorno.
- campo: Nome = Casentino, nebbia
- scelta: Di chi = Mie | Di altri
- scelta: Che cosa = Personale | Lavoro
- campo: Cliente =
- pulsanti: Sessione dopo | →*Copia

### Copia
- descrizione: Avanzamento su ogni disco e verifica, poi le cartelle pronte e il passaggio a Cerca.
- titolo: Copia e verifica
- avanzamento: Archivio: 100 | Copia di sicurezza: 72 | Disco portatile: 72
- elenco: Cartelle pronte: Casentino, nebbia (raw, sviluppate) | Firenze di notte (raw, sviluppate) | 16 nov 2025 (raw, sviluppate)
- pulsanti: Mostra nel Finder | →*Cerca fra le foto importate

### Foto di altri
- descrizione: Le scansioni fatte per altri, con i giorni che mancano a quando si possono eliminare.

### Analisi dell'archivio
- descrizione: Quante foto dell'archivio sono già state analizzate e quante mancano.
- titolo: Analisi dell'archivio
- testo: Lavora di notte e riprende da dove si era fermata. Nessun file viene toccato.
- avanzamento: Pellicola: 64 | Digitali: 38 | Lavoro: 0

### Sincronizzazione
- descrizione: Che cosa è arrivato in archivio dal portatile o dal disco portatile, esportazioni comprese, e che cosa no. Si apre dalla riga dell'Inizio.
- titolo: Sincronizzate con l'archivio
- elenco: Dal disco portatile: 24 sviluppate di Casentino, nebbia (copiate) | 3 esportazioni «.nef.jpg» diventate «.jpg» (corrette) | Firenze di notte (già in archivio)
- avviso: Niente è stato cancellato o sovrascritto.

### Cerca
- descrizione: Un campo per scrivere; sotto, a sinistra le parole mie, le ultime raccolte e le sessioni recenti, a destra le famiglie di parole (D171).
- titolo: Che cosa cerchi?
- testo: Scrivi quello che ricordi. Le foto sono già riconosciute: non servono tag.
- scelta: Per tema | Per sessione
- campo: bianco e nero natura
- elenco: Raccolte: Ritratti Circolo 2025 (18 foto)
- elenco: Sessioni e rullini recenti: Casentino, nebbia (16 nov 2025) | Circolo · Val d'Orcia (11 ott 2025) | Circolo · Firenze di notte (21 feb 2025)

### Risultati
- descrizione: Le foto trovate raggruppate per rullino o sessione, col conteggio; si tolgono quelle sbagliate e si aggiungono alla raccolta.
- titolo: {n} foto in {g} sessioni
- testo: Sono tutte quelle che corrispondono. Scelte: {scelte}.
- correggi: Non è questo
- griglia: Pratomagno (Rullino HP5 · 29 mar 2025): 6 bn
- griglia: Casentino, nebbia (Digitale · 16 nov 2025): 8 bn
- griglia: Saline (Rullino Fomapan · 2 giu 2024): 4 bn
- griglia: Circolo · Val d'Orcia (Digitale · 11 ott 2025): 5 bn

### Raccolta
- descrizione: Le foto scelte, con Zip, Al telefono e il numero di foto nuove che corrispondono.
- nome: Bianco e nero natura
- testo: {scelte} foto. La raccolta resta qui e non copia i file.
- pulsanti: Manda al telefono | *Crea zip
- avviso: 3 foto nuove corrispondono alla raccolta. | Guarda
- scelte: Torna a Risultati e scegli qualche foto.

### Passata
- descrizione: La stessa griglia di Cerca, con la parola in alto e le foto proposte per prime (D167). Mockup del 12/12, coi gesti di allora: docs/mockup/passata.html.

## Decisioni
- Le D sono nella tabella di docs/INTENZIONI.md
- N45: Nomi originali dei file, estensione compresa
- N46: Cartelle del modello d'archivio; rullini con la data della scansione
- N47: Di altri: cartella a parte con scadenza, mai in archivio
- N48: Copia insieme su tutti i dischi visibili
- N49: Sincronizzazione senza cancellare né sovrascrivere
- N50: «.nef.jpg» diventa «.jpg», solo per le esportazioni
- N53: Primo passo: miniature e tagli, nome facoltativo (la parte «si apre da sola sulla scheda» è superata da U1)
- N54: Domande: tipo, tue o di altri, lavoro, dati del rullino
- N55: Progetto per rullino o sessione, a volte diviso
- N56: Cartelle di esportazione già pronte
- N57: Dal Mac principale l'importazione copia in archivio e nella copia di sicurezza (dal portatile vedi U3)
- N58: Sul disco portatile tutte le sviluppate
- N59: Lavoro: il cliente all'importazione, il resto dopo
- T1: Riconoscimento automatico in locale, subito dopo l'importazione e una volta su tutto l'archivio
- T2: Tu correggi solo gli errori; la correzione sta nel sidecar
- T3: Due ricerche: per tema in tutto l'archivio, per sessione col nome dato all'importazione
- T4: La raccolta resta e non copia i file
- T5: Dalla raccolta: zip da mandare o foto al telefono
- T6: Una raccolta si allarga con le foto nuove che corrispondono
- U1: All'apertura scegli tu fra Importa e Cerca; se c'è una scheda, sotto Importa compare quante foto ha
- U2: La sincronizzazione parte da sola quando il portatile o il disco vedono l'archivio; all'apertura una riga dice che cosa è arrivato
- U3: In viaggio, l'importazione dal portatile copia sul disco portatile con le cartelle dell'archivio
- U4: finita la copia, un pulsante apre Cerca sulle foto appena importate
- U5: ciò che lavora da solo (sincronizzazione, analisi, foto di altri) si vede solo come una riga all'Inizio, che si apre a richiesta
- U6: da ogni passo «Inizio» riporta alla scelta; niente interruttore sempre visibile
- U7: App da pubblicare: archivio, copia di sicurezza e disco portatile si scelgono nelle impostazioni, niente nomi di casa
- U8: parole comuni nell'interfaccia (Importa, Cerca, sessione, rullino, Sincronizza, Foto di altri, Analisi dell'archivio, Raccolta)
- U9: Italiano e inglese: si disegna in italiano, i testi stanno in un catalogo di traduzioni dal primo giorno
