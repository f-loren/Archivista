# Log delle consegne

Consegne vecchie di TODO.md, dalla più recente, copiate così com'erano. Le nuove scendono qui quando in cima a TODO.md arriva la consegna dopo.

## Consegna 2027-01-02 · Audit e rifiniture `/ui-verify` su `frontend/`

- **Stato Git.** Base remota `fe96b95` su `origin/codex/decisioni-livello-2`. Rifiniture `/ui-verify` pronte nel commit locale (**nessun `git push` eseguito**; `prova/tappa0/` intatto).
- **Rifiniture applicate (`frontend/index.html`, `frontend/style.css`, `frontend/app.js`):**
  - Stato live e accessibile raccolta/flag D279 (`aria-pressed`, `aria-label`, `title` e icona SVG `+` ↔ `✓` aggiornati subito in `syncExploreTileBadges()`).
  - Sostituito `window.prompt()` con `<dialog id="dlg-new-collection">` nativo (`#new-collection-name` con `required` e `autofocus`, invio via `Invio`).
  - Conferma esplicita su azione distruttiva «Svuota» Carrello (`<dialog id="dlg-clear-cart">` con `Mantieni Carrello` e `Svuota Carrello` `.btn-danger`).
  - Helper `withBusy()` (`disabled`, `aria-busy`, etichetta in corso) su scansione disco, nuovo giro, svuotamento Carrello, ripristino/scarto recovery, salvataggio Carrello, risoluzione conflitti, nuova Raccolta, nuova Bozza e Ricerca.
  - Stati `loading` e `error` con pulsante `Riprova` (`renderLoading()` / `renderError()`) su Archivio (gruppi e dettaglio), Ricerca, Raccolte e Bozze (`try/catch`).
  - Pulizia semantica e tastiera: rimosso `#ctx-anchor` inutilizzato, titoli dialoghi convertiti da `<h1>` a `<h2>`, `aria-pressed` su `#btn-particles-pause`, rimosso `autofocus` da `Annulla` in `#dlg-conflict`, aggiunto `autofocus` a `#draft-name-input`.
- **Verifiche riprodotte localmente (`CGO_ENABLED=0 GOPROXY=off`, Go 1.27.4):**
  - `ui_check.py frontend` → `0 error(s), 0 warning(s), 0 info`; `go vet ./...` (`rc=0`), `go test -count=1 ./...` passati (`internal/core`, `internal/httpapi`, `internal/media`), zero `_ =` in produzione, privacy pulita.
  - Browser reale su `cmd/server -demo` (`1280×800` e `900×640`): `0` errori console, `0` HTTP fallite su 50, zero overflow orizzontale, `:focus-visible` leggibile, `EAD 0°`, toggle live D279, `#dlg-clear-cart`, `#dlg-new-collection`, `aria-pressed` particelle, margini verticali sopra `#cart-dock` (`34px–87px`).
- **Dettagli minori annotati (da affrontare in un giro successivo):**
  - Singolare/plurale in italiano: `"1 aggiornamenti"` in Raccolte e `"1 scatti"` in Archivio.
  - Dettaglio Raccolta vuota (`0 foto`): mostra griglia vuota senza messaggio di stato vuoto dedicato.
  - Ricerca: premere `Cerca` con testo digitato ma non ancora confermato tramite `Traduci` cerca sui soli criteri attivi (mostrando tutto se vuoti).
  - `Esplora` non espone un `<h1>` visibile (vista solo spaziale/canvas).
  - Da ricontrollare l'apertura EAD su tile parzialmente tagliata al bordo sinistro (osservato un fotogramma con `x: -127.20`, da distinguere fra animazione intermedia e clipping effettivo).

## Consegna 2027-01-02 · Tappa C (`internal/media` + Docker Linux) + Redesign `frontend/` vetro darkroom

- **Stato Git.** Base remota `07722ec` su `origin/codex/decisioni-livello-2` (Tappa A + B). Tappa C e redesign `frontend/` pronti nel commit locale (**nessun `git push` eseguito**; `prova/tappa0/` intatto).
- **Redesign `frontend/` vetro darkroom (sintesi dai 4 video e 11 riferimenti movimento):**
  - `frontend/tokens.css`, `UI.md`, `index.html`, `style.css`, `app.js`: testata flottante a 3 moduli (marchio, pillola navigazione con indicatore bianco scorrevole e `ResizeObserver`, capsula di stato con filo progresso 2 px), foto senza cornici bianche, pillola Carrello flottante in basso con contatore animato, **Archivio · Nastro** (Memory Lane orizzontale con tacca sopra la foto attiva e titolazione Baskerville), **Ricerca** con diaframma particellare monocromatico (pausa + `visibilitychange` + `prefers-reduced-motion`) e chip `Vincolo`/`Indizio`, **Preparazione 2D** piatta con fascio diagonale discreto e pillola zoom, **Bozze · Sequenza** con ventaglio miniature e contatore `01 / N`. Scartati esplicitamente tavolo 3D inclinato e cornici bianche spesse.
  - **Verifica UI (`ui-verify`):** `ui_check.py frontend` → `0 error(s), 0 warning(s), 0 info`. Browser reale su `cmd/server -demo` (`1280×800` e `900×640`): **0** errori console JS, **0** HTTP fallite su 50, zero overflow orizzontale, `#ead-hero` frontale `0°`, tutti i controlli chiave (EAD, layer associativo, raccolta rapida D279, Nastro/Griglia, Ricerca particellare, Preparazione 2D `118%`, Sequenza).
  - **4 rifiniture applicate e ri-verificate nel browser:** pulsante `Salva` disabilitato attenuato (`opacity: 0.62`, `--bg-highlight`), `#toast` centrato `12px` sopra `#cart-dock` (zero overlap con i controlli in alto a destra), spaziature verticali di Nastro (`67.82px` di margine), Preparazione 2D (`34.13px` / `38.13px`, zero scrollbar verticale a `1280×800`) e Sequenza (`87.74px`), `#nav-indicator` riallineato dopo resize `900×640 → 1280×800` (delta `< 0.5px`).
