// «Modelli di riconoscimento» (SPEC §4.11), nell'Inizio e in Analisi: si carica dopo lo script della pagina, che ha `$`, `invoke` e `listen`.
const mb = (b) => Math.max(1, Math.round(b / 1e6));
function cella(testo, classe = '') { return Object.assign(document.createElement('td'), { textContent: testo, className: classe }); }
async function mostraModelli() {
  let s;
  try { s = await invoke('stato_modelli'); }
  catch (e) { $('esitoMod').textContent = String(e); return; }
  $('righeModelli').replaceChildren(...s.modelli.map((m) => {
    const r = document.createElement('tr');
    const nome = Object.assign(document.createElement('th'), { textContent: m.nome, scope: 'row' });
    r.append(nome, cella(m.riconosce), cella(m.licenza), cella(mb(m.byte), 'n'), cella(!m.mancano ? 'Presente' : m.mancano < m.byte ? 'Incompleto' : 'Mancante'));
    return r;
  }));
  const mancano = s.modelli.reduce((t, m) => t + m.mancano, 0);
  $('scaricaMod').hidden = !mancano;
  $('scaricaMod').disabled = s.in_corso;
  $('scaricaMod').textContent = `Scarica (${mb(mancano)} MB)`;
  $('avMod').hidden = !s.in_corso;
  $('esitoMod').textContent = s.in_corso ? 'Scaricamento…' : s.errore ? `Scaricamento non riuscito: ${s.errore}` : '';
  document.dispatchEvent(new CustomEvent('modelli', { detail: { mancano } }));
}
$('scaricaMod').onclick = () => {
  $('scaricaMod').disabled = true;
  $('esitoMod').textContent = 'Scaricamento…';
  $('avMod').removeAttribute('value'); $('avMod').hidden = false;
  invoke('scarica_modelli').catch(async (e) => { await mostraModelli(); $('esitoMod').textContent = String(e); });
};
listen('modelli', (ev) => {
  const [n, t] = ev.payload;
  $('avMod').max = t; $('avMod').value = n;
  $('esitoMod').textContent = `${mb(n)} di ${mb(t)} MB`;
});
listen('modelli-fine', mostraModelli);
mostraModelli();
