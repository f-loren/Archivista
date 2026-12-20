# FotoTag: intenzioni e decisioni

Ricostruito a ritroso il 31/10/2026 (percorso C di `analisi-intenzioni`) da chat e thread del progetto, note in `../note/`, piano del progetto, memoria e codice al commit `7c31111` (build 88). Ogni decisione ha la sua fonte. In tabella sta solo ciò che l'autore ha scritto, scelto su una scheda o approvato: il resto è in «Aperte». La specifica è in [SPEC.md](SPEC.md).

## Idea di partenza

Le parole dell'autore, riordinate:

> Sono un fotografo analogico, le mie scansioni le ho organizzate per date nel mio pc. I file non hanno tag contestuali per poter fare una ricerca semantica. Vorrei creare una App che riconosca il contenuto delle immagini e scriva i corretti tag.

> Una app che ricerchi e che mi dia anche una preview del file ricercato, ovviamente bisognerà procedere ad un coding snello in funzione delle performance.

> Vorrei che si espandesse successivamente anche alle mie fotografie (editate) digitali, magari anche con un tag (analogica, digitale etc). [...] Anche da dare ad altri fotografi.

> Vorrei che questa app sia generica e non legata alle mie caratteristiche uniche e personali.

In una frase: un fotografo con migliaia di foto su disco oggi non le ritrova per contenuto, perché i file non hanno tag; Archivista dà un posto alle foto quando arrivano dalla scheda (Importa) e gliele fa ritrovare a parole (Cerca), riconoscendone il contenuto sul suo computer e scrivendo le parole nei sidecar.

Il registro del gusto (D123-D128) nasce da una discussione pubblica sul tagging manuale dei riferimenti: l'AI descrive il contenuto ma non sa perché una foto piace; il gusto cambia nel tempo; conviene misurare lo scarto fra ciò che piace e ciò che si usa nel proprio lavoro.

## Destinazione

La destinazione è la **v0.1 della SPEC** (`docs/SPEC.md` §9): il filo completo sul computer principale, su Mac, Windows e Linux (D106). Le versioni escono come Release su GitHub (D117, D122); la v0.0.1 è la prova di fattibilità della tappa 0. Poi la v0.2 (portatile e sincronizzazione) e la v0.3 (pubblicazione). La destinazione di FotoTag (beta v0.2, D42) vale per FotoTagMac.

## Decisioni

Le decisioni D1-D96, dell'epoca FotoTag, sono in `docs/archivio/decisioni-fototag.md`, con gli stessi numeri. Qui da D97 in poi.

