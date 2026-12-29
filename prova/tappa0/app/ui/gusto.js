// Parole mie: risposte, pannello, «Forse» e passata (SPEC §4.12). Usa la griglia di cerca.html, che si carica prima.
// Una foto si riconosce dall'impronta: la stessa risposta vale in Cerca e nella passata (D166).
const MAX_PAROLE = 7, PROPOSTE = 12, FORSE = 24, SI_MINIMI = 3;
const RISPOSTE = [['si', 'Sì', 'S'], ['dubbio', 'Dubbio', 'D'], ['no', 'No', 'N']];
const SEGNI = { si: ['sì', 'tinta-verde'], dubbio: ['dubbio', 'tinta-arancio'], no: ['no', ''] }; // scritta e tinta sulla foto
const GRUPPI = ['Composizione', 'Luce', 'Colore', 'Resa tecnica', 'Contenuto', 'Atmosfera', 'Uso', 'Da assegnare'];

let mie = [];               // le parole mie: { parola, gruppo, si, dubbi, no }
let mia = null;             // in Cerca, la parola mia se si cerca solo quella
let risposte = new Map();   // impronta → 'si' | 'dubbio' | 'no', per la parola aperta
let forse = [];             // le impronte mostrate sotto «Forse» (o fra le proposte della passata)
let P = null;               // la passata: { parole, i, foto, luogo, vista, ora, nate, celle, dietro }
let riconosciute = new Set(); // in Cerca: trovate dalla voce del dizionario con lo stesso nome della parola mia, senza risposta
let statoForse = '';        // in Cerca: 'pochi' sì, 'carica', 'pronte', 'nessuna'
let annulli = [];           // le ultime risposte, da annullare con ⌘Z
let coda = Promise.resolve(); // le risposte si salvano una dopo l'altra, nell'ordine in cui si danno
let pannelloChiuso = false;

const impostaMie = (l) => { mie = l; };
const leggiMie = async () => impostaMie(await invoke('parole_mie'));
/** Le risposte salvate di una parola. Se intanto se ne dà un'altra si rilegge: quella più nuova non si perde. */
async function leggiRisposte(parola) {
  for (;;) {
    const prima = coda;
    await prima;
    const r = new Map(Object.entries(await invoke('risposte', { parola })));
    if (prima === coda) return r;
  }
}
/** Lascia perdere ricerche e aperture in corso: chi apre un'altra schermata non deve vederle arrivare. */
function fermaRicerche() { clearTimeout(attesa); giro++; }
const piano = (s) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().trim();
/** La parola come è già scritta fra le mie, se c'è: «Calma» e «calma» sono la stessa. */
const comeMia = (p) => mie.find((m) => piano(m.parola) === piano(p))?.parola ?? p.trim();
const erroreParola = (p) => !p.trim() ? 'Scrivi una parola' : /[|,]/.test(p) ? 'Una parola non può contenere «|» o una virgola' : '';
const parolaOra = () => P ? P.parole[P.i] : schermata === 'sCerca' ? mia : null;
const quante = (r) => [...risposte.values()].filter((x) => x === r).length;
const scelte = () => [...new Set([...sel].map((i) => ordine[i]?.impronta).filter(Boolean))];
const imm = (f) => el('img', { src: urlMini(f.mini), alt: f.percorso?.split(/[\\/]/).pop() ?? '' });
const vuoto = (testo) => el('span', { className: 'nota', textContent: testo });

// ---------- la risposta sulla foto ----------
/** Mette sulla miniatura `b` la risposta di adesso, o il tratteggio se è una proposta. */
function segna(b) {
  const imp = ordine[+b.dataset.i]?.impronta, v = risposte.get(imp);
  for (const r in SEGNI) b.classList.toggle(r, r === v);
  b.classList.toggle('usata', v === 'no');
  b.classList.toggle('pr', !v && forse.includes(imp));
  b.querySelector('.pill')?.remove();
  if (v) b.append(el('span', { className: `pill ${SEGNI[v][1]}`, textContent: SEGNI[v][0] }));
}
const segnaTutte = (quali) => { for (const b of document.querySelectorAll(`#${schermata} .miniatura-c > .miniatura`)) if (!quali || quali.has(ordine[+b.dataset.i]?.impronta)) segna(b); };

/** Sì, Dubbio e No; `ora` è la risposta accesa, `poi` riceve quella premuta. */
function tre(ora, poi, { tasti = false, nome = '' } = {}) {
  const d = el('div', { className: 'tre' });
  d.setAttribute('role', 'group');
  d.setAttribute('aria-label', nome);
  for (const [r, testo, tasto] of RISPOSTE) {
    const b = el('button', { type: 'button', textContent: testo, onclick: () => poi(r) });
    b.dataset.r = r;
    b.setAttribute('aria-pressed', ora === r);
    if (tasti) { b.append(el('kbd', { textContent: tasto })); b.setAttribute('aria-keyshortcuts', tasto); }
    d.append(b);
  }
  return d;
}
// i pulsanti sulla foto sono di una cella sola, quella sotto il mouse: con 2000 foto sarebbero 6000
let sopra = null;
function pulsantiSu(c) {
  sopra?.remove();
  sopra = null;
  const b = c?.querySelector('.miniatura'), imp = b && ordine[+b.dataset.i]?.impronta;
  if (!imp || !parolaOra()) return;
  sopra = tre(risposte.get(imp), (r) => rispondi(parolaOra(), [imp], r), { nome: parolaOra() });
  c.append(sopra);
}
document.addEventListener('pointerover', (e) => {
  if (e.pointerType !== 'mouse') return;
  const c = e.target.closest?.('.miniatura-c') ?? null;
  if (c !== (sopra?.parentNode ?? null)) pulsantiSu(c);
});

