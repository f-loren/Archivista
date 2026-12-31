# Prova dei modelli del Quoziente Archivista

Pacchetto completo in sé: basta questa cartella per capire la prova e lanciarla, da una persona o da un agente (Codex, Claude o altro). È fuori dall'app: non tocca Archivista, il suo database né i file .xmp.

Contesto nel repository: decisioni D175-D180 e Aperta 22 in `docs/INTENZIONI.md`.

## Che cosa si cerca

Il Quoziente Archivista è un pannello con voci separate che descrivono una foto. Le voci serviranno a ordinare le foto e a proporre abbinamenti per un carosello o una mostra.

La domanda di oggi: **quale modello riconosce meglio l'emozione che una foto suscita in chi la guarda**, su scansioni di pellicola, più di metà in bianco e nero. Il metodo provato finora (SigLIP 2) convince solo su quiete, solitudine e allegria.

## Indicazioni dell'autore

- Non è un voto e non giudica: voci separate, mai un totale, spento di base.
- La pluralità conta. Dopo la prima prova: «un po' tutti i modelli hanno ragione, riconosco i diversi aspetti apprezzati. li terrei tutti». Il disaccordo fra modelli è un risultato, non un errore: non si cerca un vincitore da tenere da solo.
- Approccio possibilistico: si prova e si toglie ciò che non funziona, invece di scartare in partenza. I limiti si dicono.
- Una buona coppia di foto nasce sia dalla somiglianza sia dal contrasto. Conta molto l'emozione, poi composizione, stile, colori e contrasti.
- I modelli grandi, su un server poco potente, guardano solo le foto scelte e le raccolte; nell'app possono guardare tutto l'archivio.
- EmObserver deve ragionare prima di rispondere, anche se è più lento.
- Il giudizio su quali voci hanno senso spetta all'autore, guardando le pagine. I numeri lo aiutano.

Chi lancia la prova può ragionare con la sua testa: criticare il metodo, le frasi, le misure, proporre altri modelli o altre emozioni. Le proposte si scrivono a parte, prima si consegna la prova com'è.

## Regole da non superare

- Le foto sono copie private. Mai nel repository, in una issue, in una PR o su un servizio esterno; lo stesso vale per le pagine in `out/`, che contengono miniature e nomi dei file. Il repository è pubblico.
- Si lavora solo sulle copie in `foto/`, mai sull'archivio vero.
- Serve il sì dell'autore per usare una macchina, copiarci le foto o cancellare qualcosa che non è stato creato dalla prova.
- Una macchina alla volta e un modello alla volta. Se la macchina serve ad altro, si rispettano i suoi orari e i suoi limiti.

## Avvio

Serve Linux x86-64 con istruzioni AVX2, Docker utilizzabile senza `sudo`, almeno 10 GB di RAM liberi e 25 GB di disco liberi. Niente scheda grafica.

I 25 GB comprendono già i 10 che restano sempre liberi: la prova ne usa al massimo circa 16, un modello grande alla volta, cancellato prima del successivo. Prima di ogni scaricamento lo script controlla, e se non basta salta quel modello e lo scrive nel diario.

1. Copiare questa cartella fuori dal repository, per esempio in `~/archivista-prova-modelli`.
2. Mettere le copie delle foto in `foto/` (JPEG, PNG o TIFF). L'autore dice dove sono.
3. `./avvia.sh prova3`: ambiente, compilazione e modelli leggeri su 3 foto. Guardare `out/diario.txt`.
4. `./avvia.sh emozione`: tutti i modelli per l'emozione su tutte le foto. Meglio in `tmux`.
5. `./avvia.sh`, senza parole, prova anche gli otto modelli della prima prova.

Se si ferma, lo stesso comando riprende da dove era. La foto in corso si rifà; si salta solo se la macchina si spegne di colpo.

Per farla riprendere da sola ogni giorno, anche dopo uno spegnimento: `./avvia.sh ogni-giorno emozione`. Aggiunge una riga al `cron` dell'utente, che ogni mezz'ora riprova se è in orario e non sta già lavorando. La riga si toglie da sola alla fine, o con `./avvia.sh pulisci`. Cambia le impostazioni della macchina: serve il sì dell'autore.