| n | data | tema | decisione | nota |
|---|---|---|---|---|
| 97 | 2026-12-08 | Perimetro | FotoOrdina e FotoTag diventano un'app sola. Il codice nasce qui, in FotoTagMac; il motore di copia di FotoOrdina (FotoOrdinaCore) entra come modulo. N45-N59 di FotoOrdina valgono per la parte Importa. | U10, card 8/12. Thread «Unire FotoOrdina e FotoTag», `docs/PERCORSO.md`. Supera D57 e D75 nella parte «le due app non si fondono» · Superata in parte da 107 e 110 (9/12): il codice nasce in Rust nel repository Archivista, non in FotoTagMac |
| 98 | 2026-12-08 | Nome | L'app unita si chiama Archivista; il repository si rinomina. | U11, card 8/12. Thread «Unire FotoOrdina e FotoTag», `docs/PERCORSO.md`. Primo controllo: nessuna app con questo nome; simili Archivist (documenti) e Archyv (archivio foto per Mac). Ricerca sui marchi prima di pubblicare |
| 99 | 2026-12-08 | Sidecar | Riconoscimento e correzioni si scrivono da soli nel sidecar `.xmp` accanto alla foto, per tutti, senza impostazione e senza via; la foto non si tocca mai. Scrivere dentro JPG, TIFF e HEIC resta un comando esplicito («Scrivi nei file»). | Card dell'autore 8/12, thread «Scrivere la SPEC di Archivista»; `docs/SPEC.md` §6. Supera D4 per i sidecar, precisa D83 |
| 100 | 2026-12-08 | Riconoscimento | Il riconoscimento automatico usa specialisti (Vision di macOS e SigLIP 2) e un interprete nostro che traduce i loro segnali in parole del dizionario (D101). Un modello che scrive (oggi Qwen3.5 2B) lavora solo a richiesta («Tag dettagliati…»), sulle foto scelte e solo fra le parole candidate di SigLIP. Prima del codice, prova su 200 foto dell'autore contro Qwen3.5 2B, VisionPsy2-850M e MiniCPM-V 4.6. I modelli che l'app scarica hanno licenza Apache 2.0, MIT o BSD. Requisito: macOS 15 o successivo, al posto di macOS 14. | Card dell'autore 8/12 (specialisti più interprete; macOS 15), ricerche e anteprima nel cloud dell'8/12 (rapporto nei file del progetto, `app-foto-unita/prova-modelli-cloud/`); SPEC approvata il 9/12, `docs/SPEC.md` §6. Precisa D13 e D82, risponde in parte all'Aperta 13 · Superata in parte da D105 (9/12): SigLIP a 384 px, lista del modello che scrive · Superata da 109 nella parte Vision (9/12): Vision c'è solo su Apple |
| 101 | 2026-12-08 | Dizionario | Un dizionario univoco: una parola per concetto, in italiano e in inglese, con sinonimi, famiglia su quanti livelli servono e regole per tipo di segnale. È l'unica fonte delle parole che Archivista scrive nei sidecar; sta in un file JSON fuori dal codice Swift, condiviso con «Archivista server». Parole di partenza dalle classi di Vision, tradotte e accorpate, più le parole fotografiche che Vision non ha. Nel sidecar la parola va nella lingua dei tag scelta. | L'autore 8/12 («dizionario univoco») e card dell'8/12 (parole da Vision, famiglie, lingua); `docs/SPEC.md` §6 bis. Supera D76, assorbe D78 |
| 102 | 2026-12-08 | Perimetro | Di FotoTag resta solo ciò che serve al filo: escono l'albero delle cartelle, la revisione (Analizza, Rivedi, Conferma tag) e Stato nell'interfaccia; Serie diventa la Raccolta; restano Scrivi nei file a menu, Trova simili, Profili, collegamento JPG e RAW, foto grande. | Card dell'autore 8/12 «Solo ciò che serve al filo»; mockup (documento non pubblico); tabella in `docs/SPEC.md` §8. Supera D28 e D34 per la revisione, D71-D73 e D77 per Serie e Stato nell'interfaccia |
| 103 | 2026-12-08 | Raccolte | Una raccolta si scrive da sola nel sidecar di ogni sua foto come `Serie\|nome` in `lr:hierarchicalSubject`; rinominarla aggiorna i sidecar; le serie esistenti diventano raccolte. | Card dell'autore 8/12; `docs/SPEC.md` §5 e §8. Precisa D85 e D86 |
| 104 | 2026-12-09 | Importazione | All'importazione l'utente può lasciare fuori delle foto: in Dividi, sulle miniature selezionate, «Non importare». Le foto non importate restano solo sulla scheda, che non cambia. | L'autore 9/12 nella chat del progetto («si» alla proposta di un «Non importare» sulle miniature selezionate); `docs/SPEC.md` §4.3. Proposta nella SPEC: importando di nuovo la stessa scheda restano fuori finché non si sceglie «Importa lo stesso» |
| 105 | 2026-12-09 | Riconoscimento | Di serie il riconoscimento usa Vision più SigLIP 2 base a 384 px invece che a 224 (il 512, provato, va peggio). Il modello che scrive (Qwen3.5 2B) resta a richiesta («Tag dettagliati…») e riceve sempre le voci generali del dizionario, più le 10 candidate di SigLIP 384 con le loro famiglie e le voci fisse accese (persona da volti e sagome, bianco e nero dalla saturazione). Voci generali *(proposta)*: quelle con almeno 5 voci sotto di sé nel dizionario (79 su 1.324, per esempio natura, pianta, albero, fiore, cibo, interno, veicolo, auto). Prova D100 sulle 200 foto casuali: Vision + SigLIP 384 F1 0,913 a 0,28 s a foto; Qwen sulle sole 10 parole della prova 0,956 a 1,55 s; Qwen con le sole candidate di SigLIP 0,80; Qwen con voci generali e candidate 0,81 a 2,25 s, perché accende parole generali di troppo (giuste fra le messe 0,78) e le risposte lunghe si tagliano, quindi lista e richiesta vanno rifinite prima del codice. | Card dell'autore 9/12 «Specialisti, Qwen su parole generali»; prova D100, `AppFotoTag/prova-D100/rapporto.md`. Supera in parte D100 · Superata da 109 nella parte Vision (9/12) |
| 106 | 2026-12-09 | Piattaforme | Archivista gira su Mac, Windows e Linux, con la stessa interfaccia dappertutto; niente telefoni. Motivo: arrivare ai fotografi che usano Windows. | L'autore 9/12 (risposte 1b, 2a). Piano: `AppFotoTag/note/2026-12-09_piano_rust.md`. Toglie «altri sistemi operativi» da Fuori perimetro (SPEC §1); supera il requisito «Mac con chip Apple e macOS 15» |
| 107 | 2026-12-09 | Linguaggio | Il codice è in Rust. Il codice Swift di FotoTag e FotoOrdina resta come riferimento: i suoi test dicono come si devono comportare le parti. | L'autore 9/12 (risposta 3). Supera D13 (SwiftUI + MLX) e D97 nella parte «il codice nasce in FotoTagMac» · 14/12/2026: FotoOrdina cancellata, il suo codice non c'è più; come riferimento resta FotoTag, per Importa la SPEC |
| 108 | 2026-12-09 | Interfaccia | Tauri 2: la parte che lavora in Rust e le schermate in HTML (i mockup sono già HTML). Approvata con la prova di fattibilità (tappa 0): se la prova non regge, si torna all'alternativa, interfaccia tutta in Rust (Slint o iced). | L'autore 9/12: «ok alla prova di fattibilità con Tauri». Esito della prova: `docs/tappa0-rapporto.md` |
| 109 | 2026-12-09 | Riconoscimento | Niente Vision (c'è solo su Apple). Di serie: SigLIP 2 base a 384 px, Places365 per «interno», un rilevatore di oggetti per «albero» e «fiore», YuNet per i volti (MIT), D-FINE crowd per le persone (Apache), bianco e nero dalla saturazione; tutti in ONNX, l'interprete li traduce in parole del dizionario. Qwen3.5 fuori dalla v0.1 (resta l'Aperta 14). Prima del codice: prova sulle 200 foto senza Vision (criterio 13). | Piano del 9/12. Supera D100 e D105 nella parte Vision; sposta «Tag dettagliati…» dopo la v0.1 |
| 110 | 2026-12-09 | Repository | Repository nuovo «Archivista» (`AppFotoTag/Archivista`), per ora solo git locale; FotoTagMac resta com'è e usabile sul Mac mini finché Archivista non lo sostituisce. | L'autore 9/12: «repository nuovo». Precisa D98 (nome e repository) |
| 111 | 2026-12-09 | Licenze dei modelli | L'app non contiene modelli, li scarica al primo avvio mostrando nome e licenza di ognuno. Ammessi Apache, MIT, BSD e anche AGPL/GPL (compatibili con un'app GPL 3.0 aperta, es. YOLO-OIV7); i modelli con licenza non commerciale (es. SegFormer) si possono scaricare con l'avviso «solo per ricerca». | L'autore 9/12: «facciamo scaricare all'utente in app i modelli», «va messo un semplice disclaimer for research purpose only». Precisa la regola delle licenze in SPEC §6 |
| 112 | 2026-12-12 | Parole mie | Archivista impara con l'uso il gusto dell'utente con una **passata guidata**: l'utente sceglie una cartella o una raccolta e fino a 7 parole sue, poi lavora una parola alla volta su una griglia; dopo i primi esempi l'app propone le foto che somigliano a quelle già segnate. L'app ricorda quali parole sono già passate su quale cartella. | L'autore 12/12, risposta 1a, thread «Far imparare ad Archivista il gusto dell'utente». Spunto: post sul tagging per passate di circa 7 parole (screenshot nella libreria del progetto). Allarga D83 (non solo correzioni) e D102 (una revisione, ma scelta dall'utente). SPEC §4.12 |
| 113 | 2026-12-12 | Parole mie | L'app propone e basta: nel sidecar va solo ciò che l'utente conferma. Nessuna parola sua si scrive da sola, a nessuna soglia. | L'autore 12/12, risposta 2a. Eccezione voluta a D82 (riconoscimento automatico) per le sole parole dell'utente |
| 114 | 2026-12-12 | Versioni | Le parole mie e la passata entrano nella v0.1. | L'autore 12/12, risposta 3b (contro il consiglio di farla nella v0.2). Allarga la v0.1 approvata il 9/12 (SPEC §9) |
| 115 | 2026-12-12 | Parole mie | Approvate le proposte di Aperta 15: ramo `Mie|parola` nel sidecar (nome cambiabile), proposte da 3 sì, ordine per somiglianza alle foto col sì meno quelle col no, in Cerca il divisorio «Forse». | L'autore 12/12: «ok procedi». Chiude Aperta 15 tranne la prova (D116) |
| 116 | 2026-12-12 | Parole mie | Niente prova separata prima del codice: si costruisce subito la passata e la si prova usandola sulle foto dell'autore. L'app conta da sola quante proposte ricevono il sì e lo scrive nel registro (criterio 23). | L'autore 12/12: «la prova la facciamo già con l'app pronta dentro le mie foto, ovvero iniziamo a lavorare». Cambia il criterio 23 della SPEC |
| 117 | 2026-12-13 | Repository | Archivista è pubblico su GitHub (`f-loren/Archivista`, ramo `main`), anonimizzato: un solo commit iniziale con l'email noreply, la storia di prima resta solo in locale (ramo `master` e copia in `_archivio`). Le prove su Windows, Linux e macOS le fa GitHub Actions. | L'autore 13/12: «facciamolo pubblico (anonimizzando il codice e le informazioni)». Supera D110 per il remoto |
| 118 | 2026-12-14 | Cerca | Una parola incompleta trova le voci che cominciano così («pesc» trova pesca) e gli accenti non contano («citta» trova città). | Risposta dell'autore 14/12 alla domanda 4 della notte del 10/12. Precisa SPEC §4.6 Per tema |
| 119 | 2026-12-14 | Formati | I file HEIC entrano nella v0.1. La libreria immagini di oggi (image) non li legge: va scelta una via. | Risposta dell'autore 14/12 alla domanda 5 della notte del 14/12. SPEC §6 |
| 120 | 2026-12-14 | Riconoscimento | Sul Mac l'interprete usa anche le regole `scena` e `oggetti` del dizionario (Places365 e rilevatore di oggetti), come sul server. | Scelta dell'autore 14/12; conferma D109, chiude il dubbio col promemoria del server |
| 121 | 2026-12-14 | Sidecar | Le parole del riconoscimento (e le parole mie) si scrivono nel sidecar sia in `dc:subject` sia in `lr:hierarchicalSubject`, così darktable le vede: darktable legge solo la gerarchia quando ci sono tutti e due (prova della tappa 0, 9/12). | «si» dell'autore 14/12, thread «Ripartire con lo sviluppo di Archivista». Precisa D99 |
| 122 | 2026-12-15 | Distribuzione | Le versioni escono come Release su GitHub, con gli installatori creati dal workflow (per il Mac un .dmg con firma ad-hoc), dalla v0.0.1. Firma e notarizzazione restano aperte (Aperta 12). | «tutte» dell'autore 15/12 alle proposte del tagliando del 14/12 (P11), dopo la v0.0.1 pubblicata il 14/12. Supera D56 e D64 («niente DMG»); `docs/SPEC.md` §9 v0.3 |
| 123 | 2026-12-20 | Registro del gusto | Ogni risposta della passata (sì, no, dubbio) si salva come evento datato (parola, foto, risposta, data) nel database dell'app e non si cancella mai. Nei file va solo il confermato. | Scelta dell'autore 20/12 (risposte sul registro del gusto); v0.1 |
| 124 | 2026-12-20 | Peso nel tempo | peso = 0,15 + 0,85 · 0,5^(età / 365), con l'età contata in giorni d'uso dell'app. Le risposte recenti pesano di più, le vecchie non scendono mai sotto il 15%. | Scelta dell'autore 20/12 (risposte sul registro del gusto); v0.1 |
| 125 | 2026-12-20 | Gruppi d'aspetto | Le parole dell'utente si raggruppano per aspetto: Composizione, Luce, Colore, Resa tecnica, Contenuto, Atmosfera (dallo schema PARA, Yang e altri, CVPR 2022). Nel file vanno come `Mie\|<Aspetto>\|<parola>`. | Scelta dell'autore 20/12 (risposte sul registro del gusto); v0.1; il ramo segue D112-D115 |
| 126 | 2026-12-20 | Tasto «Dubbio» | Nella passata c'è un terzo tasto, «Dubbio», oltre a sì e no. Il dubbio si registra ma non insegna. | Scelta dell'autore 20/12 (risposte sul registro del gusto); v0.1 |
| 127 | 2026-12-20 | Scarto fra ciò che piace e ciò che si pubblica | «Ciò che uso» = Stato «pubblicata». Lo scarto mensile si misura con la MMD² non distorta e un test di permutazione, su 3 mesi quando un mese ha meno di 15 foto. Si mostrano anche la quota di sì poi pubblicati e sei miniature. Mai la distanza fra le medie, che con pochi campioni è distorta. | Scelta dell'autore 20/12 (risposte sul registro del gusto); v0.2, vista «Come cambia il tuo gusto» |
| 128 | 2026-12-20 | Come propone | Ogni foto si confronta con ciascun sì, non con la loro media (cache alla Tip-Adapter). I no allontanano (Rocchio). Una parte delle proposte è incerta e diversa, e le foto della stessa raffica non si ripetono. Il passaggio a un classificatore lineare (LP++) oltre gli 8-10 esempi si decide dopo la prova sui dati veri. Per le parole personali senza senso descrittivo («mio stile») il testo della parola non conta. | Scelta dell'autore 20/12 (risposte sul registro del gusto); *Proposta, da confermare con la prova D116* |
| 129 | 2026-12-20 | Cerca per prefisso: regole | (1) Il completamento per prefisso parte solo se la parola scritta non è già una voce del dizionario. (2) Servono almeno 3 lettere. (3) Il prefisso vale per qualsiasi parola della voce, non solo per la prima: «pesc» trova anche «barca da pesca». (4) Gli articoli con l'apostrofo (all', dell', nell'…) si ignorano. (5) Gli accenti si tolgono solo sulle lettere latine: «citta» trova «città». | Scelta dell'autore 20/12; precisa D118. Codice in `prova/tappa0/nucleo/src/dizionario.rs` |
| 130 | 2026-12-20 | Cartelle del modello Generico | Il modello Generico mette ogni blocco in `{Personale|Lavoro}/{Pellicola|Digitale}/{anno}/{mese}/{AAAA-MM-GG nome}/`, come dice il criterio 5. | L'autore 20/12 nel thread di Importa («questo», sul percorso del criterio 5). Supera la riga del Generico in SPEC §5 (`{anno}/{AAAA-MM-GG nome}/`). Lettura di Claude per i casi che il criterio non dice: digitale in `Digitale/`, lavoro in `Lavoro/` con mese e giorno come gli altri |