// ---------- rispondere: la stessa strada dappertutto ----------
function salva(parola, coppie) {
  const p = coda.then(() => invoke('rispondi', { parola, risposte: coppie }));
  coda = p.catch(() => {});
  return p;
}
/** Porta a schermo delle risposte già date o annullate. */
function mostraRisposte(parola, coppie) {
  if (parola !== parolaOra()) return;
  for (const [imp, r] of coppie) r ? risposte.set(imp, r) : risposte.delete(imp);
  segnaTutte(new Set(coppie.map(([i]) => i)));
  const ora = sopra && risposte.get(ordine[+sopra.parentNode.querySelector('.miniatura').dataset.i]?.impronta);
  for (const b of sopra?.children ?? []) b.setAttribute('aria-pressed', b.dataset.r === ora);
  if (P) contaPassata(); else contaMie();
}
/** Risponde a `parola` su una o più foto. Su una sola, la stessa risposta di nuovo la toglie. Dice se ora c'è una risposta. */
async function rispondi(parola, impronte, valore, commuta = true) {
  const aperta = parola === parolaOra();
  let prima = risposte;
  if (!aperta) {
    prima = await leggiRisposte(parola);
  }
  const nuovo = commuta && impronte.length === 1 && prima.get(impronte[0]) === valore ? null : valore;
  const coppie = impronte.map((i) => [i, nuovo]), indietro = impronte.map((i) => [i, prima.get(i) ?? null]);
  const passata = P;
  if (aperta && P) for (const i of impronte) if (forse.includes(i) && !prima.has(i)) P.nate.add(i); // criterio 23
  mostraRisposte(parola, coppie);
  const gesto = { parola, indietro };
  annulli.push(gesto);
  const fatto = salva(parola, coppie).then(leggiMie);
  fatto.then(() => { if (!aperta) disegnaPannello(); }, (e) => {
    annulli = annulli.filter((g) => g !== gesto);
    mostraRisposte(parola, indietro);
    disegnaPannello();
    avviso(`Risposta non salvata: ${e}`);
  });
  if (P?.vista !== 'una') avviso(`${parola}: ${nuovo ? SEGNI[nuovo][0] : 'risposta tolta'}${impronte.length > 1 ? ` a ${impronte.length} foto` : ''}`, () => annulla(gesto));
  disegnaPannello();
  if (aperta) fatto.then(() => { if (passata === P && parola === parolaOra()) return nuoveProposte(impronte[0]); }).catch(() => {});
  return !!nuovo;
}
/** Rimette le risposte di prima dell'ultimo gesto, o di quello dato. */
async function annulla(gesto = annulli.at(-1)) {
  if (!gesto || !annulli.includes(gesto)) return;
  annulli = annulli.filter((g) => g !== gesto);
  if (P?.vista === 'una' && gesto.parola === parolaOra()) P.ora = gesto.indietro[0][0];
  mostraRisposte(gesto.parola, gesto.indietro);
  if (P?.vista === 'una') disegnaUna();
  if (gesto.parola !== parolaOra()) avviso(`${gesto.parola}: risposta annullata`); // a schermo non si vedrebbe
  disegnaPannello();
  try { await salva(gesto.parola, gesto.indietro); await leggiMie(); disegnaPannello(); }
  catch (e) { avviso(`Annullamento non salvato: ${e}`); }
}
/** Le proposte restano ferme finché non sono tutte giudicate (D171); poi, da 3 sì, ne arrivano di nuove. */
async function nuoveProposte(ultima) {
  if (forse.some((i) => !risposte.has(i)) || quante('si') < SI_MINIMI) return;
  if (P) { if (P.foto.some((f) => !risposte.has(f.impronta))) await aggiornaProposte(ultima); }
  else if (statoForse === 'pochi' || statoForse === 'pronte') await aggiornaForse();
}
// dopo una risposta da tastiera si passa alla prossima foto senza risposta
function prossima() {
  const n = ordine.length, da = [...sel][0] ?? -1;
  for (let k = 1; k < n; k++) {
    const i = (da + k) % n;
    if (risposte.has(ordine[i].impronta)) continue;
    sel = new Set([i]);
    segnaScelte();
    const b = document.querySelector(`#${schermata} .miniatura[data-i="${i}"]`);
    b?.focus({ preventScroll: true });
    b?.scrollIntoView({ block: 'nearest' });
    return;
  }
}