| Variabile | Di base | Che cosa cambia |
|---|---|---|
| `SENZA_ORARIO=1` | no | Senza, lavora dalle 9:05, non comincia foto dopo le 22:30 e chiude tutto entro le 22:40, ora italiana; il 1° gennaio si ferma prima delle 10 |
| `CPU` | 3 | processori usati |
| `RAM` | 10g | tetto di memoria, imposto dal sistema al contenitore, senza swap; sotto 9 GB i grandi non partono |
| `LIBERI` | 10 | GB di disco da lasciare sempre liberi |
| `MEGAPIXEL` | 0.5 | grandezza della foto data ai modelli grandi |
| `PENSIERO` | 400 | lunghezza massima del ragionamento, in token, per ogni emozione |

Lo script gira in un contenitore usa e getta: nessuna porta aperta, foto in sola lettura, rete accesa solo per scaricare. `docker stop archivista-prova-modelli` lo ferma.

Mac: lo script non è adatto e non è stato provato. `prova.py` da solo gira anche lì, con gli stessi argomenti (`python prova.py <foto> <modelli> <uscita> <passo>`), se nella cartella dei modelli ci sono i file attesi e un `llama-server` compilato per Mac. La memoria dei modelli grandi si legge solo su Linux: quella riga va adattata.

## Modelli per l'emozione