## Aperte

Proposte fatte al posto dell'autore, da confermare o da decidere.

1. Chiusa da D42.
2. Chiusa da D43 per la beta. Dopo la beta resta da decidere, perché tira contro la regola 38.
3. Chiusa da D54.
4. Chiusa da D63 e D66. Testo di partenza: **RAW senza JPG.** Sono circa 13.500 file nell'archivio dell'autore. Opzioni: restano solo da vedere nella beta (proposta); si analizzano dall'anteprima incorporata e i tag vanno nel `.xmp`.
5. **Primo avvio.** Archivista scarica i modelli al primo avvio (D111): va provato su un computer pulito per ognuno dei tre sistemi, anche senza rete o con il download interrotto. Da FotoTag: una vecchia versione «non scaricava il modello», causa mai accertata.
6. Chiusa da D65. Testo di partenza: **Ricerca senza il modello grande.** La revisione critica propone di indicizzare subito con SigLIP e taggare dopo. Non è mai stata decisa. La ricerca funziona già senza tag. Dal 31/10 calcola gli embedding delle foto sul Mac e, per quelle in cloud, solo dall'anteprima salvata, senza scaricare: una foto in cloud mai analizzata non si trova finché non la si analizza (proposta fatta correggendo il bug, da confermare). Va deciso anche quando calcolarli su decine di migliaia di foto.
7. Chiusa da D58 (GPL 3.0).
8. **Foto su un disco in cloud** (iCloud, OneDrive e simili, scaricate a richiesta). Per riconoscerle vanno lette, quindi scaricate; il sidecar si scrive accanto senza toccare la foto (D99). Resta da scegliere se e quando liberare lo spazio delle foto scaricate per l'analisi, e cosa fare con una foto che arriva dopo il tempo d'attesa. Per FotoTag, la scrittura dentro i file è chiusa da D62.
9. **Regole implicite nel codice di FotoTag**, da confermare o lasciare quando si scrivono le parti in Rust (D107):
   - i tag dei RAW collegati finiscono nel sidecar solo se il collegamento è «sicuro» o scelto a mano;
   - una didascalia diversa già nel file non viene sovrascritta: confermata da D59, che toglie i segnaposto della fotocamera;
   - chiusa da D61 (5 giorni, disattivabile): la copia di sicurezza è accesa di base, tiene il percorso intero del file e cresce in Application Support senza limite né pulizia;
   - le foto in errore si rianalizzano insieme a quelle nuove;
   - «Rianalizza» tiene i tag aggiunti a mano e chiede una proposta diversa;
   - un RAW con un JPG dello stesso nome nella stessa cartella conta come una sola foto.