// ---------- il pannello ----------
let giroP = 0;
async function disegnaPannello() {
  const p = $('pannello'), w = parolaOra(), imp = scelte(), mio = ++giroP;
  if (!imp.length) pannelloChiuso = false;
  const via = schermata === 'sRaccolta' || P?.vista === 'una' || (!w && (!imp.length || pannelloChiuso));
  document.body.classList.toggle('con-parola', !!w && !via);
  p.hidden = via;
  if (via) { p.replaceChildren(); return; }
  if (!w) mettiDiLato(p); else p.classList.remove('a-sinistra');
  // ciò che si sta scrivendo in «Parola mia» resta: il pannello si rifà a ogni risposta
  const attivo = p.contains(document.activeElement) ? document.activeElement : null;
  if (attivo?.id === 'altraParola' && p.dataset.foto === imp.join()) return;
  const dove = attivo && [...p.querySelectorAll('button, select, input')].indexOf(attivo), stesse = p.dataset.foto === imp.join();
  const rimettiFuoco = () => { if (attivo && stesse) p.querySelectorAll('button, select, input')[dove]?.focus({ preventScroll: true }); };
  p.dataset.foto = imp.join();
  const nome = imp.length === 1 ? 'Foto' : plurale(imp.length, 'foto', 'foto');
  if (!imp.length) { p.replaceChildren(...schedaParola(w)); rimettiFuoco(); return; }
  const capo = el('div', { className: 'capo' }, el('h2', { className: 'scheda-t', textContent: nome }));
  if (!w) {
    const x = el('button', { type: 'button', className: 'btn ib nudo piccolo', onclick: () => { pannelloChiuso = true; disegnaPannello(); } }, icona('x', 'ic-piccola'));
    x.setAttribute('aria-label', 'Chiudi');
    capo.append(x);
  }
  const uguale = imp.every((i) => risposte.get(i) === risposte.get(imp[0])) ? risposte.get(imp[0]) : null;
  const somiglia = el('div', { className: 'blocco', hidden: true }), altre = el('div', { className: 'blocco', hidden: true });
  p.replaceChildren(capo,
    ...(w ? [el('div', { className: 'blocco' }, el('h3', { textContent: w }), tre(uguale, (r) => rispondi(w, imp, r), { tasti: true, nome: w }))] : []),
    somiglia, altre, schedaAltra(imp, w));
  rimettiFuoco();
  if (imp.length > 1) return;
  try {
    // perché una proposta: i sì a cui somiglia di più (D171)
    const [vicini, sue] = await Promise.all([
      w && forse.includes(imp[0]) && !risposte.has(imp[0]) ? invoke('simili', { parola: w, impronta: imp[0] }) : [],
      invoke('risposte_foto', { impronta: imp[0] })]);
    if (mio !== giroP) return;
    if (vicini.length) { somiglia.append(el('h3', { textContent: 'Somiglia a questi sì' }), el('div', { className: 'simili' }, ...vicini.map(imm))); somiglia.hidden = false; }
    const resto = sue.filter(([x]) => x !== w);
    if (resto.length) {
      altre.append(el('h3', { textContent: 'Parole mie' }), el('div', { className: 'pillole' },
        ...resto.map(([x, r]) => el('span', { className: `pill ${SEGNI[r][1]}`, textContent: `${x} · ${SEGNI[r][0]}` }))));
      altre.hidden = false;
    }
  } catch (e) { errore(e); }
}
// senza una parola aperta il pannello va e viene con la scelta: si mette dove non copre la foto scelta
function mettiDiLato(p) {
  const b = document.querySelector(`#${schermata} .miniatura[aria-pressed=true]`);
  p.classList.toggle('a-sinistra', !!b && b.getBoundingClientRect().right > innerWidth - 360);
}
/** Nessuna foto scelta: la parola aperta, i suoi conti e il suo gruppo (D168). */
function schedaParola(w) {
  const m = mie.find((x) => x.parola === w), gruppo = m?.gruppo ?? 'Da assegnare';
  const s = el('select', { className: 'inp', id: 'gruppo' }, ...GRUPPI.map((g) => new Option(g, g, g === gruppo, g === gruppo)));
  s.onchange = async () => {
    try { await coda; await invoke('assegna_gruppo', { parola: w, gruppo: s.value }); await leggiMie(); }
    catch (e) { errore(e); s.value = gruppo; }
  };
  return [el('h2', { className: 'scheda-t', textContent: w }),
    el('p', { className: 'num', textContent: contiDi(quante) }),
    el('div', { className: 'blocco' }, el('label', { className: 'fld-l', htmlFor: 'gruppo', textContent: 'Gruppo' }), s),
    el('p', { className: 'nota', textContent: 'Seleziona una o più foto e rispondi con S, D o N, oppure usa i pulsanti sulla foto. ⌘Z annulla' })];
}
const contiDi = (n) => `${n('si')} sì · ${plurale(n('dubbio'), 'dubbio', 'dubbi')} · ${n('no')} no`;
/** Rispondere a un'altra parola mia, o a una nuova, sulle foto scelte. */
function schedaAltra(imp, w) {
  const campo = el('input', { className: 'inp', id: 'altraParola', autocomplete: 'off' }), err = el('p', { className: 'errore' });
  campo.setAttribute('list', 'elencoMie');
  err.setAttribute('role', 'alert');
  const da = async (r) => {
    err.textContent = erroreParola(campo.value);
    if (err.textContent) return campo.focus();
    const parola = comeMia(campo.value);
    campo.value = '';
    try { await rispondi(parola, imp, r, false); } catch (e) { errore(e); }
  };
  return el('div', { className: 'blocco' },
    el('label', { className: 'fld-l', htmlFor: 'altraParola', textContent: w ? 'Altra parola mia' : 'Parola mia' }), campo,
    el('datalist', { id: 'elencoMie' }, ...mie.map((m) => new Option(m.parola))),
    tre(null, da, { nome: 'Risposta alla parola mia' }), err);
}

