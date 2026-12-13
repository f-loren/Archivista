# Tappa 0: prova di fattibilità (9/12/2026)

Mac mini M2 Pro (10 core, 16 GB), Rust 1.99, Tauri 2.13, `ort` 2.0.0-rc.15 (ONNX Runtime 1.31). Codice in `prova/tappa0/`: `nucleo` (miniature, SigLIP, EXIF, sidecar) e `app` (finestra Tauri). Foto di prova: 1.000 JPG del 2025 copiati dall'archivio in `~/archivista-tappa0/foto` (5 GB, elenco delle origini in `origine.txt`); l'archivio vero non è stato toccato.

## Esito in breve
| Controllo | Obiettivo | Risultato | |
|---|---|---|---|
| Griglia di 1.000 miniature | fluida | prima apertura 13,1 s, seconda 3-5 ms; scorrimento **non misurato** (schermo bloccato) | da finire |
| SigLIP 2 base 384 | sotto 0,3 s a foto | 0,146 s (apertura JPEG 0,073 + modello 0,073) | passa |
| Ricerca a parole | ordine sensato | sì, vedi sotto | passa |
| Vettori uguali a Python (D100) | | coseno 0,9998-0,9999 su 5 foto | passa |
| EXIF | data di scatto | `2025:03:04 12:06:13`, uguale a exiftool | passa |
| Sidecar `.xmp` | riletto da exiftool e darktable | sì; darktable però legge le parole solo se manca `lr:hierarchicalSubject` | passa, con una scoperta |
| Build per Windows e Linux | GitHub Actions | workflow scritto, non eseguito (niente repository remoto) | da finire |

## 1. Griglia (Tauri 2)
- La finestra apre una cartella e mostra la griglia; le miniature (256 px) le fa Rust in parallelo e le tiene in cache (`~/Library/Caches/org.archivista.tappa0/miniature`, 11 MB per 1.000 foto). Le serve un protocollo proprio, `mini://`, che accetta solo i nomi della cache.
- Prima apertura (cache vuota): 13,1 s per 1.000 foto, misurata due volte (13,10 e 13,06). Seconda: 3-5 ms. Quasi tutto il tempo è la decodifica di JPEG da 5 MB a piena risoluzione; con la decodifica ridotta di JPEG (scala 1/8 nella DCT) si può scendere parecchio, da provare nella tappa 2.
- **Scorrimento non misurato**: lo schermo del Mac mini era bloccato, e con la finestra nascosta il sistema ferma i fotogrammi (`visibilityState: hidden`). La misura è già nell'app. Per farla, a schermo sbloccato:
  `"<cartella di build>/release/archivista-tappa0" --cartella ~/archivista-tappa0/foto --misura`
  Scorre tutta la griglia due volte in 6 s e stampa fotogrammi, mediana, 95° percentile e quanti superano 33 ms, poi si chiude. Fluido vuol dire mediana vicino a 16,7 ms e pochissimi oltre 33. Oppure: aprire l'app (`Archivista tappa 0.app` in `_build/archivista-target/release/bundle/macos/`), scrivere la cartella, **Apri**, poi **Prova scorrimento**.
- Controllo fatto anche a schermo bloccato: la prima miniatura arriva nella pagina (256×171).

## 2. SigLIP 2 base 384 in ONNX
- Modello: `onnx-community/siglip2-base-patch16-384-ONNX` (Apache 2.0, conversione già pronta), in `_build/archivista-modelli/siglip2-384/` (vista 373 MB, testo 1,1 GB).
- Tempi a foto (100 foto, poi 1.000):

| Variante | modello | totale |
|---|---|---|
| vista originale, CoreML (NeuralNetwork) | 0,520 s | 0,594 s |
| vista originale, solo CPU | 0,510 s | 0,568 s |
| vista fp16, CoreML | 0,316 s | 0,372 s |
| **vista a forma fissa, CoreML MLProgram** | **0,064-0,073 s** | **0,121-0,146 s** |