- **Implementazione Tappa C (puro Go, zero CGo, zero nuove dipendenze Go):**
  - `internal/media/`: [processor.go](internal/media/processor.go) (`Capabilities` rilevate via `exec.LookPath`, semaforo `MaxWorkers`, timeout per file, scrittura atomica `.tmp.jpg` → `Sync` → `Rename`, rilevamento automatico flag profilo `--output-profile` vs `--eprofile` per `vipsthumbnail` 8.14/8.19 con fallback senza profilo, fast-path RAW `exiftool -b -PreviewImage/-JpgFromRaw/-ThumbnailImage`, fallback demosaic `dcraw_emu`, HEIC/HEIF via `vipsthumbnail`/`heif-convert` D119/D158, TIFF via `vipsthumbnail`, fallback puro Go con tutte le 8 orientazioni EXIF, `ExtractMetadata` read-only via `exiftool` per HEIC/CR3/RAF/ORF/RW2) e [processor_test.go](internal/media/processor_test.go).
  - `internal/core/catalog_queries.go`: aggiunto `ContentOrientation(sha256)` indicizzato.
  - `internal/httpapi/`: [media.go](internal/httpapi/media.go) (integrazione `media.Processor`, validazione `os.OpenRoot`, `PrewarmPreviews` parallelo controllato, `EnrichMetadata` nello scan, firma visiva estratta dalle preview sRGB generate anche per RAW/HEIC/TIFF) e [server.go](internal/httpapi/server.go) (`media_capabilities` in `GET /api/health`, `EnrichMetadata` in `POST /api/inventory/scan`).
  - `cmd/server/main.go`: flag `-workers` e supporto variabili d'ambiente Docker (`ARCHIVISTA_ADDR`, `ARCHIVISTA_PHOTOS`, `ARCHIVISTA_DB`, `ARCHIVISTA_CACHE`, `ARCHIVISTA_FRONTEND`, `ARCHIVISTA_MEDIA_WORKERS`) con log backend media attivi.
  - Containerizzazione Linux (D276): [.dockerignore](.dockerignore), [Dockerfile](Dockerfile) multi-stage (`golang:bookworm` `CGO_ENABLED=0 GOOS=linux` → `debian:bookworm-slim` con `libvips-tools`, `libraw-bin`, `libheif-examples`, `libimage-exiftool-perl`, utente non-root `10001`, `HEALTHCHECK`) e [docker-compose.yml](docker-compose.yml) (foto `:ro`, `read_only: true`, `tmpfs: [/tmp]`, `stop_grace_period: 15s`).
- **Verifiche riprodotte localmente (`CGO_ENABLED=0 GOPROXY=off`, Go 1.27.4):**
  - Host macOS: `go vet ./...` → `rc=0`; `go test -count=1 ./...` → **PASS** (`internal/core` `0.392s`, `internal/httpapi` `3.155s`, `internal/media` `1.522s`: `TestOrientationGoFallbackAndExternal`, `TestLeadingDashFilenameAndCorruptCleanup`, `TestHEICAndEmbeddedRAWAndTIFF` con DNG SubIFD `0x014A`); zero `_ =` nei file `.go` di produzione.
  - **Container Docker Linux reale (`--read-only`, `--tmpfs /tmp`, volume `:ro`):** `docker build` ok; `/api/health` con `vips_thumbnail: true, exiftool: true, libraw: true, heif_convert: true, go_stdlib: true`; `POST /api/inventory/scan` → `4` presenze / `4` distinti / `4` scatti; `GET /api/preview/{sha256}` → `200 image/jpeg` (nessun placeholder) + `304` su `If-None-Match` per `rot6.jpg` (`360×720` verticale), `sample.dng`, `sample.heic` e `sample.tif`; `sample.heic` presente in `/api/explore/plane` con `capture_date_exif: "2025:06:15 18:30:00"` e `camera_model: "SynthLinux-1"`; `docker stop` (`SIGTERM`) pulito (`shutdown signal received, draining connections...`); SHA-256 sorgenti identici prima/dopo (`SOURCES UNTOUCHED: OK`).
  - *Nota tecnica scoperta e risolta:* su Debian Bookworm (libvips 8.14) `vipsthumbnail` espone `--eprofile` invece di `--output-profile` (8.15+), e `exiftool`/`dcraw_emu` rifiutano il separatore `--`; entrambi risolti in `internal/media/processor.go`.