// ---------- Cerca: una parola mia e «Forse» ----------
function contaMie() {
  if (!mia || blocco) return;
  const altre = [...riconosciute].filter((i) => !risposte.has(i)).length;
  $('conta').textContent = plurale(quante('si'), 'foto confermata', 'foto confermate') + (altre ? ` · ${plurale(altre, 'riconosciuta', 'riconosciute')}` : '');
  const n = forse.filter((i) => !risposte.has(i)).length;
  $('aForse').hidden = !n;
  $('aForse').textContent = `Forse · ${n}`;
}
/** Sotto le confermate, le foto di tutto l'archivio più vicine agli esempi. `mio`: il giro della ricerca. */
async function caricaForse(mio) {
  forse = [];
  const dice = el('span', { className: 'nota', role: 'status' }), ancora = el('button', { type: 'button', className: 'btn piccolo', textContent: 'Aggiorna proposte', onclick: () => aggiornaForse() });
  const testa = el('div', { className: 'gruppo-t', id: 'forseT' }, el('h2', { className: 'scheda-t', textContent: 'Forse' }), dice), g = libere([]);
  g.id = 'forseG';
  $('gruppi').append(testa, g);
  const si = quante('si');
  statoForse = si < SI_MINIMI ? 'pochi' : 'carica';
  if (si < SI_MINIMI) { dice.textContent = `Servono ${SI_MINIMI} sì, ora ${si}`; return; }
  dice.textContent = 'Ricerca delle foto simili…';
  let foto;
  try { foto = await invoke('forse', { parola: mia, quante: FORSE, escluse: ordine.map((f) => f.impronta) }); }
  catch (e) { if (mio === giro) { statoForse = 'nessuna'; dice.textContent = `Non disponibili: ${e}`; } return; }
  if (mio !== giro) return;
  statoForse = foto.length ? 'pronte' : 'nessuna';
  foto = foto.filter((f) => f.mini && !risposte.has(f.impronta)); // si può aver risposto intanto, sulla stessa foto
  if (!foto.length) { dice.textContent = 'Nessuna foto simile fra quelle analizzate senza risposta'; return; }
  forse = foto.map((f) => f.impronta);
  dice.textContent = `Foto simili ai sì di «${mia}»`;
  testa.append(ancora);
  g.append(...foto.map((f) => { ordine.push(f); return cella(f, ordine.length - 1); }));
  contaMie();
  comandi();
}
/** Rifà la ricerca: i sì passano fra le confermate e arrivano proposte nuove. Il titolo «Forse» resta dov'era. */
async function aggiornaForse() {
  const w = mia, prima = $('forseT').getBoundingClientRect().top;
  await coda;
  if (P || schermata !== 'sCerca' || mia !== w) return; // intanto si è aperto altro
  await aggiorna();
  if ($('forseT') && scrollY) scrollBy({ top: $('forseT').getBoundingClientRect().top - prima, behavior: 'instant' });
}
$('aForse').onclick = () => $('forseT')?.scrollIntoView({ block: 'center' });

// ---------- Cerca, campo vuoto ----------
const pastiglia = (testo, n) => el('button', { type: 'button', className: 'pill', onclick: () => cercaParola(testo) }, `${testo} `, el('span', { className: 'num nota', textContent: n }));
/** Mette la parola nel campo come confermata (D136). */
function cercaParola(p) {
  $('testo').value = [testoIntero(), p].filter(Boolean).join(', ');
  aggiorna();
  $('testo').focus();
}
function mostraMie() {
  $('mie').replaceChildren(...mie.length ? mie.map((m) => pastiglia(m.parola, m.si)) : [vuoto('Nessuna parola')]);
}
const PRIME = 8;
let alberoLetto = null; // si conta una volta sola: con un archivio grande sono secondi, e le parole riconosciute cambiano solo con Analizza
async function mostraAlbero(mio) {
  let rami;
  try { rami = await (alberoLetto ??= invoke('albero')); }
  catch (e) { alberoLetto = null; if (mio === giro) $('albero').replaceChildren(el('div', { className: 'card pieno errore', textContent: String(e) })); return; }
  if (mio !== giro) return;
  if (!rami.length) { $('albero').replaceChildren(nessuno('Nessuna parola · «Analizza», dall\'Inizio, le trova')); return; }
  $('albero').replaceChildren(el('div', { className: 'card pieno pila' }, ...rami.map((r) => {
    const voci = el('div', { className: 'pillole' }, pastiglia(r.nome, r.foto), ...r.voci.slice(0, PRIME).map(([v, n]) => pastiglia(v, n)));
    const resto = r.voci.slice(PRIME);
    if (resto.length) {
      const b = el('button', { type: 'button', className: 'btn piccolo', textContent: `Altre ${resto.length}` });
      b.setAttribute('aria-label', `Altre ${resto.length} parole di «${r.nome}»`);
      b.onclick = () => { const nuove = resto.map(([v, n]) => pastiglia(v, n)); b.replaceWith(...nuove); nuove[0].focus(); };
      voci.append(b);
    }
    return el('div', { className: 'blocco' }, el('h3', { textContent: r.nome[0].toUpperCase() + r.nome.slice(1) }), voci);
  })));
}
$('scrivi').onclick = async () => {
  $('esito').textContent = 'Scrittura…';
  $('scrivi').disabled = true;
  try {
    await coda;
    const e = await invoke('scrivi_sidecar');
    $('esito').textContent = `File .xmp creati ${e.creati}, aggiornati ${e.aggiornati}` +
      Object.entries(e.saltati).map(([motivo, foto]) => `, saltate ${foto.length} che ${motivo}`).join('') +
      (e.errori.length ? `, errori ${e.errori.length}: ${e.errori[0]}` : '');
  } catch (e) { $('esito').textContent = `Errore: ${e}`; }
  $('scrivi').disabled = false;
};

