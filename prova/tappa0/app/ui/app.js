// Ripiego sopra PindotUI (che non si modifica): WebKitGTK, il motore su Linux, non ricalcola `:has(… :empty)`
// quando cambia il testo, e la pastiglia in barra, l'errore di copia e le impronte restano con lo stile di prima.
// Una classe usata anche da app.css obbliga a riconfrontare i selettori sull'elemento e sui figli.
{
  for (const el of document.querySelectorAll('.bar-stato, .avanzamento'))
    new MutationObserver(() => el.classList.toggle('ridisegna')).observe(el, { childList: true, subtree: true, characterData: true });
}