- Il nodo: così com'è, CoreML rifiuta il formato MLProgram («Required param 'pad' is missing» sulla prima Conv) e con il formato vecchio il modello gira quasi tutto sulla CPU. `strumenti/modelli/fissa_siglip.py` fissa l'ingresso a 1×3×384×384 e scrive i pad della Conv al posto di `auto_pad=VALID`: poi CoreML lo compila tutto. Le uscite non cambiano (confronto con Python sotto). Per Windows (DirectML) e Linux (CPU) i tempi restano da misurare.
- Caricamento: 14-44 s la prima volta, quasi tutto per il modello del testo (1,1 GB, sulla CPU via CoreML NeuralNetwork); la prima frase cercata 0,4-9 s, le altre 75-116 ms. Da sistemare nella tappa 2: testo a forma fissa anche lui, o caricato solo quando si cerca.
- Confronto con Python (stessa foto, senza rotazione EXIF, transformers su CPU): coseno fra i vettori 0,9999, 0,9999, 0,9998, 0,9999, 0,9999 sui provini 001-005 della prova D100.
- Ricerca sulle 1.000 foto (coseno, primi 6 guardati a occhio; foglio di controllo `~/archivista-tappa0/ricerca-siglip.jpg`, fuori dal repository perché ci sono persone):
  - «a black and white photo»: i primi 6 sono tutti in bianco e nero; gli ultimi sono a colori.
  - «a photo of a tree»: i primi 6 sono alberi; gli ultimi un rally e una sagoma di cartone.
  - «a photo of a person»: i primi 6 sono ritratti; gli ultimi due colombi.
  - «a photo of a dog»: i primi due hanno un cane, poi sentieri e boschi (nelle 1.000 foto i cani sono pochi).
  - Le frasi sono in inglese: «bianco e nero» → frase inglese lo farà l'interprete col dizionario (`bianco e nero` nel dizionario non ha regola siglip, solo la saturazione).

## 3. EXIF e sidecar
- Data di scatto letta con `kamadak-exif` (DateTimeOriginal, altrimenti DateTime).
- Sidecar scritto a mano, nuovo, accanto a una copia (`~/archivista-tappa0/sidecar/prova.jpg.xmp`), con `dc:subject` (prova, albero) e `lr:hierarchicalSubject` (`Serie|prova`). exiftool lo rilegge, xmllint lo dà valido.
- Un sidecar che esiste già non si tocca: la seconda scrittura si ferma con «File exists». Aggiornare un sidecar esistente cambiando solo i nostri campi (come `SidecarXMP.swift`) è lavoro della tappa 2.
- **darktable** (5.x di `dodgeburn-prove/v2-colore/darktable.app`, configurazione temporanea, la sua libreria non toccata): con entrambi i campi importa solo `Serie|prova`; con il solo `dc:subject` importa «prova» e «albero». Quindi darktable legge `lr:hierarchicalSubject` e, se c'è, ignora `dc:subject`. Conseguenza per la SPEC (§6, D99, D103): se vogliamo che darktable veda anche le parole, vanno scritte anche in `lr:hierarchicalSubject` (per esempio `natura|pianta|albero`, come la famiglia del dizionario). Da decidere.
- Review in contesto pulito sul codice del sidecar: 4 rilievi, tutti corretti e coperti dal test: scrittura su file temporaneo e collegamento al nome vero (un file a metà non resta mai), caratteri non ammessi in XML rifiutati, niente sidecar per una foto che non c'è, nomi di file non UTF-8. Rischio segnalato e non corretto: se c'è già un `foto.xmp` di Lightroom nascerebbe anche `foto.jpg.xmp` (questione del nome, «proposta» in SPEC §6).

## 4. Windows e Linux
- `.github/workflows/build.yml`: test del nucleo e `cargo tauri build` su windows-latest, ubuntu-22.04 e macos-latest, con gli installatori come artefatti. **Non è mai girato**: serve il repository su GitHub (D110, per ora solo git locale).
- Dal Mac: `cargo check` del nucleo (ort compreso) passa per Windows e Linux. L'app Tauri per Windows non si controlla dal Mac (manca il compilatore delle risorse `llvm-rc`), per Linux servono le librerie GTK: lo dirà la prima corsa su GitHub.
- Sul Mac `cargo tauri build` fa `Archivista tappa 0.app` (12 MB).

## Che cosa non ha funzionato o resta aperto
1. Scorrimento della griglia: da misurare a schermo sbloccato (comando sopra).
2. Build su Windows e Linux: da far girare quando c'è il repository remoto.
3. Rotazione EXIF ignorata sia nelle miniature sia in SigLIP (alcune scansioni appaiono girate).
4. Caricamento lento del modello del testo e prima ricerca lenta.
5. darktable e `dc:subject` (sopra): decisione da prendere.
6. `fetch()` verso `mini://` fallisce (le `<img>` invece caricano): non serve alla griglia, da capire se servirà.

## Installato o scaricato
- `tauri-cli` 2.13.0 (`cargo install`, in `~/.cargo/bin`); target Rust `x86_64-pc-windows-msvc` e `x86_64-unknown-linux-gnu` (solo per il controllo); rustup c'era già.
- Crate: tauri 2, tauri-build, serde, image 0.25 (solo JPEG), rayon, kamadak-exif 0.6, tokenizers 0.22 (senza onig), ort 2.0.0-rc.15 (con coreml sul Mac; scarica ONNX Runtime alla compilazione).
- Pacchetto Python `onnx` nel venv di `~/archivista-prova` (con uv).
- Modelli: vista, vista fp16 e testo di SigLIP 2 384 da onnx-community (2 GB in `_build/archivista-modelli/`).
- ONNX Runtime sempre con telemetria spenta (`with_telemetry(false)` nel codice e `ORT_DISABLE_TELEMETRY=1`).