10. **Soglia della ricerca** (vale anche per Archivista, `docs/SPEC.md` §4.6). Dal 4/11 una foto esce se SigLIP le dà almeno l'1% (il prototipo usava il 2%) o se ha metà delle parole cercate fra tag e didascalia. Prova: con «ritratto» tre ritratti evidenti avevano 10%, 1,25% e 1,22%, e il 2% ne trovava uno. Più risultati deboli in fondo all'elenco: da rivedere sull'archivio vero.

11. **Serie e Stato, domande aperte dell'8/11** (fonte di D71): stelle XMP come primo giro di scelta; didascalia proposta dal modello o solo dai metadati; serie nuove dai raggruppamenti SigLIP; account Instagram personale o professionale.

12. **Pubblicazione e licenza (8/12).** La licenza GPL 3.0 (D58) e il Mac App Store di solito non vanno d'accordo: la strada probabile è un download dal sito o da GitHub, firmato e notarizzato. Da decidere prima della distribuzione pubblica.
13. **Aperte del percorso di Archivista** (righe «aperto» di `docs/PERCORSO.md`): dove scrivere sviluppo e diluizione nel sidecar; quale riconoscimento in locale basta per «natura» o «persone»; se l'analisi dell'archivio parte prima o dopo il riordino; come arrivano le foto al telefono. Il riconoscimento in locale ha la via in D109 (supera la risposta di D100); la prova senza Vision del criterio 13 è da rifare.
14. **Qwen al momento della ricerca (9/12).** Cercando una parola, gli specialisti propongono le foto e Qwen3.5 2B controlla solo quelle, per quella parola. Nella prova D100 Qwen su poche parole precise fa F1 0,956; con liste lunghe 0,81; come conferma degli specialisti 0,906 (`AppFotoTag/prova-D100/rapporto.md`).
15. Chiusa da D115 e D116. Testo di partenza: **Parole mie, proposte del 12/12 da confermare** (SPEC §4.12): ramo `Mie|parola` nel sidecar; le proposte partono da 3 foto confermate; ordine per somiglianza alle foto col sì meno quelle col no; in Cerca una parola mia mostra sotto un divisorio «Forse» le foto proposte, con sì e no; prova sul suo archivio prima del codice (3 parole, 10 esempi ciascuna, almeno 10 sì sulle prime 20 proposte).

