// Uso, dalla radice del repository: node strumenti/prova-conti-passata.mjs
// Esegue lo script della pagina vera con DOM e Tauri finti, e guarda cosa arriva a chiudi_parola.
import fs from 'node:fs'; import vm from 'node:vm';
const html = fs.readFileSync(new URL('../prova/tappa0/app/ui/index.html', import.meta.url), 'utf8');
const js = html.match(/<script>\n([\s\S]*?)<\/script>/)[1];
const el = () => new Proxy(function () {}, { get: (t, k) => k in t ? t[k] : k === 'children' ? [] : k === Symbol.toPrimitive ? () => '' : k === 'closest' || k === 'querySelector' ? () => null : k === 'classList' ? { toggle() {}, remove() {} } : k === 'dataset' ? (t.dataset = {}) : () => {}, set: (t, k, v) => (t[k] = v, true) });
const ids = {};
let chiusa;
const invoke = async (c, a) => c === 'registro' ? { esempi: {}, passate: [] } : c === 'proposte' ? (a.si.length >= 3 ? a.candidate : []) : c === 'chiudi_parola' ? (chiusa = a.passata) : c === 'avvio' ? {} : null;
const ctx = { window: { __TAURI__: { core: { invoke, convertFileSrc: (x) => x }, event: { listen() {} } } }, document: { getElementById: (i) => ids[i] ??= el(), createElement: el, addEventListener() {} }, Image: function () { return el(); }, Option: function () { return el(); }, scrollTo() {}, console };
vm.createContext(ctx);
vm.runInContext(js + `;globalThis.prova = async (passi) => {
  foto = [...'abcdefgh'].map((p) => ({ percorso: p, mini: p })); impronteFatte = true; cartellaAperta = 'x';
  passata = { parole: ['calma'], i: 0 }; await apriParola();
  for (const p of 'abc') await giudica(p, 'si'); // tre sì a mano: da qui partono le proposte
  for (const [p, v] of passi) await giudica(p, v);
  await chiudiParola(false);
};`, ctx);
const casi = [
  ['sì su proposta', [['d', 'si']], 1, 1], ['no su proposta', [['d', 'no']], 1, 0],
  ['sì e tolto', [['d', 'si'], ['d', 'si']], 0, 0], ['no e tolto', [['d', 'no'], ['d', 'no']], 0, 0],
  ['sì, tolto, no', [['d', 'si'], ['d', 'si'], ['d', 'no']], 1, 0],
  ['no corretto in sì', [['d', 'no'], ['d', 'si']], 1, 1], ['sì corretto in no', [['d', 'si'], ['d', 'no']], 1, 0],
  ['sì cambiato in dubbio', [['d', 'si'], ['d', 'dubbio']], 0, 0], ['dubbio', [['d', 'dubbio']], 0, 0],
  ['dubbio poi sì', [['d', 'dubbio'], ['d', 'si']], 0, 0], ['non proposta tolta', [['a', 'si']], 0, 0],
];
let rotti = 0;
for (const [n, passi, g, s] of casi) {
  await ctx.prova(passi);
  const ok = chiusa.proposte_giudicate === g && chiusa.proposte_si === s; rotti += !ok;
  console.log(ok ? 'ok ' : 'NO ', n, `giudicate ${chiusa.proposte_giudicate}/${g}, sì ${chiusa.proposte_si}/${s}`);
}
process.exit(rotti ? 1 : 0);
