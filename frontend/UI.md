# UI — Archivista

- **Profilo:** App (strumento fotografico desktop/web condiviso fra `cmd/server` e futuro `cmd/desktop`)
- **Token:** `frontend/tokens.css`
- **Tema:** Scuro profondo (D272)

## Direzione (D270–D275, D279–D280)
- **Tono:** sobrio, museale, neutro; il colore appartiene esclusivamente alle fotografie.
- **Superficie e luce:** nero profondo (`#000000`), tavolo luminoso 2D (`#050507`) con fascio diagonale impalpabile, comandi con luce bianca neutra (`#ffffff`), vetro scuro satinato con bordi incisi da `1px`.
- **Densità:** collage fitto a filo senza cornici bianche in Esplora (gap `3px`, D186); respiro editoriale in Archivio, Ricerca, Raccolte e Bozze.

## Pattern dei componenti
- **Testata flottante a 3 moduli:** brand `Archivista` a sinistra, pillola vetro centrata con indicatore bianco scorrevole (`transform` compositor-only) per i 5 ambienti, capsula di stato con filo di progresso `2px` (`scaleX`) a destra. Nessuna barra piena che tagli le fotografie.
- **Esplora / EAD (D274):** clic isola la foto frontale al centro (`0°` sempre, anche su pressione), `460ms` apertura / `320ms` chiusura, sfondo in arretramento prospettico con velo nero `85%`, bordo inciso `1px` (mai cornice bianca spessa). Doppio clic apre un layer associativo con bussola N/S/O/E a comparsa ai bordi (D189–D190).
- **Raccolta rapida (D279):** icone circolari in vetro a comparsa in hover/focus nell'angolo della fotografia + tasti `C` (Carrello) e `F` (Flag).
- **Pillola Carrello flottante:** centrata in basso in vetro satinato con contatore tabellare animato; espansa mostra strip a proporzioni naturali con dissolvenza laterale e ritorni all'incontro.
- **Archivio · Nastro cronologico:** foto nelle proporzioni reali con dissolvenza verso il nero ai lati, tacchetta verticale `1px` sopra la foto attiva e titolo Baskerville regular + corsivo.
- **Ricerca · Diaframma particellare:** anello monocromatico lento su `#000000` (con tasto pausa WCAG 2.2.2 e statico con `prefers-reduced-motion`), campo vetro centrato e pastiglie `Vincolo` (bordo pieno) / `Indizio` (bordo tratteggiato).
- **Preparazione 2D e Bozze · Sequenza:** piano 2D frontale (mai tavolo 3D inclinato) con zoom indipendente; in Bozze vista `Sequenza` con frecce `<`/`>`, ventaglio di miniature sotto e contatore tabellare.

## Divieti del progetto
- Nessun colore letterale o spaziatura fuori scala in `style.css`.
- Nessuna cornice bianca spessa sulle fotografie in Esplora, Archivio o Preparazione.
- Nessuna rotazione/inclinazione (`rotate*`, `skew*`) sull'elemento `#ead-hero` in EAD.
- Nessun `100vh`, nessun `!important`, nessuna animazione di proprietà di layout.
- Nessun uso di emoji al posto di icone SVG.