// ---------- una cartella qualsiasi ----------
/** Apre le foto di una cartella nella griglia di Cerca; in alto a destra quante, e quante miniature al secondo. */
async function apriCartella(cartella) {
  const mio = ++giro;
  $('stato').textContent = 'Creazione delle miniature…';
  const e = await invoke('apri', { cartella });
  if (mio !== giro) return null;
  const v = e.al_secondo;
  $('stato').textContent = plurale(e.foto.length, 'foto', 'foto') +
    (v ? ` · ${v.toLocaleString('it', { maximumFractionDigits: v < 10 ? 1 : 0 })} foto/s` : '') +
    (e.errori.length ? ` · ${plurale(e.errori.length, 'errore', 'errori')}: ${e.errori[0]}` : '');
  $('vuoto').hidden = $('sessioni').hidden = true;
  azzeraScelte();
  blocco = { cartella };
  daFinire = false;
  mia = null;
  mostraRisultati({ gruppi: e.foto.length ? [{ cartella, nome: cartella.split(/[\\/]/).filter(Boolean).pop() ?? cartella, foto: e.foto }] : [], totale: e.foto.length });
  return e;
}
$('passaCartella').onclick = async () => {
  try {
    const c = await invoke('scegli_cartella', { titolo: 'Cartella della passata' });
    if (c && (await apriCartella(c))?.foto.length) await apriNuova();
  } catch (e) { errore(e); }
};

// ---------- Passata: inizio ----------
const luogoOra = () => schermata === 'sRaccolta' ? `Raccolta: ${aperta.raccolta.nome}` : blocco ? blocco.cartella : `Cerca: ${testoIntero()}`;
let daPassare = null; // { foto, luogo }: ciò che era mostrato quando si è premuto «Passata…»
async function apriNuova() {
  const viste = new Set(); // la stessa foto in due posti si giudica una volta
  const foto = ordine.filter((f, i) => f.mini && (sel.size < 2 || sel.has(i)) && !viste.has(f.impronta) && viste.add(f.impronta));
  if (!foto.length) return;
  daPassare = { foto, luogo: luogoOra() };
  try {
    const [gia] = await Promise.all([invoke('passate', { luogo: daPassare.luogo }), leggiMie()]);
    $('nuovaD').textContent = `${plurale(foto.length, 'foto', 'foto')}${sel.size > 1 ? (foto.length === 1 ? ' selezionata' : ' selezionate') : ''} · ${daPassare.luogo}`;
    $('nuoveParole').value = mia ?? '';
    $('erroreNuova').textContent = '';
    $('usate').hidden = !mie.length;
    $('usateP').replaceChildren(...mie.map((m) => el('button', { type: 'button', className: 'pill', textContent: m.parola,
      onclick: () => { $('nuoveParole').value = [...new Set([...paroleScritte(), m.parola])].join(', '); } })));
    $('giaPassate').replaceChildren(...gia.length ? [tabella(gia)] : []);
    $('nuova').showModal();
    $('nuoveParole').focus();
  } catch (e) { errore(e); }
}
const paroleScritte = () => { const viste = new Set(); return $('nuoveParole').value.split(',').map((p) => p.trim()).filter(Boolean).map(comeMia).filter((p) => !viste.has(piano(p)) && viste.add(piano(p))); };
function tabella(righe) {
  const t = el('table', { className: 'tab' }, el('caption', { id: 'capPassate', textContent: 'Passate su queste foto' }), el('tbody', {}, ...righe.map((p) => {
    const th = el('th', { scope: 'row', textContent: p.parola });
    return el('tr', {}, th, ...[p.data + (p.interrotta ? ' · interrotta' : ''), `${p.si} sì, ${p.no} no`,
      p.proposte_giudicate ? `proposte giuste ${p.proposte_si} su ${p.proposte_giudicate}` : ''].map((x) => el('td', { textContent: x })));
  })));
  const scorre = el('div', { className: 'tab-w', tabIndex: 0 }, t);
  scorre.setAttribute('role', 'region');
  scorre.setAttribute('aria-labelledby', 'capPassate');
  return scorre;
}
$('passa').onclick = apriNuova;
$('noNuova').onclick = () => $('nuova').close();
$('siNuova').onclick = async (e) => {
  if (e.pindotDoppio) return;
  const parole = paroleScritte();
  $('erroreNuova').textContent = !parole.length ? 'Scrivi almeno una parola' : parole.length > MAX_PAROLE ? `Al massimo ${MAX_PAROLE} parole, ora ${parole.length}`
    : parole.some((p) => p.includes('|')) ? 'Le parole non possono contenere «|»' : '';
  if ($('erroreNuova').textContent) return;
  $('nuova').close();
  chiudiAggiungi();
  fermaRicerche();
  annulli = [];
  $('stato').textContent = '';
  P = { ...daPassare, parole, i: 0, vista: 'griglia', ora: null, nate: new Set(), celle: new Map(), pronte: false, chiede: '', dopo: false,
    dietro: { schermata, ordine, sel, risposte, forse, y: scrollY } };
  document.querySelector('[name=vista][value=griglia]').checked = true;
  $('una').hidden = true;
  mostraSchermata('sPassata');
  prepara(P);
  try { await apriParola(0); } catch (x) { errore(x); }
};

/** Le impronte SigLIP delle foto della passata: finché non ci sono si può già rispondere, mancano solo le proposte. */
async function prepara(passata) {
  const dice = (t) => { if (P === passata) { $('preparazione').textContent = t; $('avPreparazione').hidden = true; } };
  dice('');
  try {
    const senza = await invoke('impronte', { foto: passata.foto.map((f) => [f.impronta, f.percorso]) });
    if (P !== passata) return;
    passata.pronte = true;
    dice(senza ? `${plurale(senza, 'foto', 'foto')} fuori dalle proposte: impronta non calcolata` : '');
    await nuoveProposte();
  } catch (e) { dice(`Proposte non disponibili: ${e}`); }
}
window.__TAURI__.event.listen('impronte', (e) => {
  if (!P || P.pronte) return;
  const [n, tot] = e.payload, b = $('avPreparazione');
  $('preparazione').textContent = `Preparazione delle proposte: ${n} di ${tot}`;
  b.hidden = false; b.max = tot; b.value = n;
});

