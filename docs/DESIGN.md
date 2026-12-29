# DESIGN

L'aspetto è quello di PindotUI (la «Tela»): https://github.com/f-loren/PindotUI. Colori, carattere, misure, pezzi e movimento stanno lì (`DESIGN.md`, `docs/PEZZI.md`, `tokens.json`) e non si ricopiano qui. Versione in uso: `prova/tappa0/app/ui/pindot/VERSIONE`.

## Nell'app
- La libreria è copiata in `app/ui/pindot/` con `strumenti/copia.sh` di PindotUI e **non si modifica**: un difetto o un pezzo che manca si propone nel suo repository (pubblico: senza schermate vere né nomi).
- Le pagine usano `compatta` (app da computer) e caricano `pindot/tema.css`, `pindot/pindot.css`, `app.css`, poi `pindot/pindot.js`.
- `app/ui/app.css` tiene solo ciò che la libreria non ha: la disposizione, il lato delle miniature e dove cade la foto trascinata. Ciò che serve a una pagina sola sta nel suo `<style>`. Niente colori né misure a mano, salvo i contorni di 1-4 px e il lato delle miniature.
- Miniature, scelta con mouse e tasti, parole sopra la foto, taglio, riquadro che resta in alto e ricerca con le parole sono pezzi di PindotUI (`docs/PEZZI.md`): l'app non li riscrive. Aggiunge solo ⌘A ed Esc quando il fuoco è fuori dalla griglia.
- Più gruppi di foto con la stessa scelta (Risultati) stanno in una griglia sola, coi titoli che prendono la riga.
- Due comandi diversi che compaiono nello stesso posto hanno nomi diversi per i lettori di schermo (`aria-label`, i due «Avanti»): il freno al doppio clic di PindotUI guarda il nome.

## Regole dell'app
- Barra: nome della schermata, casa per «Inizio» (⌘0), comandi della schermata. Un solo comando giallo alla volta.
- Testi grigi e piccoli sempre in una scheda, mai sui puntini; anche le miniature stanno in una scheda.
- Miniature: lato minimo 140 px in Importa, Cerca e Raccolta, 168 nella passata (`--mini-lato`). Lo stato si scrive sopra la foto (mai il solo colore).
- Tinte: quelle di stato hanno il significato di PindotUI (verde fatto, arancio attenzione, rosa mancante). Nella passata «sì» è verde, «dubbio» arancio, «no» senza tinta con la foto attenuata. Le tinte di categoria (azzurro, viola, acqua, giallo) oggi non si usano.
- Testi: termine standard e tono neutro, mai colloquiali, niente punto in fondo alle scritte brevi.

## Parole
Inizio · Importa · Cerca · rullino · sessione · Raccolta · Passata · Cartella · Analisi (la schermata), Analizza (il comando) · file .xmp (nell'app non si dice «sidecar»).

## Licenza
PindotUI è AGPL-3.0 (`app/ui/pindot/LICENZA.txt`); Archivista è GPL-3.0, che permette di unire le due (art. 13).
