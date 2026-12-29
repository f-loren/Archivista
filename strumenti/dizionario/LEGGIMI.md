# Dizionario di Archivista

Prima stesura del 9/12/2026, scritta da Claude e rivista con l'autore lo stesso giorno (SPEC §6 bis, D101). Il dizionario è l'unica fonte delle parole che Archivista scrive nei sidecar e che la ricerca per tema riconosce. Lo usa anche «Archivista server».

## File

- `Risorse/dizionario.json`: il dizionario, quello che leggono l'app e il server. Non si modifica a mano: si rigenera.
- `strumenti/dizionario/sorgenti/*.txt`: le liste scritte a mano, una riga per voce. È qui che si corregge.
- `strumenti/dizionario/costruisci.py`: costruisce il JSON e lo controlla.
- `strumenti/dizionario/revisione.md`: tutte le voci ad albero, per rileggerle.
- `strumenti/dizionario/vision-classi-rev2.txt`: le 1.303 classi di `VNClassifyImageRequest`, lette sul Mac mini (macOS 27.0.1) il 9/12; le revisioni 1 e 2 hanno lo stesso elenco.

Rigenerare, dalla cartella `strumenti/dizionario`:

```
python3 costruisci.py sorgenti vision-classi-rev2.txt ../../Risorse/dizionario.json revisione.md
```

Poi si rifanno i vettori delle frasi (`Risorse/frasi.bin`), da `prova/tappa0`, con una cartella che contiene `vision_model_fisso.onnx`, `text_model.onnx` e `tokenizer.json` di SigLIP (circa un minuto; se non si fa, un test fallisce):

```
ORT_DISABLE_TELEMETRY=1 cargo run --release -p nucleo --bin frasi -- <cartella dei modelli>
```

`costruisci.py` si ferma con un errore se una classe di Vision resta senza voce o finisce in due voci, se un padre non esiste, se una parola o un sinonimo italiano sta in due voci, se una parola contiene `|` o una virgola.

## Righe delle liste

`classe|it|padre|opzioni`

- `classe`: la classe di Vision (`oak_tree`), oppure `+id` per una voce che Vision non ha (`+black_and_white`).
- `it`: la parola italiana; `=id` accorpa la classe a un'altra voce (`kitchen_room|=kitchen||`).
- `padre`: l'id della voce sopra; vuoto per le 21 radici.
- `opzioni`: `en=` parola inglese (se manca, la classe senza trattini), `sin=` sinonimi italiani, `sinen=` sinonimi inglesi, `frase=` la frase per SigLIP (se manca, «a photo of a …»; `frase=-` nessuna). `nascosta`: segnale interno, che l'interprete può usare ma che non si scrive nei sidecar né si cerca (nel JSON `"scrivi": false`).

## Voci del JSON

```json
{ "id": "oak_tree", "it": "quercia", "en": "oak",
  "sinonimi": { "it": ["querce"] },
  "padre": "tree",
  "regole": [ { "tipo": "vision", "classi": ["oak_tree"] },
              { "tipo": "siglip", "frase": "a photo of an oak" } ] }
```

- La famiglia per `lr:hierarchicalSubject` si ricava risalendo i padri: `natura|pianta|albero|quercia`.
- Basta una regola per accendere la parola. Uno specialista che manca si salta: sul server non c'è Vision, e per questo ogni voce ha anche la regola `siglip`.
- I sinonimi portano alla voce nella ricerca, ma nei sidecar si scrive solo la parola.
- Le soglie sono `null`: si fissano dopo la prima misura della prova D100.

## Numeri

1.309 voci: 1.255 da classi di Vision (49 classi accorpate a un'altra voce), 54 che Vision non ha (famiglie, parole fotografiche, parole del profilo dell'autore); una nascosta («all'aperto»). Famiglie al massimo di 5 livelli. Le 123 righe «Una forma sola» del profilo dell'autore sono diventate sinonimi.

## Revisione fatta il 9/12

Scelte dell'autore sulle card del 9/12, una per punto della prima stesura:

1. Parole principali al singolare (persona, quadro, graffito, lapide, panca, salotto, parete, pietra, foglia, nuvola): restano.
2. Doppi significati: restano «pesca» e «pesca sportiva», «tenda» e «tenda da campeggio», «cavalletto» per il treppiede e «cavalletto da pittore». Nella ricerca una parola che è l'inizio di più voci le cerca tutte (SPEC §4, Per tema).
3. «tramonto» con «alba» come sinonimo: resta.
4. «nebbia» con «foschia» come sinonimo: resta.
5. `outdoor` («all'aperto»): resta come segnale interno, nascosta (non si scrive, non si cerca). `land` → paesaggio, `structure` → architettura, `cityscape` → città restano.
6. Famiglie corte: `mammal` si accorpa ad «animale», così «mammifero» non si scrive.
7. `jigsaw` → puzzle, `pipe` → tubo: restano.
8. Aggettivi d'umore (antico, caldo, intimo, luminoso, fermo, calmo, sereno, pensieroso, silenzio), «canna» e «carta»: restano fuori.
9. Tolte le 14 voci d'azione (guardare, fotografare, seduto, in piedi, sorridere, parlare, abbracciare, camminare, leggere, posare, fumare, aspettare, in fila, tagliare capelli) finché una prova non le misura. Gruppo e folla contano volti e sagome di Vision (regola `persone`). Il resto resta.
10. Foto di servizio: resta così.
11. «zaino» resta la parola per backpack: il criterio 19 vale per i testi dell'interfaccia, non per il dizionario.

In più, la frase SigLIP di «persona» è ora «a photo of a person» (prima «a photo of a people», sgrammaticata).