// ---------- Passata: una parola ----------
async function apriParola(i) {
  const w = P.parole[i], date = await leggiRisposte(w);
  P.i = i; // solo adesso: fino a qui lo schermo e i tasti sono della parola di prima
  risposte = date;
  annulli = []; // ⌘Z non deve toccare una parola già chiusa, che non si vede più
  pulsantiSu(null);
  forse = [];
  sel = new Set();
  P.nate = new Set();
  P.ora = null;
  $('parola').textContent = w;
  $('serie').replaceChildren(...P.parole.length < 2 ? [] : [`${P.i + 1} di ${P.parole.length}`, ...P.parole.map((p, i) => {
    const s = el('span', { textContent: p });
    if (i === P.i) s.setAttribute('aria-current', 'step');
    return s;
  })]);
  $('dopo').textContent = P.i < P.parole.length - 1 ? 'Parola successiva' : 'Concludi';
  scrollTo(0, 0);
  disegnaPassata();
  nuoveProposte().catch(errore); // possono metterci minuti: intanto si risponde
}
function contaPassata() {
  const n = (r) => P.foto.filter((f) => risposte.get(f.impronta) === r).length, si = quante('si');
  $('conti').textContent = `${contiDi(n)} · ${P.foto.filter((f) => !risposte.has(f.impronta)).length} da decidere` + (si < SI_MINIMI ? ` · proposte da ${SI_MINIMI} sì` : '');
  if ($('nProposte')) $('nProposte').textContent = `· ${forse.filter((i) => !risposte.has(i)).length}`;
}
/** Proposte in testa, poi le altre. Le celle si riusano: il fuoco e la scelta restano sulle loro foto. */
function disegnaPassata() {
  const scelteOra = new Set(scelte()), fuoco = document.activeElement?.closest?.('#grigliaP .miniatura');
  const per = new Map(P.foto.map((f) => [f.impronta, f]));
  const prime = forse.map((i) => per.get(i)), altre = P.foto.filter((f) => !forse.includes(f.impronta));
  ordine = [...prime, ...altre];
  sel = new Set(ordine.flatMap((f, i) => scelteOra.has(f.impronta) ? [i] : []));
  const celle = ordine.map((f, i) => {
    let c = P.celle.get(f.impronta);
    if (!c) P.celle.set(f.impronta, c = cella(f, i));
    c.firstChild.dataset.i = i;
    segna(c.firstChild);
    return c;
  });
  const testa = el('div', { className: 'gruppo-t', id: 'proposteT' }, el('h2', { className: 'scheda-t' }, 'Proposte ', el('span', { className: 'nota num', id: 'nProposte' })),
    el('span', { className: 'nota', textContent: 'Foto simili ai sì' }), el('button', { type: 'button', className: 'btn piccolo', textContent: 'Aggiorna proposte', onclick: () => aggiornaProposte() }));
  riempiGriglia($('grigliaP'), [
    ...prime.length ? [testa, libere(celle.slice(0, prime.length))] : [],
    ...altre.length ? [titoloGruppo(prime.length ? 'Altre foto' : 'Foto', altre.length), libere(celle.slice(prime.length))] : []]);
  fuoco?.focus({ preventScroll: true });
  $('grigliaP').hidden = P.vista === 'una';
  $('una').hidden = P.vista !== 'una';
  contaPassata();
  segnaScelte();
  if (P.vista === 'una') disegnaUna();
}
/** Chiede le proposte e le mette in testa. `ultima`: la foto appena giudicata, che resta sotto gli occhi. */
async function aggiornaProposte(ultima) {
  const passata = P, w = parolaOra();
  if (P.chiede === w) { P.dopo = true; return; } // una richiesta alla volta, se no la seconda cambierebbe le proposte appena mostrate
  P.chiede = w;
  P.dopo = false;
  try { await mettiProposte(passata, w, ultima); }
  finally { if (passata.chiede === w) passata.chiede = ''; }
  if (P === passata && w === parolaOra() && P.dopo && !forse.length) { P.dopo = false; await nuoveProposte(ultima); }
}
async function mettiProposte(passata, w, ultima) {
  await coda;
  let nuove;
  try { nuove = await invoke('proposte', { parola: w, candidate: P.foto.map((f) => f.impronta), quante: PROPOSTE }); }
  catch (e) { if (P === passata) $('preparazione').textContent = `Proposte non disponibili: ${e}`; return; }
  if (P !== passata || w !== parolaOra()) return;
  nuove = nuove.filter((i) => !risposte.has(i)); // giudicate mentre arrivavano
  if (!nuove.length && !forse.length) return;
  // si guardava una proposta (o il comando in testa): resta fermo il titolo; se no la foto giudicata
  const ancora = () => (ultima && !forse.includes(ultima) && P.celle.get(ultima)) || $('proposteT');
  const a = ancora(), y = a?.getBoundingClientRect().top;
  forse = nuove;
  disegnaPassata();
  const b = a?.isConnected ? a : $('proposteT');
  if (y !== undefined && b && scrollY) scrollBy({ top: b.getBoundingClientRect().top - y, behavior: 'instant' });
}

