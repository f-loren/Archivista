# UI — Archivista

- **Profilo:** App (strumento fotografico desktop/web condiviso fra `cmd/server` e futuro `cmd/desktop`)
- **Token:** `frontend/tokens.css`
- **Tema:** Scuro profondo (D272)

## Direzione (D270–D275, D279–D280)
- **Tono:** sobrio, neutro, privo di ornamenti; il colore appartiene esclusivamente alle fotografie.
- **Superficie e luce:** nero profondo (`#000000`), comandi con luce bianca neutra (`#ffffff`), vetro traslucido discreto per testata, pulsante di ritorno, fascia Carrello e dialoghi.
- **Densità:** collage fitto in Esplora (gap `3px`, D186) e griglia 4 px sui pannelli operativi.

## Pattern dei componenti
- **Esplora / EAD (D274):** clic isola la foto frontale al centro (`0°` sempre, anche su pressione), `460ms` apertura / `320ms` chiusura, sfondo in arretramento prospettico con velo nero `85%`. Doppio clic apre un layer associativo con bussola N/S/O/E a comparsa ai bordi (D189–D190).
- **Raccolta rapida (D279):** icona a comparsa in hover/focus nell'angolo della fotografia + tasti `C` (Carrello) e `F` (Flag).
- **Menu contestuale e modali:** `[popover]` nativo per il menu foto; `<dialog>` nativo (`showModal()`, `overscroll-behavior: contain`) per conflitti D277, salvataggio Carrello, versioni, biografia, bussola, bozze e recupero D267.
- **Stati completi:** `empty`, `loading`, `error`, `disabled` e `:focus-visible` su ogni vista.

## Divieti del progetto
- Nessun colore letterale o spaziatura fuori scala in `style.css`.
- Nessuna rotazione/inclinazione (`rotate*`, `skew*`) sull'elemento `#hero` in EAD.
- Nessun `100vh`, nessun `!important`, nessuna animazione di proprietà di layout.
- Nessun uso di emoji al posto di icone SVG.