- **Non eseguito / limiti:** nessun collaudo su file RAW reali di fotocamera (NEF/CR3/RAF/ARW/ORF/RW2) né su foto TIFF ProPhoto 16-bit reali, nessun worker AI ONNX (Tappa D), nessuna shell Wails v3 (Tappa E).
- **Prossimo passo:** eventuale `git push` del commit locale su `origin/codex/decisioni-livello-2`, poi avvio **Tappa D** (worker AI locale ONNX, valutando il riuso tecnico di `prova/tappa0/`) o test su copia di foto/RAW reali.

## Consegna 2027-01-02 · Tappa B (`cmd/server` + `internal/httpapi` + `frontend/` EAD navigabile, D279–D280, Prove 4.4–4.6 e 4.10–4.12)

- **Stato Git.** Base locale `d0dc9a9815502f31589a832cc9ebfbe7d98a241c` su ramo `codex/decisioni-livello-2`; modifiche della Tappa B pronte nell'albero di lavoro (**nessun `git push` eseguito**; `prova/tappa0/` intatto).
- **Decisioni registrate in [docs/INTENZIONI.md](docs/INTENZIONI.md#decisioni):**
  - **D279** (chiude il gesto di raccolta rapida in D263 / Aperta 29): icona a comparsa in hover/focus nell'angolo della fotografia + scorciatoie `C` (Carrello) e `F` (Flag).
  - **D280** (chiude D238 / Aperta 26): avviare un nuovo giro casuale a programma aperto azzera Carrello, flag e rami del giro precedente.
- **Implementazione Tappa B (puro Go, zero CGo, zero dipendenze esterne aggiuntive):**
  - `internal/core/`: migrazione `schemaV3` (`PRAGMA user_version = 3`: `drafts`, `draft_items` e indici `idx_draft_items_order`, `idx_recovery_journal_kind`, `idx_shots_origin`, `idx_presences_folder`), [catalog_queries.go](internal/core/catalog_queries.go) (Esplora, Archivio, Biografia, Raccolte transazionali con D256/D257/D258/D277 e failpoint test, Bozze indipendenti D260, recovery journal e lifecycle D215/D267), [search.go](internal/core/search.go) (traduzione naturale D211–D212, vincoli/indizi D213, ricordi incerti D235, spiegazione 0 risultati D244) e [server_queries_test.go](internal/core/server_queries_test.go).
  - `internal/httpapi/`: [media.go](internal/httpapi/media.go) (`os.OpenRoot`, anteprime JPEG `720 px` atomiche offline D265, firme visive, `ETag`/`304`, `503 disk_offline`), [explore.go](internal/httpapi/explore.go) (piano toroidale multi-formato `3 px` D186 + layer associativi con diagonali D242 e bussola D189), [session.go](internal/httpapi/session.go) (D223, D239, D240, D245, D267, D280), [sse.go](internal/httpapi/sse.go) (broker SSE con chiusura pulita) e [server.go](internal/httpapi/server.go) (tutte le rotte REST/media/SSE e statico `frontend/`).
  - `cmd/server/`: [main.go](cmd/server/main.go) (shutdown pulito `SIGTERM`/`SIGINT` distinto da crash, `CloseEvents()` → `Shutdown` → `MarkCleanShutdown` → `store.Close`) e [demo.go](cmd/server/demo.go) (modalità `-demo` sintetica multi-formato con Foto 18 `v.1`/`v.2`, Raccolta A e uno scatto solo-originale).
  - `frontend/`: [UI.md](frontend/UI.md), [tokens.css](frontend/tokens.css), [style.css](frontend/style.css), [bridge.js](frontend/bridge.js), [index.html](frontend/index.html) e [app.js](frontend/app.js) — nero profondo, luce bianca neutra, vetro, piano toroidale, EAD `460/320 ms` con `#hero` sempre frontale `0°` (anche su pressione), bussola N/S/O/E a comparsa ai bordi, menu contestuale `[popover]`, dialoghi nativi `<dialog>`, Archivio ↔ Esplora, Ricerca, Carrello, Preparazione con zoom indipendente, Raccolte (conflitti D277), Bozze indipendenti, banner offline e recovery.
- **Verifiche riprodotte localmente (`CGO_ENABLED=0 GOPROXY=off`, Go 1.27.4):**
  - `go vet ./...` → ok (`rc=0`); `go build ./cmd/server` → ok (`rc=0`); zero `_ =` nei file `.go` di produzione; privacy pulita (`PRIVACY_CLEAN`).
  - `go test -v -count=1 ./...` → **17/17 passati** (`internal/core` 11/11 in `0.349s` incl. `EXPLAIN QUERY PLAN` v3 e migrazione v2→v3; `internal/httpapi` 6/6 in `2.285s`: `TestProva44_EsploraPianoLayerBussolaRamiArchivio`, `TestProva45_RicercaVincoliIndiziZeroRisultati`, `TestProva46_CarrelloUnicitaFlagParzialeNuovoGiroPreparazioneBozza`, `TestProva410_MediaOsRootETagSSE`, `TestProva411_ModalitaOfflineAnteprimeLocali`, `TestProva412_Foto18ConflittoCrashOfflineRecovery`).
  - `ui_check.py frontend` → `0 error(s), 0 warning(s), 0 info`.
  - Verifica browser reale su `cmd/server -demo` (`1280×800` e `900×640`): **0** errori console JS, **0** HTTP 404/fallite, `#ead-hero` frontale `transform: translate3d(0px, 0px, 0px)` su apertura e chiusura `Esc`, bussola ai bordi visibile al bordo e nascosta al centro, raccolta rapida D279 → Carrello → Preparazione (`Zoom +` → `Piano 118%`), Archivio con `R02` solo-originale, Raccolte (`Raccolta A` con `1 aggiornamenti` e `Passa all'ultima`), doppio clic su collage → nuovo ramo associativo, clic destro → menu contestuale 6 voci. Corretto in corsa un difetto CSS (`[hidden]` battuto da `display: flex/inline-flex`) e il conflitto click/dblclick sul collage; ri-verificato **6/6 PASS** nel browser. Server demo arrestato con `SIGTERM`.
- **Non eseguito / limiti:** nessun collaudo su foto reali né su RAW reali (Tappa C: `MediaProcessor` Linux/Docker), nessun worker AI ONNX (Tappa D), nessuna shell desktop Wails v3 (Tappa E). Nel browser sandbox non erano esposti `page.evaluate()` diretti per leggere `window.__archivistaReady` o `scrollWidth` numerico (verificati visivamente e via larghezze DOM `<= 900`). In Ricerca, `Conferma e cerca` su termini senza corrispondenze produce una proposta vuota (nessuna mutazione al dizionario, D212).
- **Prossimo passo:** revisione della Tappa B, conferma per commit/push sul ramo `codex/decisioni-livello-2`, poi avvio della **Tappa C** (`MediaProcessor` RAW/HEIC/TIFF lato server Linux/Docker).

## Consegna 2027-01-02 · Tappa A (D277–D278, Prove 4.2, 4.3 e P1)

- **Stato Git.** Commit precedente `41377ec1ffd0e5a3e8316f90386e4fed426cf089` pubblicato e verificato su `origin/codex/decisioni-livello-2`. Commit locale della Tappa A sul ramo (**nessun push eseguito**); `prova/tappa0/` è intatto.
- **Decisioni registrate in [docs/INTENZIONI.md](docs/INTENZIONI.md#decisioni):**
  - **D277** (chiude la parte sulle due versioni in Aperta 28): al massimo una versione per scatto in ciascuna Raccolta; aggiungendo una versione diversa (es. v.2 su v.1) si segnala `version_conflict` chiedendo esplicitamente se sostituire o mantenere v.1.
  - **D278** (riduce Aperta 25): conservazione separata da EXIF di `raw_rel_dir`, date `AAAA-MM-GG`/`AAAA-MM`, anni `1900..2099` e token; `JPG`/`JPEG` sempre sviluppi, `TIFF`/`PNG`/`HEIC` sviluppi fuori da `scansione/` e originali analogici dentro `scansione/`.
- **Implementazione Tappa A (`internal/core`, puro Go, zero CGo):**
  - `meta.go` e `inventory.go`: estrazione `FolderClue.Dates` e classificazione `raw`/`scan`/`developed` secondo D278 (riconoscendo anche cartelle sorelle `raw/`↔`sviluppate/` e `scansione/`↔`conversione/`).
  - `store.go`: aggiunta migrazione `schemaV2` (`PRAGMA user_version = 2`, `schemaV1` invariato) con tabelle `shots`, `versions`, `lineage_links`, `notes_and_corrections`, `collections`, `collection_items`, `ingest_journal`, `recovery_journal` e indici verificati; metodi atomici per scatti/versioni, note incerte/correzioni protette (D236), Raccolte con versione fissata e conflitto esplicito (D205, D256, D277), disposizione Preparazione separata da `sort_order` (D196).
  - `lineage.go`: `SyncInventoryToCatalog`, `ConfirmLineage`, `RejectLineage` senza fusioni automatiche (esclusione esplicita delle collisioni omonime, persistenza dei rifiuti ai re-scan).
  - `ingest.go`: `RunVerifiedIngest` atomico (`.part` → `Sync()` → SHA-256 → `Rename`) riprendibile via `ingest_journal` senza doppioni né sovrascritture, più `ImportExternalDevelopment` (D234).
  - `backup.go`: `ExportCreativeBackup` / `RestoreCreativeBackup` JSON versionato con checksum SHA-256, ricollegamento foto spostate per SHA-256 (D156) e segnalazione trasparente dei `MissingContents`.
  - `prova42_43_test.go`: suite automatica per Prove 4.2, 4.3, P1, importazione sviluppo esterno, migrazione `v1→v2` e parsing date D278.
- **Verifiche riprodotte localmente (`CGO_ENABLED=0 GOPROXY=off`, Go 1.27.4):**
  - `go vet ./...` → ok (`rc=0`).
  - `go test -v -count=1 ./internal/core/...` → **9/9 passati** (`0.463 s`): `TestProva41_InventarioSolaLettura`, `TestProva41_ControprovaCartellaDataIncerta`, `TestJPEGExifBeyond256KB`, `TestProva42_IdentitaVersioniParentele`, `TestProva43_RicostruzioneDaBackup`, `TestProvaP1_InterruzioneRipresaCopia`, `TestImportExternalDevelopment`, `TestMigrazioneV1toV2`, `TestFolderClueDatesD278`.
  - `EXPLAIN QUERY PLAN` con `SEARCH ... USING INDEX` verificato anche sulle nuove query calde (`explore`, `collection`, `lineage`); sorgenti `0444` intatte prima/dopo; zero `_ =` nei file di produzione `internal/core/*.go`; controllo privacy pulito sui file toccati.
- **Non eseguito / mancante:** nessun collaudo su foto reali, nessun `cmd/server` o `frontend/` ancora implementati (Tappa B), nessun `MediaProcessor` Linux/Docker (Tappa C), nessun worker AI ONNX (Tappa D), nessuna shell desktop Wails v3 (Tappa E).
- **Prossimo passo:** revisione della Tappa A (eventuale commit/push), chiusura delle 2 scelte aperte prima di **Tappa B** (gesto raccolta rapida in Esplora D263 e sorte di Carrello/flag su nuovo giro casuale D238), poi avvio di `cmd/server` + `frontend/` EAD navigabile (Prove 4.4–4.6, 4.10–4.12).

## Consegna 2027-01-02 · Scelta Go (D276) e Prova 4.1

- **Incarico.** Autore e responsabile della scelta: autore del progetto; esecuzione locale su ramo `codex/decisioni-livello-2` a partire da `99f50840949a3c1d179f4d804b0f5f73bf6823c5` (allineato in fast-forward da `62c3c1e`; base `main` a `4a9e2f3`, PR 23 integrata). Commit locale sul ramo; **nessun push eseguito**.
- **Decisione D276 (chiude Aperta 30).** Adottata l'architettura **Go server-first**: `internal/core` in puro Go senza CGo con `modernc.org/sqlite`, `cmd/server` (`net/http`, Linux/Docker) come canale primario, `cmd/desktop` su Wails v3 come canale secondario sullo stesso `http.Handler` con `frontend/` condiviso, worker separati per AI locale (ONNX Runtime) e media/RAW lato server. Il codice Rust in `prova/tappa0/` resta fermo come riferimento tecnico e possibile base per il worker AI. Registrata in [docs/INTENZIONI.md](docs/INTENZIONI.md#decisioni).
- **Prototipo EAD archiviato.** Copiato il prototipo approvato di Esplora in [docs/mockup/esplora-ead.html](docs/mockup/esplora-ead.html) (SHA-256 `66399dcd823214d4f8baa9202568e6d8372ec423c1f0ec647ebb7e3752bc869f`, verifica del testo priva di dati personali). I 187 controlli Chrome riferiti nella consegna precedente non sono stati rieseguiti qui.
- **Implementazione Prova 4.1 (`internal/core`).** Creati `go.mod`/`go.sum` (`modernc.org/sqlite v1.64.0`), `internal/core/meta.go` (EXIF JPEG sequenziale senza limite a 256 KB, EXIF TIFF/DNG in streaming `ReadSeeker`, XMP namespace-aware, estrazione indizi di cartella separata da EXIF), `internal/core/inventory.go` (scansione sola lettura, SHA-256 completo, rilevamento duplicati e collisioni senza fusioni automatiche, segnalazione RAW senza sviluppo/preview e JPG senza RAW, conservazione XMP di terzi), `internal/core/store.go` (SQLite WAL versionato con tabelle `contents`, `presences`, `folder_year_clues` indicizzate e query `?1`) e `internal/core/prova41_test.go`.
- **Verifiche riprodotte localmente (`CGO_ENABLED=0 GOPROXY=off`, Go 1.27.4):**
  - `go vet ./...` → ok (`rc=0`).
  - `go test -v -count=1 ./internal/core/...` → **3/3 passati** (`0.465 s`):
    - `TestProva41_InventarioSolaLettura`: 5 presenze / 4 contenuti distinti, 1 gruppo duplicato, 1 collisione omonima a parità di metadati e dimensione, 1 XMP di terzi preservato, `EXPLAIN QUERY PLAN` con `SEARCH ... USING INDEX` su `FindBySHA256` e `FindByUncertainYear`, sorgenti `0444` intatte (SHA-256, dimensione e `mtime_ns` identici prima/dopo).
    - `TestProva41_ControprovaCartellaDataIncerta`: rinominando la cartella del JPG senza data in `2018_o_2019_Berlino_forse`, SHA-256 invariato, `Exif.DateOriginal` rimasto vuoto (`no_exif_date`), indizi di cartella salvati separatamente (`[2018, 2019]`, `has_folder_date_clue`), foto ritrovabile sia per `2018` sia per `2019`, sorgenti intatte.
    - `TestJPEGExifBeyond256KB`: lettura corretta di `Make`/`Model`/`DateOriginal`/`Orientation` e dimensioni `SOF` oltre 300 KB di segmenti APP2.
  - Controllo statico errori: zero `_ =` nei file di produzione `internal/core/*.go`.
  - Controllo privacy sui file nuovi/modificati: nessun riferimento personale o percorso assoluto locale.
- **Non eseguito / mancante:** nessun collaudo su foto reali, nessun server `cmd/server` o UI `cmd/desktop` ancora costruiti, nessuna prova di importazione/riordino fisico (D201), nessun test del codice Rust `prova/tappa0/`, nessuna build Docker/Linux/Windows.
- **Scelte aperte e prossimo passo.** Su Aperta 25 resta da decidere in via definitiva quali indizi di cartella/percorso conservare prima del riordino di D201 (oggi il prototipo estrae anni `1900..2099` e token), come trattare parentele proposte/confermate/rifiutate (D233) e il perimetro del backup del lavoro creativo. Prossimo passo proposto: validare la **Prova 4.1** con l'autore, poi passare alla **Prova 4.2** (copie, scansioni, esportazioni e sviluppi multipli dello stesso scatto) oppure autorizzare commit/PR delle fondamenta Go + D276.

## Consegna 2027-01-02 · Livello 3 ed Esplora

Codex per l'autore sul ramo `codex/decisioni-livello-2`, a partire da `62c3c1e882bc0d47f65cf41bc6e56fcde57d0fd7` (base `main` a `4a9e2f3`, PR 23 integrata). Nessuna PR per questo ramo. Aggiornamento dei soli due documenti su GitHub. La copia locale sul disco esterno non è stata accessibile in questa sessione. Alla ripresa, verificare ramo, commit e modifiche locali prima di allinearla.

### Decisioni e verifiche

- Livelli 1 e 2 conclusi. Livello 3 ricomposto nei cinque ambiti. Le [40 risposte dell'autore](docs/INTENZIONI.md#decisioni) sono in D230–D269. Per 3.10, 3.15 e 3.16 vedere D239, D244 e D245. L'audit progettuale ha individuato rischi e [questioni aperte](docs/INTENZIONI.md#aperte). Le prove del livello 4 restano da eseguire.
- **Esplora, D270–D275.** Approvata la sequenza E → A → D per il clic. Risposta immediata, avanzamento fluido al centro e dissolvenza discreta di sfondo e comandi. La foto rimane frontale, anche alla pressione, e torna al suo posto. Il prototipo autonomo usa 460 ms per aprire e 320 ms per tornare, con nero all'85%. Si torna con clic sulla foto, pulsante o Esc. Le durate sono riferimenti del prototipo. Restano da provare il collage di D186 e la convivenza con doppio clic, zoom e raccolta rapida.
- La consegna del prototipo riferisce 187 controlli in Chrome su macOS con 17 immagini sintetiche. Qui è stato esaminato il sorgente del prototipo. I controlli non sono stati ripetuti. Nessun collaudo nell'app o multipiattaforma, nessuna modifica a codice, SPEC o DESIGN, nessuna build o esecuzione dei test dell'app in questa consegna.
- **Architettura aperta.** Rimangono Rust e Tauri 2. È previsto un confronto separato di metodo su esempi sintetici con Go e Wails. Al momento non ci sono risultati della prova. Valutare fluidità dell'interfaccia, catalogo SQLite, immagini e metadati, inferenza locale, distribuzione su macOS, Windows e Linux e semplicità di manutenzione anche con assistenti IA. Separare il costo della migrazione dal confronto fra prototipi nuovi. Nessuna riscrittura approvata.

### Ripresa · Importare, custodire e ritrovare (D268)

1. **Fase 0, ricognizione in lettura.** Confrontare i risultati disponibili della prova tecnica con il software esistente. In `prova/tappa0/nucleo/src/`, `importa.rs` separa gli scatti senza data e riconosce le importazioni da scheda per modello, data, nome e dimensione. La verifica SHA-256 della copia ha un altro scopo. In `impronta.rs` contano dimensione e primi e ultimi 64 KiB. In `miniature.rs` il nome in cache dipende anche dai metadati del file originale. Verificare identità, assenza del disco e recupero prima di riusare queste parti per la libreria storica. Questi riscontri derivano dalla lettura del codice.
2. **Prova 4.1 proposta, ancora da eseguire.** Come primo incremento si propone un inventario in sola lettura. Usare cinque file fotografici sintetici con quattro contenuti distinti. Preparare un RAW senza sviluppo, un JPG senza data né RAW con una copia identica altrove e due file omonimi a parità di data, modello e dimensione ma con contenuti differenti. Aggiungere un XMP di terzi simulato. Contare tutte le presenze, segnalare la copia, evitare fusioni automatiche e controllare che le sorgenti restino intatte. Come controprova cambiare solo il nome della cartella che suggerisce una data incerta. Resta da decidere quali indizi conservare prima del riordino di D201.
3. **Caso trasversale da conservare.** Una Raccolta contiene la versione 1 in bianco e nero. Mentre si esplora termina l'analisi della versione 2 a colori. Si raccoglie la seconda con altre sette foto e si tenta di salvarne due, inclusa la seconda versione, nella stessa Raccolta. Un arresto interrompe il salvataggio. Alla riapertura manca il disco. Verificare disponibilità delle anteprime, integrità della prima versione, esito effettivo del salvataggio, Carrello, rami, posizione, zoom e vicine. D223 riguarda il salvataggio riuscito. D267 riguarda il recupero dopo incidente.

Prima dello sviluppo, chiarire i punti ancora aperti con l'autore e scegliere il primo intervento con criteri di accettazione, regressione e ripristino. Le consegne che seguono descrivono lo stato alle rispettive date.

## Consegna 2027-01-01 · Progettazione per livelli

- Codex per l'autore, ramo `codex/decisioni-livello-2` da `main` 4a9e2f3 (PR 23 integrata). Il commit 7d1bc5f raccoglie D182–D199 fino a 2.18. La prosecuzione 2.20–2.73 è in [INTENZIONI, D200–D229](docs/INTENZIONI.md#decisioni). Per le rettifiche sulla chiusura dell'app, sul salvataggio parziale e sul passaggio alla bozza vedere D215, D223 e D226.
- Livello 1 concluso. Al livello 2 sono stati attraversati e ricomposti i cinque ambiti. Restano [aperti o rinviati](docs/INTENZIONI.md#aperte) la lettura del Companion, il lavoro interno alla bozza e il portfolio. Ritirate 2.19 e 2.68. Livello 3 ancora da iniziare, a partire dal Patrimonio fotografico, una scelta alla volta nei cinque ambiti prima di passare alle prove.
- Restano valide le consegne tecniche precedenti. Nessuna modifica al software o alla specifica. Prototipo complessivo e sviluppo progressivo per ambiente sono scelte di metodo. Fattibilità, prestazioni, qualità delle associazioni e continuità fra ambienti restano da verificare.

## Consegna 2026-12-29 (thread «Studiare la UX di ricerca e gusto»)
- Stato: ramo `claude/griglia-codice`, da `main` 570e157 (vetro e icona uniti): griglia unica di Cerca e Passata (D166-D168, D171, D174; criteri 26-29). `index.html` non c'è più: la passata è una sezione di `cerca.html`, il suo codice in `gusto.js`
- Checklist:
  - [x] Test del nucleo su Linux (147); interfaccia in Chromium con risposte finte, 60 e 2000 foto, finestra da 700 px
  - [x] App vera su Linux (WebKitGTK) col modello vero, 48 immagini disegnate: passata, proposte, Una alla volta, «Forse», file .xmp, risposte ancora lì dopo la riapertura
  - [x] Review in contesto pulito: 10 rilievi, tutti corretti e rifatti in Chromium; le correzioni non sono state riviste
  - [ ] Prova nell'app vera sul Mac: non fatta, il Mac mini il 29/12 non era utilizzabile
- Non fatto: voci di menu per le risposte (l'app non ha ancora menu suoi); le parole riconosciute della foto nel pannello
- PR 21 unita il 30/12 su richiesta dell'autore
- Prossimo passo: due review indipendenti di UX e interfaccia, una di Gemini e una di Astra (richiesta dell'autore del 30/12): nessuna delle due vede l'altra né le nostre conclusioni; poi si confrontano. Insieme, la prova sul Mac

## Consegna 2026-12-29 (thread «Provare vetro, luce e colore su Archivista»)
- Stato: ramo `claude/vetro`, da `main` 2f2535d. PindotUI 2026.12.15 e aspetto «Vetro» in Cerca, Raccolta e Passata; i gesti non cambiano. Regole in docs/DESIGN.md
- Checklist:
  - [x] Prova in Chromium e WebKitGTK con risposte finte, da 60 a 2000 foto; gesti confrontati con quelli di prima
  - [x] Prova nell'app vera sul Mac mini (29/12): 475 foto nella Passata, nessun fotogramma oltre 33 ms, come `main`; testi leggibili sul vetro, gesti giusti
  - [x] Trascinamento nella Raccolta: non cambiava l'ordine, anche prima del vetro, perché lo intercettava Tauri. Corretto con `dragDropEnabled: false`, provato sul Mac; i file lasciati dal Finder sulla finestra si rifiutano (provato su Linux con eventi finti, sul Mac no)
- Prossimo passo: unire la PR se l'autore approva

## Consegna 2026-12-29 (thread «Disegnare l'icona di Archivista»)
- Stato: ramo `claude/icona-a` su `main`, solo l'icona nuova (D173), nessun codice toccato
- Prossimo passo: unirla se l'autore approva, poi guardarla nel Dock del Mac con la prima versione che la contiene

## Consegna 2026-12-29 (thread «Aggiungere Analizza ad Archivista»)
- Stato: PR 17 unita il 29/12, ramo `claude/analizza`, versione 0.0.4: schermata «Analizza». Provata su Linux e sul Mac mini, su copie. Dettagli nella voce «Tappa 4» qui sotto
- Prossimo passo: il tag `v0.0.4` dall'Air e la prima cartella vera, scelta da lui. Sul Toshiba nessun .xmp senza un suo sì a parte

## Consegna 2026-12-29 (thread «Adeguare l'interfaccia a PindotUI»)
- Stato: ramo `claude/pindot-2026-12-14`, PR 14 unita il 29/12. Libreria alla 2026.12.14 (richiesta dell'autore del 29/12 per tutti i suoi progetti)
- Checklist:
  - [x] Libreria copiata con `strumenti/copia.sh`; nessuna regola dell'app da togliere
  - [x] Tinte di stato della passata: «sì» verde, «dubbio» arancio (prima giallo), «no» senza tinta e senza anello, con la foto attenuata (prima rosa, che ora vale «mancante»)
  - [x] Prova in Chromium e WebKitGTK con risposte finte
  - [ ] Prova nell'app vera sul Mac mini (resta quella del 26/12)
- Prossimo passo: la prova nell'app vera

## Consegna 2026-12-26 (thread «Fare la manutenzione di Archivista») · IN CORSO
- Stato: `main` a 964325a, compila su Mac, Windows e Linux. Dentro: Importa, Cerca con risultati e raccolte, passata delle parole mie, interfaccia su PindotUI 2026.12.10. L'unica versione uscita è la v0.0.1, che ha solo la passata di prova
- Checklist:
  - [x] Tagliando del 26/12: documenti riallineati, consegne vecchie in `docs/log-consegne.md`
  - [ ] Prova dell'interfaccia nuova sul Mac mini: aspetto, scelta con ⌘ e ⇧, trascinamento nella raccolta, clic veri sulla passata («Scrivi» compreso), una scheda finta in Importa. Insieme, i test del nucleo, che GitHub non esegue più sul Mac
  - [x] Aggiornamenti dall'app (D162, PR 13): sezione «Informazioni» dell'Inizio; test del nucleo sul Mac mini passati il 27/12 (114, 0 falliti); esce con la v0.0.2
  - [ ] Aggiornamento vero sul Mac: si vede con la prima versione dopo la v0.0.2
  - [ ] Riconoscimento (PR 12, unita il 29/12): piano della taggazione approvato dall'autore il 29/12, in quattro tappe: la PR 12; modelli scaricati dall'app (PR 16, v0.0.3; i due file nostri sono nella Release `modelli-1`, scaricamento e ripresa provati); prova con darktable; schermata «Analizza» che riconosce e scrive da sola (v0.0.4)
    - **Tappa 4, «Analizza» (PR 17, ramo `claude/analizza`)**: scritta e provata su Linux con l'app vera e i modelli veri, 25 foto di esempio: fermata, ripresa, aiutante chiuso a forza a metà, seconda analisi senza cambiare niente, foto identiche. Provata sul Mac mini su copie: 1,5 s a foto, prima preparazione dei modelli 2-3 minuti, poi mezzo minuto; circa 4 GB di memoria. Con darktable vero una parola tolta resta tolta, un file riscritto dal suo catalogo non toglie niente da Cerca. Con «after edit» darktable riscrive il .xmp già importando la foto (da lì Archivista lo salta come di un altro programma) e può cancellarlo cambiando solo le stelle. Manca la prima cartella vera, che lancia l'autore
    - `nucleo/src/analisi.rs` trova le foto e dà le parole, `scrittura.rs` le mette nei sidecar, comando `cargo run --release -p nucleo --bin analisi -- <modelli> <cartella foto> <risultati.tsv> [--scrivi]`; senza `--scrivi` accanto alle foto non scrive niente; rilanciato riprende
    - Con `--scrivi` salta, come «Scrivi», le foto con un sidecar di un altro programma o con dati propri dentro (`sidecar::motivo_per_saltare`), e dice prima quante e perché. Nessun sidecar di darktable si aggiorna più
    - Che cosa ha messo Archivista sta nel sidecar (`archivista:trovate`, `messe`, `rifiutate`), non nel database: una parola a mano non si toglie, una tolta non torna
    - Provato il 24/12: tutto l'archivio in sola lettura (15.394 foto, 0 errori, circa 1 s l'una); 100 foto a caso controllate dall'autore, 361 parole giuste su 373, 29 mancanti in 25 foto; soglia lasciata a 0,01 (a 0,005 tornano 5 mancanti con 79 parole in più); dizionario con sei voci nuove; Mac e server danno le stesse parole su 436 foto
    - Scrittura provata il 24/12 solo su una copia di 95 foto, prima di questa regola: da rifare
- Già verificato (non rileggere): D118 e D129 sono scritte (`dizionario.rs`); D121 vale per le parole mie e per quelle riconosciute
- Decisioni nuove: D162
- Proposte aperte (in attesa del sì): README per la pagina GitHub; impronta più robusta (due TIFF non compressi, stesse misure, bordo uguale e senza metadati risultano la stessa foto; cambiarla tocca il formato condiviso con FotoTag); se le 100 foto controllate il 24/12 bastano per il criterio 13
- Prossimo passo: la prova sul Mac mini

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