// ---------- Passata: una alla volta ----------
for (const r of document.querySelectorAll('[name=vista]')) r.onchange = () => {
  if (!P) return;
  if (!r.matches(':focus-visible')) r.blur(); // dopo un clic le frecce sono delle foto, non della scelta
  P.vista = r.value;
  if (r.value === 'una') P.ora = scelte()[0] ?? null;
  else sel = new Set(ordine.flatMap((f, i) => f.impronta === P.ora ? [i] : []));
  disegnaPassata();
  if (r.value === 'griglia') document.querySelector('#grigliaP .miniatura[aria-pressed=true]')?.scrollIntoView({ block: 'center' });
  else scrollTo(0, 0);
};
const primaSenza = () => ordine.find((f) => !risposte.has(f.impronta))?.impronta;
const VICINE = 9; // quante foto ai due lati nella pellicola
let giroU = 0;
async function disegnaUna() {
  const mio = ++giroU, w = parolaOra();
  P.ora ??= primaSenza() ?? ordine[0].impronta;
  const i = Math.max(0, ordine.findIndex((f) => f.impronta === P.ora)), f = ordine[i], v = risposte.get(f.impronta);
  const img = $('foto1');
  img.src = urlMini(f.mini);
  img.alt = f.percorso.split(/[\\/]/).pop();
  const fuoco = document.activeElement, risposta = $('tre1').contains(fuoco) && fuoco.dataset.r, pellicola = $('pellicola').contains(fuoco);
  $('tre1').replaceWith(Object.assign(tre(v, rispondiUna, { tasti: true, nome: w }), { id: 'tre1' }));
  $('annulla1').disabled = annulli.at(-1)?.parola !== w;
  // il fuoco resta sui comandi: se cade sulla pagina, l'Invio dopo chiude la parola
  if (risposta) $('tre1').querySelector(`[data-r=${risposta}]`).focus();
  else if (fuoco === $('annulla1') && fuoco.disabled) $('tre1').firstChild.focus();
  $('dove1').textContent = `${i + 1} di ${ordine.length}${primaSenza() ? '' : ' · tutte con una risposta'}`;
  $('simili1').replaceChildren();
  const da = Math.max(0, Math.min(i - VICINE, ordine.length - 1 - VICINE * 2));
  $('pellicola').replaceChildren(...ordine.slice(da, da + VICINE * 2 + 1).map((x, k) => {
    const r = risposte.get(x.impronta), b = el('button', { type: 'button', className: r ?? '', onclick: () => { P.ora = x.impronta; disegnaUna(); } }, Object.assign(imm(x), { alt: '' }));
    b.setAttribute('aria-label', `Foto ${da + k + 1}${r ? `, ${SEGNI[r][0]}` : ''}`);
    if (da + k === i) b.setAttribute('aria-current', 'true');
    return b;
  }));
  const qui = $('pellicola').querySelector('[aria-current]');
  if (pellicola) qui.focus({ preventScroll: true });
  $('pellicola').scrollLeft = qui.offsetLeft - ($('pellicola').clientWidth - qui.offsetWidth) / 2;
  if (!v && forse.includes(f.impronta)) invoke('simili', { parola: w, impronta: f.impronta })
    .then((s) => { if (mio === giroU && s.length) $('simili1').replaceChildren(vuoto('Proposta, somiglia a'), ...s.map(imm)); }, () => {});
  try {
    const grande = await invoke('grande', { percorso: f.percorso });
    if (mio !== giroU) return;
    const pronta = new Image();
    pronta.onload = () => { if (mio === giroU) img.src = pronta.src; };
    pronta.src = urlMini(grande);
    const poi = ordine[(i + 1) % ordine.length]; // si prepara la prossima
    invoke('grande', { percorso: poi.percorso }).catch(() => {});
  } catch { /* resta la miniatura */ }
}
async function rispondiUna(r) {
  const imp = P.ora;
  const data = rispondi(parolaOra(), [imp], r); // la risposta è già a schermo: il salvataggio va avanti da sé
  if (risposte.has(imp)) {
    const i = ordine.findIndex((f) => f.impronta === imp);
    P.ora = [...ordine.slice(i + 1), ...ordine.slice(0, i)].find((f) => !risposte.has(f.impronta))?.impronta ?? imp;
  }
  disegnaUna();
  await data;
}
const spostaUna = (d) => { const i = ordine.findIndex((f) => f.impronta === P.ora) + d; if (ordine[i]) { P.ora = ordine[i].impronta; disegnaUna(); } };
$('annulla1').onclick = () => annulla();