## Nebbia

- Integrazione con DigitalDarkroom: app separata che scrive XMP, oppure motore chiamato dalla Suite. Dipende dalla licenza e da cosa quella app leggerà.
- Dopo la v0.1, per «Tag dettagliati…» (D109): modelli diversi da Qwen, compresa la prova di Gemma 3 4B e l'uso di Ollama o LM Studio già installati.
- Chiusa da D99: tag scritti solo come sidecar anche per i JPG, per chi non vuole che l'app li tocchi.
- Sandbox del Mac: se arriverà (il Mac App Store è fuori perimetro), il modello degli accessi va rivisto.
- Isolare l'analisi in un processo separato, per contenere gli errori della GPU (vale anche con ONNX Runtime).
- Se le impronte di SigLIP colgono anche le sensazioni («calma», «equilibrio») e lo stile, o solo il contenuto: lo dice la prova di Aperta 15.
- Con quante risposte il peso dei recenti (D124) smette di essere rumore.
- Cosa succede ai tag se un file taggato viene poi riesportato da un altro programma: verificato solo che Photomator non li mostra nel pannello Info.

## Fuori perimetro

- Cloud per l'analisi: le foto non escono dal computer (D2).
- Mac App Store.
- Telefoni (D106).
- Fino alla v0.2 compresa: Sfoglia, firma e notarizzazione, aggiornamenti automatici (le versioni di prova escono già su GitHub, D122).
- Spostare o rinominare file nel Finder dopo l'importazione (D45), compreso riorganizzare l'archivio esistente di un utente.
- Il riordino in ogni forma, anche come modalità dell'app (D55).
- Instagram e Cloudflare: il caricamento è uno script nel repo del sito (D74).
- Ritocco delle immagini e calendario editoriale.
- Addestrare o riaddestrare modelli per il gusto: si usano solo le impronte esistenti (D128).
- Gusto mandato in cloud o condiviso fra utenti: il registro del gusto resta sul computer (D123).