| Passo | Modello | Che cosa dà | Licenza | Su disco |
|---|---|---|---|---|
| `emozione` | [SigLIP 2 base](https://huggingface.co/onnx-community/siglip2-base-patch16-384-ONNX) | il metodo di oggi, per confronto | Apache 2.0 | 0,7 GB |
| `presonance1`-`4` | [Presonance EmoSet](https://huggingface.co/saa938/presonance-emoset-ensemble), quattro reti di cui si fa la media | otto emozioni fisse: divertimento, stupore, appagamento, entusiasmo, rabbia, disgusto, paura, tristezza | solo ricerca, non commerciale | 4,2 GB |
| `glm` | [GLM-4.6V-Flash 9B](https://huggingface.co/zai-org/GLM-4.6V-Flash), [compresso a 4 bit](https://huggingface.co/unsloth/GLM-4.6V-Flash-GGUF) | le otto emozioni scelte da noi | MIT | 8 GB |
| `emobserver` | [EmObserver 8B](https://huggingface.co/wudq/EmObserver), compresso a 4 bit dallo script | le otto emozioni scelte da noi, risposta diretta | Apache 2.0 dichiarata | picco 14 GB, poi 6 |
| `emobserver_ragiona` | lo stesso | le stesse, dopo aver ragionato | come sopra | come sopra |

Emozioni scelte da noi: quiete, malinconia, allegria, solitudine, tensione, inquietudine, tenerezza, stupore. Si cambiano in `EMO` (SigLIP) e `PROVA` (GLM, EmObserver) dentro `prova.py`.

**Come si misura.** A GLM ed EmObserver si chiede, per ogni emozione, se è corretta la frase «chi guarda questa foto prova soprattutto…», nella forma inglese con cui EmObserver è stato allenato. Il valore è il logaritmo del rapporto fra la probabilità di «Correct» e quella di «Incorrect»: sopra zero è un sì, più è alto più il sì è netto. Serve a ordinare le foto, non è una percentuale. `emobserver_ragiona` salva anche il testo del ragionamento. Dopo aver ragionato la risposta è un sì o un no quasi certo, senza sfumature: per questo la pagina mette prima le foto col sì, nell'ordine della risposta diretta.

**Da sapere sui modelli.**
- Nella [prova pubblicata dagli autori di EmObserver](https://arxiv.org/abs/2607.21061) (tabella V): EmObserver 86,2 su 100, GLM-4.6V-Flash 80,1, Qwen3-VL 8B 75,2, persone 91,6, a caso 50. Le frasi d'allenamento e quelle della prova vengono dalla stessa raccolta di foto, EmoSet: EmObserver può essere favorito. La compressione a 4 bit non è compresa in quei numeri.
- EmoSet è concessa solo per uso non commerciale. Nell'app EmObserver e Presonance avrebbero l'avviso previsto da D111.
- Presonance dichiara 87,1% su EmoSet; autore poco noto, nessuna verifica indipendente trovata. Qui si usano solo i pesi, non il codice degli autori. Taglia la foto al quadrato centrale.
- Su bianco e nero e pellicola non sono state trovate prove, per nessuno.
- Scartati: PerceptCLIP-Emotions e CLIP-E (nessuna licenza trovata), DDES (pesi non trovati), Qwen3.5 9B (70,5 nella stessa prova, sotto Qwen3-VL). Riserve: Qwen3-VL 8B, [ARIA](https://huggingface.co/vincentamato/ARIA) (piacevole/spiacevole e calmo/intenso, allenato su opere d'arte).

## Modelli della prima prova

| Passo | Modello | Voce | Licenza |
|---|---|---|---|
| `scorelens` | Ray2627/ScoreLens | gusto, complessità | Apache 2.0 |
| `estetica` | rsinema/aesthetic-scorer | gusto, composizione | MIT |
| `cinema` | OZU-Technology/CinemaCLIP | inquadratura, luce, colore | OpenRAIL-M |
| `ricordo` | ResMem 1.1.6 | ricordabilità | solo uso non commerciale |
| `profondita` | Depth Anything V2 Small | profondità | Apache 2.0 |
| `artimuse` | Thunderbolt215215/ArtiMuse 8B | gusto | Apache 2.0 |
| `qrealign` | q-future/Q-ReAlign-Pro-9B | gusto | Apache 2.0 |

Risultati del 30/12/2026 su 59 scansioni (36 in bianco e nero, 23 a colori), otto modelli su otto:
- ScoreLens e Q-ReAlign Pro danno quasi lo stesso ordine (accordo 0,89). aesthetic-scorer favorisce il colore, ArtiMuse il bianco e nero (fra loro -0,43). Con soggetti diversi, parte dell'effetto può venire dal soggetto.
- La composizione di aesthetic-scorer ripete il suo gusto (0,93): serve un'altra misura.
- Profondità: vale `grezzo`, non `scarto`, che si ferma al massimo su 31 foto.
- Emozione: convincono quiete, solitudine e allegria; deboli tenerezza, stupore, malinconia, tensione. Ogni foto riceveva per forza una parola.
- Luce «dura» su 45 foto: troppe. Altezza «dall'aria» sbagliata più volte.
- Sul server della prova (Xeon del 2014, 3 processori): ArtiMuse circa 21 secondi a foto, Q-ReAlign Pro 27.

Mancano ancora: una composizione che non sia gusto, una misura dello stile.

## Tempi e memoria

Misurati il 30/12/2026 su un computer nel cloud, 3 processori moderni, 6 immagini disegnate (non foto vere):

| Passo | Secondi a foto | Memoria |
|---|---|---|
| `emozione` | 0,5 | 1,1 GB |
| `presonance1`, `2`, `3` | 3,4 ciascuno (due misure a foto) | fino a 3,3 GB |
| `presonance4` | 12 | 7,2 GB |
| `glm` | 40 | 8,3 GB |
| `emobserver` | 41 | 6,9 GB |
| `emobserver_ragiona` | 390 | circa 7 GB |

Con 59 foto: circa un'ora e tre quarti senza il ragionamento, altre sei ore e mezza col ragionamento, più scaricamenti e conversione. Su un server vecchio serve di più: quanto lo dirà il diario. Il ragionamento parte per ultimo, quando gli altri risultati ci sono già.

Provato: ogni modello con immagini disegnate, `emobserver_ragiona` su 2 immagini soltanto. Non provato: foto vere, server vecchio, prova intera senza interruzioni.

## Che cosa consegnare

- `out/emozioni.html`: per ogni emozione, una riga per modello con le 8 foto che la portano di più. È la pagina che guarda l'autore.
- `out/riassunto.json`: tempi, memoria e accordo fra i modelli, da -1 a 1.
- `out/*.json`: i valori foto per foto, col ragionamento di EmObserver. `out/diario.txt`: errori e foto saltate.
- Un breve rapporto senza nomi di file né miniature: che cosa ha funzionato, dove i modelli sono d'accordo e dove no, differenza fra EmObserver diretto e ragionato, differenza fra bianco e nero e colore, limiti, proposte.

Alla fine `./avvia.sh pulisci` toglie ciò che lo script ha creato, tranne `out/`. Foto e `out/` si cancellano solo col sì dell'autore, dopo la consegna.

## File

`avvia.sh` guida tutto · `scarica.py` modelli leggeri e GLM, a versioni fissate · `compila.py` llama.cpp e il codice di ScoreLens, a versioni fissate · `converti.py` conversione dei modelli grandi · `prova.py` misure e pagine · `requisiti.txt` ambiente Python.