// ---------- Passata: fine ----------
async function chiudiParola(interrotta) {
  await coda;
  const n = (r) => P.foto.filter((f) => risposte.get(f.impronta) === r).length;
  // le proposte giudicate: nate con un sì o un no mentre erano proposte; il dubbio non conta (criterio 23)
  const nate = [...P.nate].map((i) => risposte.get(i));
  await invoke('chiudi_parola', { passata: {
    cartella: P.luogo, parola: parolaOra(), data: new Date().toLocaleDateString('sv'), viste: P.foto.length, si: n('si'), no: n('no'),
    proposte_giudicate: nate.filter((r) => r === 'si' || r === 'no').length, proposte_si: nate.filter((r) => r === 'si').length, interrotta } });
}
/** Torna alle foto di prima, dov'erano (D171). */
function tornaIndietro() {
  const d = P.dietro;
  P = null;
  annulli = [];
  $('grigliaP').replaceChildren();
  mostraSchermata(d.schermata);
  ({ ordine, sel, risposte, forse } = d);
  segnaScelte();
  comandi();
  scrollTo({ top: d.y, behavior: 'instant' });
  // le risposte di una parola mia aperta in Cerca possono essere cambiate
  if (d.schermata === 'sCerca' && (mia || daFinire)) aggiorna();
}
// un'azione alla volta: un doppio clic non chiude due volte la stessa parola né ne salta una
let occupato = false;
const unaVolta = (f) => async (ev) => {
  if (occupato || ev?.pindotDoppio || !P) return;
  occupato = true;
  $('dopo').disabled = $('fine').disabled = true;
  try { await f(); } catch (e) { errore(`Passata non salvata: ${e}`); }
  finally { occupato = false; $('dopo').disabled = $('fine').disabled = false; }
};
const dopo = unaVolta(async () => {
  await chiudiParola(false);
  if (P.i === P.parole.length - 1) return finita();
  await apriParola(P.i + 1);
});
const fine = unaVolta(async () => { await chiudiParola(true); finita(); });
function finita() { tornaIndietro(); avviso('Passata terminata: risposte salvate nell\'app, file invariati'); }
$('dopo').onclick = dopo;
$('fine').onclick = fine;
/** All'Inizio: una passata aperta si chiude come interrotta, se no la sua riga si perderebbe. */
async function vaiInizio() {
  if (P) { await fine(); if (P) return; } // non salvata: il motivo è in alto a destra
  await coda;
  location.href = 'importa.html';
}
$('aInizio').onclick = (e) => { e.preventDefault(); vaiInizio(); };

// ---------- tasti ----------
document.addEventListener('keydown', (e) => {
  if (document.querySelector('dialog[open]') || e.target.closest('input:not([type=radio]), select, textarea')) return;
  const mod = e.metaKey || e.ctrlKey, tasto = e.key.toLowerCase(), una = P?.vista === 'una';
  if (mod && tasto === 'z' && !e.shiftKey && annulli.length) { e.preventDefault(); annulla(); return; }
  if (mod || e.altKey) return;
  // Invio su una foto la selezionerebbe: nella passata chiude la parola, per selezionare c'è lo spazio
  if (e.key === 'Enter' && P && !e.target.closest('a, button:not(.miniatura)')) { e.preventDefault(); if (!e.repeat) dopo(); return; }
  if (una && (e.key === 'ArrowLeft' || e.key === 'ArrowRight') && !e.target.closest('[type=radio]')) { e.preventDefault(); spostaUna(e.key === 'ArrowLeft' ? -1 : 1); return; }
  const r = RISPOSTE.find((x) => x[2].toLowerCase() === tasto)?.[0], w = parolaOra();
  if (!r || !w || e.repeat || occupato) return;
  if (una) { e.preventDefault(); rispondiUna(r); return; }
  const imp = scelte();
  if (!imp.length) return;
  e.preventDefault();
  rispondi(w, imp, r);
  if (imp.length === 1 && risposte.has(imp[0])) prossima();
});

// ---------- misura dello scorrimento (tappa 0) ----------
// `--cartella <dir> --misura`: apre, scorre tutta la griglia in 6 s, stampa i fotogrammi ed esce. Fluido = quasi nessuno oltre 33 ms.
function provaScorrimento(durata = 6000) {
  return new Promise((fine) => {
    const max = document.documentElement.scrollHeight - innerHeight, tempi = [];
    let inizio, prima;
    function passo(t) {
      if (inizio === undefined) inizio = prima = t;
      tempi.push(t - prima); prima = t;
      const f = Math.min(1, (t - inizio) / durata);
      scrollTo(0, max * f);
      if (f < 1) return requestAnimationFrame(passo);
      const d = tempi.slice(1).sort((a, b) => a - b), p = (q) => d[Math.floor(q * (d.length - 1))].toFixed(1);
      fine(`fotogrammi ${d.length}, mediana ${p(0.5)} ms, 95° ${p(0.95)} ms, massimo ${p(1)} ms, oltre 33 ms: ${d.filter((x) => x > 33).length}`);
    }
    scrollTo(0, 0);
    requestAnimationFrame(passo);
  });
}
async function misura(cartella) {
  const registra = (testo, esci) => invoke('registra', { testo, esci });
  try {
    const e = await apriCartella(cartella);
    const prova = new Image(); // controlla che mini:// serva le miniature, anche a finestra nascosta
    const caricata = await new Promise((r) => { prova.onload = () => r(`${prova.naturalWidth}×${prova.naturalHeight}`); prova.onerror = () => r('errore'); prova.src = urlMini(e.foto[0].mini); });
    await registra(`aperta: ${e.millisecondi} ms, prima miniatura: ${caricata}, visibile: ${document.visibilityState}`, false);
    if (document.visibilityState === 'hidden') return await registra('finestra non visibile: scorrimento non misurato', true); // il browser ferma i fotogrammi
    await new Promise((r) => setTimeout(r, 1500));
    const uno = await provaScorrimento(), due = await provaScorrimento(); // la seconda volta le miniature sono già decodificate
    await registra(`apertura ${e.millisecondi} ms, ${e.foto.length} foto, ${e.errori.length} errori\nscorrimento 1: ${uno}\nscorrimento 2: ${due}`, true);
  } catch (err) { await registra(`errore: ${err}`, true); }
}

async function avvia() {
  const a = await invoke('avvio').catch(() => ({}));
  if (a.misura) return misura(a.cartella);
  if (a.cartella) {
    try { if ((await apriCartella(a.cartella))?.foto.length) await apriNuova(); return; } catch (e) { errore(e); }
  }
  aggiorna();
  $('testo').focus();
}
