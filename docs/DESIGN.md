# DESIGN

L'aspetto è quello di PindotUI (la «Tela»): https://github.com/f-loren/PindotUI. Colori, carattere, misure, pezzi e movimento stanno lì (`DESIGN.md`, `docs/PEZZI.md`, `tokens.json`) e non si ricopiano qui. Versione in uso: `prova/tappa0/app/ui/pindot/VERSIONE`.

## Nell'app
- La libreria è copiata in `app/ui/pindot/` con `strumenti/copia.sh` di PindotUI e **non si modifica**: un difetto o un pezzo che manca si propone nel suo repository (pubblico: senza schermate vere né nomi).
- Le pagine usano `compatta` (app da computer) e caricano `pindot/tema.css`, `pindot/pindot.css`, `app.css`, poi `pindot/pindot.js`.
- `app/ui/app.css` tiene solo ciò che la libreria non ha: miniature e disposizione. Ciò che serve a una pagina sola sta nel suo `<style>`. Niente colori né misure a mano, salvo i contorni di 1-3 px e il lato delle miniature.
- `app/ui/app.js` è il ripiego per WebKitGTK (Linux), che non ricalcola `:has(… :empty)`: fa ridisegnare la pastiglia in barra e le barre di avanzamento quando cambia il testo.

## Regole dell'app
- Barra: nome della schermata, casa per «Inizio» (⌘0), comandi della schermata. Un solo comando giallo alla volta.
- Testi grigi e piccoli sempre in una scheda, mai sui puntini; anche le miniature stanno in una scheda.
- Miniature: 140 px in Importa, Cerca e Raccolta, 168 nella passata. Scelta: contorno inchiostro. Lo stato si scrive sopra la foto (mai il solo colore).
- Testi: termine standard e tono neutro, mai colloquiali, niente punto in fondo alle scritte brevi.

## Parole
Inizio · Importa · Cerca · rullino · sessione · Raccolta · Passata · Cartella.

## Licenza
PindotUI è AGPL-3.0 (`app/ui/pindot/LICENZA.txt`); Archivista è GPL-3.0, che permette di unire le due (art. 13).
