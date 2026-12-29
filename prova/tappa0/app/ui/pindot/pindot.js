// PindotUI, © 2026 f-loren, AGPL-3.0-only (LICENZA.txt). Parti da Basecoat (MIT) segnate dove stanno.
// Miglioramento progressivo. Senza questo file i pezzi si vedono e si usano; mancano le comodità.
// Ascoltatori delegati su document: valgono anche per ciò che nasce dopo. Si carica con defer, prima dello script dell'app.
(function () {
  "use strict";

  // ========== pulsante: spento e in attesa, conferma a due tocchi, nome del comando a icona ==========
  var PAUSA_LUNGA = 450, ETICHETTA_MS = 1500, MARGINE = 8, SPOSTA_MAX = 10, DOPPIO_MS = 500, DOPPIO_PX = 30;
  var ATTRIBUTI = ["aria-label", "aria-labelledby", "title"];
  var STILI = ["minWidth", "minHeight", "maxWidth", "overflowWrap"];
  var premuto = null, mangiaClic = false, etichetta = null, armato = null;

  // le parole che la libreria scrive da sé. L'app le cambia, anche solo alcune, con window.pindotParole definito prima di questo file;
  // un attributo data- sull'elemento vince sempre. {nome} è il nome del campo. «facoltativo» è quella che si toglie dal nome
  var PAROLE = Object.assign({
    attesa: "In corso",
    spazi: "Compila questo campo: gli spazi non bastano.",
    spunta: "Spunta «{nome}».",
    scegli: "Scegli una voce in «{nome}».",
    compila: "Compila «{nome}».",
    controlla: "Controlla «{nome}».",
    facoltativo: "(facoltativo)",
    errore: "Errore: ",
    nonInviato: "Il modulo non è stato inviato",
    azioni: "Azioni",
    annulla: "Annulla",
    togli: "Togli «{nome}»",
    aggiunta: "Aggiunta «{nome}»",
    tolta: "Tolta «{nome}»",
    nessunaScelta: "Nessuna scelta",
    unaScelta: "1 scelta",
    scelte: "{n} scelte"
  }, window.pindotParole);

  var voce = document.createElement("div"); // l'unica regione che parla ai lettori di schermo
  voce.className = "sr";
  voce.setAttribute("aria-live", "polite");
  voce.setAttribute("data-pindot-voce", ""); // le linguette ignorano questa, non le zone aria-live dell'app
  document.body.appendChild(voce);

  function ferma(e) { e.preventDefault(); e.stopImmediatePropagation(); }

  // e.pindotDoppio: il clic è il seguito di un gesto (doppio clic o tocco). Safari e Firefox col dito danno detail 1
  // a tutti e due: conta anche quanto è vicino al clic di prima. Col mouse il conto c'è e vale solo quello.
  // detail 0 (tastiera, script) non conta mai. Il seguito che cade in un'altra finestra, menu, avviso o nella barra (o ne esce) si ferma:
  // il primo ha aperto o chiuso qualcosa, e lì sotto c'è ciò che non si è ancora visto. Le barre sono un posto solo, anche riscritte.
  // Dentro la barra, che fra due schermate resta, il seguito preme solo un comando che all'inizio del gesto stava già lì con lo stesso
  // nome, o uno col nome di quello premuto (l'app che la riscrive a ogni clic: ↶ o «Successiva» premuti svelti). Le cifre non contano:
  // «Annulla (9)» e «Annulla (8)» sono lo stesso comando
  // Su window in cattura e per primo: lo leggono gli altri ascoltatori del clic
  var ultimo = null, tipo = ""; // tipo: di quando il dito si appoggia, perché Safari può chiamare «mouse» il clic di un tocco
  var COMANDI = "a,button,summary,label,[role=button]";
  function nomeComando(c) { return ((c.getAttribute("aria-label") || "") + c.textContent).replace(/[\s\d]+/g, ""); }
  function fermoLi(r, c) { var o = c.getBoundingClientRect(); return Math.hypot(o.left - r.left, o.top - r.top) < SPOSTA_MAX; } // quello accanto può scivolare sotto il dito
  window.addEventListener("pointerdown", function (e) { tipo = e.pointerType; }, true);
  window.addEventListener("click", function (e) {
    if (!e.detail) return;
    // lontano dal clic di prima il gesto è un altro: il suo primo clic si è perso, perché l'app ha riscritto il comando alla pressione
    if (ultimo && Math.hypot(e.clientX - ultimo.x, e.clientY - ultimo.y) >= DOPPIO_PX) ultimo = null;
    e.pindotDoppio = e.detail > 1 || tipo !== "mouse" && !!ultimo && e.timeStamp - ultimo.t < DOPPIO_MS;
    var dove = e.target.closest && e.target.closest("dialog,.toast,.bar,.riquadro"), comando = e.target.closest && e.target.closest(COMANDI);
    var barra = !!dove && dove.matches(".bar"), altrove = false, nome = comando && nomeComando(comando), cera = new Map();
    if (barra) dove = "barra";
    if (e.pindotDoppio && ultimo) {
      var prima = ultimo.cera.get(comando);
      altrove = dove !== ultimo.dove || barra && !!comando && ultimo.nome !== nome && !(prima && prima.nome === nome && fermoLi(prima.r, comando));
      dove = ultimo.dove; nome = ultimo.nome; cera = ultimo.cera; // tutto il gesto conta da dove è cominciato
    } else if (barra) document.querySelectorAll(".bar :is(" + COMANDI + ")").forEach(function (c) { if (c.getClientRects().length) cera.set(c, { nome: nomeComando(c), r: c.getBoundingClientRect() }); });
    ultimo = { t: e.timeStamp, x: e.clientX, y: e.clientY, dove: dove, nome: nome, cera: cera };
    if (altrove) ferma(e);
  }, true);

  // il comando col nome solo in aria-label: un disegno e niente testo (non una foto)
  function soloIcona(el) {
    var c = el && el.closest && el.closest("a,button,[role=button]");
    return c && c.getAttribute("aria-label") && !c.textContent.trim() && c.querySelector("svg") && !c.querySelector("img,video,canvas") ? c : null;
  }

  function piazza() {
    if (!etichetta) return;
    var e = etichetta.el, r = etichetta.da.getBoundingClientRect(), w = e.offsetWidth, h = e.offsetHeight;
    e.style.left = Math.max(MARGINE, Math.min(document.documentElement.clientWidth - w - MARGINE, r.left + r.width / 2 - w / 2)) + "px";
    e.style.top = (r.top - h - MARGINE >= MARGINE ? r.top - h - MARGINE : r.bottom + MARGINE) + "px";
  }
  function togliEtichetta() {
    if (!etichetta) return;
    clearTimeout(etichetta.t);
    etichetta.el.remove();
    etichetta = null;
  }
  // nome: è il nome del comando (si toglie alla pressione e con Esc), non la domanda di conferma
  function mostraEtichetta(da, testo, ms, nome) {
    togliEtichetta();
    var e = document.createElement("div");
    e.className = "etichetta";
    e.setAttribute("aria-hidden", "true");
    e.textContent = testo;
    if (e.showPopover) e.popover = "manual"; // nel livello più alto: si vede anche sopra una finestra aperta
    ((!e.showPopover && window.pindot.inCima && window.pindot.inCima()) || document.body).appendChild(e);
    etichetta = { el: e, da: da, nome: nome, t: ms && setTimeout(togliEtichetta, ms) };
    // chiudendo un menu il browser ridà il fuoco mentre ancora non lascia aprire un popover: si riprova un giro dopo
    if (e.popover) try { e.showPopover(); } catch (x) { setTimeout(function () { if (e.isConnected) try { e.showPopover(); piazza(); } catch (y) {} }); }
    piazza();
  }

  function mostraNome(c, ms) { mostraEtichetta(c, c.getAttribute("title") || c.getAttribute("aria-label"), ms, true); }
  function togliNome() { if (etichetta && etichetta.nome) togliEtichetta(); }

  function durata(el, nome, base) {
    var v = getComputedStyle(el).getPropertyValue(nome).trim(), n = parseFloat(v);
    return !n ? base : /ms$/.test(v) ? n : n * 1000;
  }

  // dentro una finestra la regione deve starle dentro, se no non si sente; il testo arriva un attimo dopo, se no non si annuncia
  var annuncio;
  function parla(el, testo) {
    clearInterval(annuncio); // vale l'ultimo testo: quello di prima, ancora in attesa, lo coprirebbe
    function posa() {
      var dove = window.pindot.inCima && window.pindot.inCima() || el.isConnected && el.closest("dialog[open]") || document.body;
      if (voce.parentNode === dove) return false;
      dove.appendChild(voce);
      return true;
    }
    posa();
    var spostata = false;
    // intanto la finestra può essersi chiusa: si ricontrolla, e la regione appena spostata aspetta un altro giro (uno solo).
    // setInterval: chi chiama ferma tutti e due i giri con lo stesso clearTimeout
    var t = annuncio = setInterval(function () {
      if (!spostata && posa()) { spostata = true; return; }
      clearInterval(t);
      voce.textContent = testo;
    }, 100);
    return t;
  }

  // il pezzo dopo «#» di un collegamento: chi scrive l'indirizzo può averlo codificato, anche male
  function decodifica(t) { try { return decodeURIComponent(t); } catch (e) { return t; } }

  // disarma è anche per l'app: toglie una conferma in attesa quando la schermata cambia da sola. Il resto è per i pezzi di questo file
  window.pindot = { parole: PAROLE, parla: parla, decodifica: decodifica, soloIcona: soloIcona, durata: durata, disarma: disarma };

  // il rettangolo sullo schermo senza la scala della pressione, che sta ancora tornando indietro
  function riquadro(el) {
    var r = el.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2, w = el.offsetWidth / 2, h = el.offsetHeight / 2;
    return { l: x - w, t: y - h, r: x + w, b: y + h };
  }
  function contiene(n, v) { return n.l <= v.l + 1 && n.t <= v.t + 1 && n.r >= v.r - 1 && n.b >= v.b - 1; }

  // se l'app ha riscritto il pulsante mentre era armato, vale il suo testo
  function rimettiNodi(a) {
    if (a.nodi && a.parola.parentNode === a.el && a.parola.data === a.testo) a.el.replaceChildren.apply(a.el, a.nodi);
    a.nodi = null;
  }

  function disarma() {
    if (!armato) return;
    var a = armato, el = a.el;
    armato = null;
    clearTimeout(a.t);
    clearTimeout(a.parla);
    rimettiNodi(a);
    el.classList.remove("conferma");
    if (el.closest(".bar")) window.pindot.barre(); // armata non si riordinava; la misura arriva al fotogramma dopo
    ATTRIBUTI.forEach(function (nome, i) {
      if (a.prima[i] === null) el.removeAttribute(nome);
      else el.setAttribute(nome, a.prima[i]);
    });
    STILI.forEach(function (nome, i) { el.style[nome] = a.stile[i]; });
    if (etichetta && etichetta.da === el) togliEtichetta();
    if (voce.textContent === a.testo) voce.textContent = "";
  }

  function arma(el) {
    disarma();
    var testo = el.getAttribute("data-conferma"), ms = durata(el, "--durata-avviso", 5000);
    var icona = el.matches(".ib") || !el.textContent.trim() && !!el.querySelector("svg");
    var a = armato = { el: el, testo: testo, prima: ATTRIBUTI.map(function (n) { return el.getAttribute(n); }), stile: STILI.map(function (n) { return el.style[n]; }) };
    // accanto: la domanda nell'etichetta, non nel pulsante. Nella barra sempre: una parola più lunga sposterebbe i comandi
    var prima = riquadro(el), accanto = icona || !!el.closest(".acts");
    if (!accanto) {
      // non si restringe: il secondo tocco cade dove è caduto il primo
      el.style.minWidth = el.offsetWidth + "px";
      el.style.minHeight = el.offsetHeight + "px";
      // si salvano i nodi veri e l'icona resta: cambia solo la parola
      a.nodi = Array.from(el.childNodes);
      var parola = a.parola = document.createTextNode(testo), messa = false;
      var nuovi = a.nodi.map(function (n) {
        if (n.nodeType === 1 && !n.textContent.trim()) return n;
        if (messa || !n.textContent.trim()) return null;
        messa = true;
        return parola;
      }).filter(Boolean);
      if (!messa) nuovi.push(parola);
      el.replaceChildren.apply(el, nuovi);
    }
    el.classList.add("conferma");
    // il secondo tocco cade dove è caduto il primo: se la riga va a capo e il pulsante scappa, stessa larghezza
    // e la domanda va a capo fra le parole; se una parola intera non ci sta, il pulsante torna com'era
    if (!accanto && !contiene(riquadro(el), prima)) {
      el.style.maxWidth = el.style.minWidth;
      el.style.overflowWrap = "normal";
      if (el.scrollWidth > el.clientWidth || !contiene(riquadro(el), prima)) {
        rimettiNodi(a);
        el.style.maxWidth = a.stile[2];
        el.style.overflowWrap = a.stile[3];
        accanto = true;
      }
    }
    el.setAttribute("aria-label", testo);
    el.removeAttribute("aria-labelledby");
    el.removeAttribute("title");
    el.focus({ preventScroll: true }); // Safari non dà il fuoco col clic, e senza fuoco non si saprebbe quando lo perde
    if (accanto) mostraEtichetta(el, testo, ms);
    a.parla = parla(el, testo);
    a.t = setTimeout(disarma, ms);
  }

  // disarmare restringe il pulsante e sposta i vicini: con un dito o il mouse giù si aspetta il clic, se no va perso.
  // Al tocco il fuoco si sposta dopo pointerup, per questo non basta guardare il rilascio
  var giu = false, attesaClic = 0;
  function lasciato() {
    clearTimeout(attesaClic);
    giu = false;
    if (armato && armato.perso) disarma();
  }
  document.addEventListener("pointerdown", function () { clearTimeout(attesaClic); giu = true; }, true);
  document.addEventListener("pointerup", function () { attesaClic = setTimeout(lasciato, PAUSA_LUNGA); }, true); // senza clic (trascinato via)
  ["pointercancel", "contextmenu", "keydown"].forEach(function (tipo) { document.addEventListener(tipo, lasciato, true); });

  // prima di ogni altro ascoltatore del clic (Invio e Spazio passano di qui)
  document.addEventListener("click", function (e) {
    if (mangiaClic) { mangiaClic = false; return ferma(e); } // il rilascio dopo una pressione lunga
    togliNome();
    if (giu) lasciato(); // il bersaglio del clic è già deciso: ora si può spostare
    if (!e.target.closest) return;
    if (e.target.closest('.btn[aria-disabled="true"],.btn[aria-busy="true"]')) return ferma(e);
    var el = e.target.closest("[data-conferma]");
    if (!el) return;
    if (!armato || armato.el !== el) { ferma(e); return arma(el); }
    if (e.pindotDoppio) return ferma(e); // il secondo clic o tocco di un doppio non è una conferma
    disarma();
  }, true);

  // premere il pulsante armato non deve spostare il fuoco (Safari lo toglierebbe)
  document.addEventListener("mousedown", function (e) { if (armato && armato.el.contains(e.target)) e.preventDefault(); }, true);
  document.addEventListener("focusout", function (e) {
    if (armato && e.target === armato.el) {
      if (giu) armato.perso = true; // si decide al rilascio; chi non prende il fuoco non lo perde mai
      else disarma();
    }
    if (etichetta && etichetta.da === e.target) togliNome();
  });
  // il nome anche a chi ci arriva con la tastiera: :focus-visible non scatta col mouse né col dito
  document.addEventListener("focusin", function (e) {
    if (armato && e.target === armato.el) armato.perso = false;
    var c = soloIcona(e.target);
    if (c && c === e.target && !c.classList.contains("conferma") && c.matches(":focus-visible")) mostraNome(c);
  });
  document.addEventListener("keydown", function (e) {
    if (e.key === "Escape") togliNome(); // non ferma Esc: una finestra si chiude lo stesso al primo colpo
    if (e.key === "Escape" && armato) {
      if (e.target === armato.el) e.preventDefault(); // il primo Esc disarma, non chiude la finestra
      disarma();
    } else if (e.key === "Enter" && e.repeat && e.target.closest && e.target.closest("[data-conferma]")) e.preventDefault(); // Invio tenuto giù non conferma
  }, true);

  // al tocco, la pressione lunga su un comando a icona ne mostra il nome senza farlo scattare
  function annulla() { if (premuto) { clearTimeout(premuto.t); premuto = null; } }
  document.addEventListener("pointerdown", function (e) {
    mangiaClic = false;
    annulla();
    togliNome();
    if (e.pointerType === "mouse" || e.isPrimary === false) return;
    var c = soloIcona(e.target);
    if (!c) return;
    var p = premuto = { x: e.clientX, y: e.clientY };
    p.t = setTimeout(function () {
      premuto = null;
      if (!c.isConnected) return; // sparito intanto: il nome finirebbe nell'angolo
      mangiaClic = true;
      mostraNome(c, ETICHETTA_MS);
    }, PAUSA_LUNGA);
  }, true);
  document.addEventListener("pointermove", function (e) {
    if (premuto && Math.hypot(e.clientX - premuto.x, e.clientY - premuto.y) > SPOSTA_MAX) annulla();
  }, true);
  document.addEventListener("pointerup", function () {
    annulla();
    if (mangiaClic) setTimeout(function () { mangiaClic = false; }, PAUSA_LUNGA); // il clic, se arriva, arriva subito
  }, true);
  document.addEventListener("pointercancel", function () { annulla(); mangiaClic = false; }, true); // dopo un annullamento il clic non arriva
  document.addEventListener("scroll", function () { annulla(); piazza(); }, true);
  // Android aprirebbe il suo menu del collegamento sopra il nome
  document.addEventListener("contextmenu", function (e) { if (premuto || mangiaClic) e.preventDefault(); }, true);

  // col mouse sopra, title uguale al nome (anche per chi nasce dopo); un title scritto dall'app resta
  function nomina(c) {
    if (!c || c.classList.contains("conferma")) return;
    var t = c.getAttribute("title");
    if (!t || t === c.dataset.nominato) c.title = c.dataset.nominato = c.getAttribute("aria-label");
  }
  document.querySelectorAll("a[aria-label],button[aria-label],[role=button][aria-label]").forEach(function (c) { nomina(soloIcona(c)); });
  document.addEventListener("pointerover", function (e) { nomina(soloIcona(e.target)); });

  // un'attesa lunga si dice ai lettori di schermo («In corso», o le parole di data-attesa)
  var attese = new WeakMap();
  function attesa(el) {
    var a = attese.get(el);
    if (el.matches('.btn[aria-busy="true"],.sw[aria-busy="true"]')) {
      if (a) return; // già in conto
      attese.set(el, a = {});
      a.t = setTimeout(function () {
        if (el.isConnected) a.t = parla(el, a.parole = el.getAttribute("data-attesa") || PAROLE.attesa);
      }, durata(el, "--durata-attesa", 1000));
    } else if (a) {
      clearTimeout(a.t);
      attese.delete(el);
      if (a.parole && voce.textContent === a.parole) voce.textContent = "";
    }
  }
  // il nome che cambia e l'attesa che comincia
  new MutationObserver(function (cambi) {
    cambi.forEach(function (c) {
      if (c.attributeName === "aria-busy") attesa(c.target);
      else nomina(soloIcona(c.target));
    });
  }).observe(document.body, { subtree: true, attributes: true, attributeFilter: ["aria-label", "aria-busy"] });
})();

// ========== scelta e chips: in Safari il radio raggiunto con la freccia non prende :focus-visible, lo si segna ==========
(function () {
  "use strict";
  var RADIO = ".choice input[type=radio],.chips input[type=radio],.opt input[type=radio],.casella input[type=radio]";
  var freccia = false; // vera solo mentre il tasto è giù: il fuoco si sposta fra keydown e keyup
  document.addEventListener("keydown", function (e) { freccia = /^Arrow/.test(e.key) && e.target.matches(RADIO); }, true);
  document.addEventListener("keyup", function () { freccia = false; }, true);
  document.addEventListener("focusin", function (e) { if (freccia && e.target.matches(RADIO)) e.target.setAttribute("data-anello", ""); });
  document.addEventListener("focusout", function (e) { e.target.removeAttribute("data-anello"); });
  document.addEventListener("pointerdown", function () {
    freccia = false; // il keyup può essersi perso
    if (document.activeElement) document.activeElement.removeAttribute("data-anello");
  }, true);
})();

// ========== campi: i soli spazi non valgono; elenco degli errori del modulo ==========
(function () {
  "use strict";

  var TESTI = /^(text|search|tel|url|email|textarea)$/;
  var messi = new WeakMap(); // il messaggio messo da noi: uno messo dall'app non si tocca
  var numero = 0;

  function testo(el, attributo) { var da = el.closest("[" + attributo + "]"); return da && da.getAttribute(attributo); }
  var PAROLE = window.pindot.parole;

  function spazi(el) {
    if (!el.validity || !TESTI.test(el.type)) return;
    var mio = messi.get(el);
    if (el.validity.customError && el.validationMessage !== mio) return;
    // nella ricerca con le parole value non dice gli spazi: ci sono se al browser il campo non sembra vuoto
    var pieno = el.value || el.pindotVoci && el.willValidate && !el.validity.valueMissing;
    if (el.required && pieno && !el.value.trim()) {
      var m = testo(el, "data-vuoto") || PAROLE.spazi;
      el.setCustomValidity(m);
      messi.set(el, m);
    } else if (mio) {
      el.setCustomValidity("");
      messi.delete(el);
    }
  }
  function tutti(dove) { dove.querySelectorAll("input,textarea").forEach(spazi); }

  // ----- elenco degli errori: solo nei moduli con data-errori; i controlli sono quelli del browser -----
  function compagni(el) {
    if (el.type !== "radio" || !el.name || !el.form) return [el];
    return Array.from(el.form.elements).filter(function (c) { return c.type === "radio" && c.name === el.name; });
  }
  function descritto(el) { return (el.getAttribute("aria-describedby") || "").split(/\s+/).filter(Boolean); }
  function idDi(el) { return el.id || (el.id = "pd-campo-" + ++numero); }
  // il fieldset parla per le sue scelte; due campi di testo nello stesso gruppo hanno ciascuno il suo errore
  function gruppoDi(el) { return (el.type === "radio" || el.type === "checkbox") && el.closest("fieldset"); }
  // dove porta una riga dell'elenco: il server può aver codificato le lettere accentate
  function destinazione(a) { return window.pindot.decodifica(a.getAttribute("href").slice(1)); }

  // la riga d'errore del campo, scritta dal server o da noi
  function rigaDi(el) {
    var chi = [el, gruppoDi(el)];
    for (var i = 0; i < chi.length; i++) {
      var id = chi[i] ? descritto(chi[i]) : [];
      for (var j = 0; j < id.length; j++) {
        var r = document.getElementById(id[j]);
        if (r && r.matches(".err:not(.blocco)")) return r;
      }
    }
  }
  // chi scrive in questa riga: più d'uno per le scelte di un gruppo
  function usano(form, riga) { return Array.from(form.elements).filter(function (c) { return c.willValidate && rigaDi(c) === riga; }); }
  // ciò che ha creato la libreria se ne va; ciò che ha scritto la pagina si svuota (vuoto non si vede) e resta
  function togli(x) {
    if ("nostra" in x.dataset) return x.remove();
    var sr = x.querySelector(":scope > .sr");
    if (sr) x.dataset.prefisso = sr.textContent;
    delete x.dataset.scritta;
    x.replaceChildren();
  }

  function nome(el) {
    var gruppo = el.type === "radio" && el.closest("fieldset");
    var l = gruppo ? gruppo.querySelector("legend") : el.labels && el.labels[0];
    var copia = l && l.cloneNode(true);
    if (copia) copia.querySelectorAll("select,textarea,.hint,.err,.sr,.parole").forEach(function (x) { x.remove(); });
    var daEtichetta = copia && copia.textContent.replace(PAROLE.facoltativo, "").trim();
    if (daEtichetta) return daEtichetta;
    var lb = el.getAttribute("aria-labelledby");
    if (lb) {
      var daId = lb.split(/\s+/).map(function (id) { var n = id && document.getElementById(id); return n ? n.textContent.trim() : ""; }).filter(Boolean).join(" ").replace(PAROLE.facoltativo, "").trim();
      if (daId) return daId;
    }
    return el.getAttribute("aria-label") || el.name;
  }

  // split e join: nel nome «$&» resta com'è
  function frase(modello, el) { return modello.split("{nome}").join(nome(el)); }

  function messaggio(el) {
    var v = el.validity;
    if (v.customError && messi.get(el) !== el.validationMessage) return el.validationMessage;
    if (v.valueMissing || v.customError) {
      var come = el.type === "checkbox" ? PAROLE.spunta : el.type === "radio" || el.tagName === "SELECT" ? PAROLE.scegli : PAROLE.compila;
      return testo(el, "data-vuoto") || frase(come, el);
    }
    return testo(el, "data-errore") || frase(PAROLE.controlla, el);
  }

  // la riga dice il messaggio del primo campo ancora non valido fra quelli che la usano
  function segna(el) {
    var riga = rigaDi(el);
    if (!riga) {
      riga = document.createElement("span");
      riga.className = "err";
      riga.id = "pd-errore-" + ++numero; // non dall'id del campo: con uno spazio non si potrebbe citare
      riga.dataset.nostra = "";
      var fld = el.closest(".fld");
      if (!fld) (el.closest(".fld-u,.parole,.fld-riga,label") || el).after(riga);
      else if (fld.tagName === "LABEL") fld.after(riga);
      else fld.append(riga);
    }
    compagni(el).forEach(function (c) {
      c.setAttribute("aria-invalid", "true");
      if (descritto(c).indexOf(riga.id) < 0) c.setAttribute("aria-describedby", descritto(c).concat(riga.id).join(" "));
    });
    var primo = usano(el.form, riga).find(function (c) { return !c.validity.valid; }) || el;
    var gia = riga.querySelector(".sr"), sr = document.createElement("span");
    sr.className = "sr";
    sr.textContent = gia ? gia.textContent : riga.dataset.prefisso || el.form.getAttribute("data-prefisso") || PAROLE.errore;
    riga.replaceChildren(sr, messaggio(primo)); // come testo, mai come HTML
    riga.dataset.scritta = "";
    riga.hidden = false;
  }

  function pulisci(el) {
    var riga = rigaDi(el);
    compagni(el).forEach(function (c) {
      c.removeAttribute("aria-invalid");
      if (!riga || !("nostra" in riga.dataset)) return; // il legame a una riga della pagina resta
      var resto = descritto(c).filter(function (id) { return id !== riga.id; });
      if (resto.length) c.setAttribute("aria-describedby", resto.join(" "));
      else c.removeAttribute("aria-describedby");
    });
    if (riga) togli(riga);
  }

  // il riquadro che fa scorrere l'elemento: in una finestra, anche se sta in un riquadro, scorre la finestra
  function riquadroDi(el) {
    var q = el.closest(".riquadro[popover],dialog");
    return q && q.localName !== "dialog" ? q : null;
  }

  function mostra(form) {
    var voci = [], gruppi = {};
    Array.from(form.elements).forEach(function (el) {
      if (el.tagName === "FIELDSET") return;
      if (el.willValidate && !el.validity.valid) {
        if (el.type === "radio" && el.name) {
          if (gruppi[el.name]) return;
          gruppi[el.name] = true;
        }
        voci.push([el, messaggio(el)]);
      } else {
        var riga = rigaDi(el);
        if (riga && "scritta" in riga.dataset) pulisci(el); // corretto da uno script, o spento
      }
    });
    var blocco = form.querySelector(".err.blocco");
    if (!voci.length) { if (blocco) togli(blocco); return; }
    if (!blocco) {
      blocco = document.createElement("div");
      blocco.className = "err blocco";
      blocco.dataset.nostra = "";
      (form.querySelector(".sh-body") || form).prepend(blocco); // in una finestra sta nella parte che scorre
    }
    var titolo = document.createElement("strong"), lista = document.createElement("ul");
    titolo.id = "pd-errori-" + ++numero; // non da form.id: con un campo name="id" sarebbe il campo
    titolo.textContent = form.getAttribute("data-errori") || PAROLE.nonInviato;
    voci.forEach(function (voce) {
      segna(voce[0]);
      var a = document.createElement("a");
      a.href = "#" + idDi(voce[0]);
      a.textContent = voce[1];
      lista.appendChild(document.createElement("li")).appendChild(a);
    });
    blocco.tabIndex = -1;
    blocco.setAttribute("role", "group");
    blocco.setAttribute("aria-labelledby", titolo.id);
    blocco.replaceChildren(titolo, lista);
    blocco.hidden = false;
    blocco.focus({ preventScroll: true });
    // in un riquadro scorre solo lui: se si muovesse la pagina se ne andrebbe col suo comando
    var q = riquadroDi(blocco);
    if (q) q.scrollTop = blocco.offsetTop - parseFloat(getComputedStyle(blocco).scrollMarginTop);
    else blocco.scrollIntoView({ block: "start" }); // «nearest» di un elenco alto ne mostrerebbe la fine
  }

  // «invalid» arriva una volta per campo: si toglie il fumetto del browser e l'elenco si fa dopo l'ultimo.
  // shortcut: anche form.checkValidity() chiamato dall'app mostra l'elenco; per chiedere senza mostrare, form.matches(":invalid")
  var inAttesa = new Set();
  document.addEventListener("invalid", function (e) {
    var form = e.target.form;
    if (!form || !form.hasAttribute("data-errori")) return;
    e.preventDefault();
    if (inAttesa.has(form)) return;
    inAttesa.add(form);
    setTimeout(function () { inAttesa.delete(form); mostra(form); });
  }, true);

  // un campo corretto perde il suo errore, qui e nell'elenco
  function correggi(el) {
    var form = el.form;
    if (!form || !form.hasAttribute("data-errori") || !el.willValidate || !el.validity.valid) return;
    var riga = rigaDi(el);
    if (!riga && el.getAttribute("aria-invalid") !== "true") return;
    // chi divide l'errore con questo campo: le altre voci radio, le caselle con la riga comune
    var miei = compagni(el), insieme = riga ? miei.concat(usano(form, riga)) : miei;
    var resta = insieme.find(function (c) { return c.willValidate && !c.validity.valid && c.getAttribute("aria-invalid") === "true"; });
    if (resta) {
      segna(resta);
      if (miei.indexOf(resta) >= 0) return; // è la stessa scelta, ancora sbagliata
      miei.forEach(function (c) { c.removeAttribute("aria-invalid"); });
      insieme = miei;
    } else {
      insieme.forEach(function (c) { c.removeAttribute("aria-invalid"); });
      pulisci(el);
      insieme = insieme.concat(gruppoDi(el) || []);
    }
    var suoi = insieme.map(function (c) { return c.id; }).filter(Boolean);
    var blocco = form.querySelector(".err.blocco");
    if (!blocco) return;
    blocco.querySelectorAll('a[href^="#"]').forEach(function (a) { if (suoi.indexOf(destinazione(a)) >= 0) (a.closest("li") || a).remove(); });
    if (!blocco.querySelector("li,a")) togli(blocco); // una voce senza collegamento è un avviso generale
  }

  // si guarda dopo gli ascoltatori dell'app (può chiamare setCustomValidity), e mai fra la pressione e il rilascio:
  // togliendo una riga, il pulsante scapperebbe da sotto il dito
  var daRivedere = new Set(), premendo = false;
  function rivedi() {
    if (premendo) return;
    daRivedere.forEach(correggi);
    daRivedere.clear();
  }
  function cambiato(e) {
    var el = e.target;
    if (!el.validity) return;
    spazi(el);
    daRivedere.add(el);
    // lo slider scrive nel campo accanto senza eventi: si rivede anche quello
    var riga = el.matches("input.slider") && el.closest(".slider-riga"), campo = riga && riga.querySelector("input.inp");
    if (campo) daRivedere.add(campo);
    setTimeout(rivedi);
  }
  document.addEventListener("input", cambiato, true);
  document.addEventListener("change", cambiato, true);
  document.addEventListener("pointerdown", function () { premendo = true; }, true);
  // dopo pointerup il clic parte subito: il timer arriva a clic fatto
  ["pointerup", "pointercancel", "contextmenu", "keydown"].forEach(function (tipo) {
    document.addEventListener(tipo, function () { premendo = false; setTimeout(rivedi); }, true);
  });

  // a invio partito niente deve più dire «non è stato inviato» (anche con formnovalidate, o un valore scritto da script)
  document.addEventListener("submit", function (e) {
    var form = e.target;
    if (!form.hasAttribute("data-errori")) return;
    var blocco = form.querySelector(".err.blocco");
    if (blocco) togli(blocco);
    Array.from(form.elements).forEach(function (el) {
      if (!el.matches("input,select,textarea")) return;
      var riga = rigaDi(el);
      if (!riga || !riga.textContent.trim() || "scritta" in riga.dataset) pulisci(el); // le righe del server restano
    });
    form.querySelectorAll(".err[data-scritta]").forEach(togli); // di campi ormai tolti
  }, true);

  // dall'elenco al campo (per un gruppo di scelte, alla voce), senza aggiungere passi alla cronologia
  document.addEventListener("click", function (e) {
    var b = e.target.closest && e.target.closest("button,input");
    if (b && b.form && (b.type === "submit" || b.type === "image")) Array.from(b.form.elements).forEach(spazi); // valori scritti da uno script
    var a = e.target.closest && e.target.closest('.err.blocco a[href^="#"]');
    var meta = a && document.getElementById(destinazione(a));
    if (meta && !meta.matches("input,select,textarea,button")) meta = meta.querySelector("input:checked:enabled") || meta.querySelector("input:enabled:not([type=hidden]),select:enabled,textarea:enabled");
    if (!meta) return;
    e.preventDefault();
    for (var d = meta.closest("details"); d; d = d.parentElement.closest("details")) {
      // si apre di colpo: mentre l'altezza cresce (pindot.css) lo scorrimento qui sotto si fermerebbe a metà
      d.style.interpolateSize = "numeric-only";
      d.open = true;
      d.offsetHeight;
      d.style.interpolateSize = "";
    }
    meta.focus({ preventScroll: true });
    if (riquadroDi(meta)) {
      // «nearest»: la pagina dietro resta ferma. Prima la riga d'errore, poi il campo: non restano sotto il piede
      var riga = rigaDi(meta);
      if (riga) riga.scrollIntoView({ block: "nearest" });
      return meta.scrollIntoView({ block: "nearest" });
    }
    meta.scrollIntoView({ block: "start" }); // scroll-margin-top tiene l'etichetta in vista
    // su uno schermo basso quel margine manda il campo sotto i comandi: senza margine «nearest» lo riporta fuori
    var margine = meta.style.scrollMarginTop;
    meta.style.scrollMarginTop = "0";
    meta.scrollIntoView({ block: "nearest" });
    meta.style.scrollMarginTop = margine;
  }, true);

  document.addEventListener("reset", function (e) {
    var form = e.target;
    if (e.defaultPrevented) return; // annullato dall'app: i valori restano, e gli errori con loro
    if (form.hasAttribute("data-errori")) {
      Array.from(form.elements).forEach(function (el) { if (el.matches("input,select,textarea")) pulisci(el); }); // anche gli spenti
      var blocco = form.querySelector(".err.blocco");
      if (blocco) togli(blocco);
    }
    setTimeout(function () { Array.from(form.elements).forEach(spazi); }); // l'evento arriva prima dei valori
  });

  // anche i campi nati dopo, e un valore iniziale di soli spazi
  new MutationObserver(function (cambi) {
    cambi.forEach(function (c) {
      if (c.type === "attributes") return spazi(c.target);
      c.addedNodes.forEach(function (n) {
        if (n.nodeType !== 1) return;
        spazi(n);
        tutti(n);
      });
    });
  }).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ["required", "value"] });
  tutti(document);

  // ========== barra: «lunga» quando il nome non ci sta coi comandi al centro, il nome intero nel title se restano i puntini, le altezze per velo e fuoco ==========
  var giroBarre = 0;
  function misuraBarre() {
    var radice = document.documentElement.style, prima = false;
    document.querySelectorAll(".bar").forEach(function (barra) {
      var nome = barra.querySelector(".bar-title"), comandi = barra.querySelector(":scope > .acts");
      var fissaGrande = barra.matches(".fissa") && matchMedia("(min-width:760px)").matches;
      if (nome) {
        // a conferma armata la barra non si riordina: il secondo tocco deve cadere dove è caduto il primo
        if (!barra.querySelector(".conferma")) {
          barra.classList.remove("lunga");
          if (!fissaGrande && nome.scrollWidth > nome.clientWidth) barra.classList.add("lunga");
        }
        // un title scritto dall'app resta com'è
        if (nome.scrollWidth > nome.clientWidth && (!nome.title || nome.dataset.tagliato)) {
          nome.title = nome.textContent.trim();
          nome.dataset.tagliato = "1";
        } else if (nome.scrollWidth <= nome.clientWidth && nome.dataset.tagliato) {
          nome.removeAttribute("title");
          delete nome.dataset.tagliato;
        }
      }
      // con tre o più comandi a parola che si vedono, al telefono lasciano l'icona (pindot.css). Chi non ha parole (data-parola) la tiene
      if (comandi) barra.classList.toggle("fitta", Array.prototype.filter.call(comandi.querySelectorAll(".btn:not(.ib)"), function (b) {
        var parola = Array.from(b.childNodes).some(function (x) { return (x.nodeType === 3 || x.nodeType === 1 && !x.matches("svg,.sr,[hidden]")) && x.textContent.trim(); });
        b.toggleAttribute("data-parola", parola);
        return parola && b.getClientRects().length;
      }).length >= 3);
      var alti = comandi && comandi.offsetHeight;
      if (alti) barra.style.setProperty("--comandi-alti", alti + "px");
      if (prima || !barra.offsetHeight) return; // per la pagina vale la prima barra visibile
      prima = true;
      // la zona sicura in alto la aggiunge chi usa --barra-alta: nella barra fissa sta dentro (padding: 8 e la zona sopra, 7 e il filo sotto)
      var st = getComputedStyle(barra), sicura = fissaGrande
        ? parseFloat(st.paddingTop) - parseFloat(st.paddingBottom) - parseFloat(st.borderBottomWidth) : 0;
      radice.setProperty("--barra-alta", barra.offsetHeight - sicura + "px");
      if (alti) radice.setProperty("--comandi-alti", alti + "px");
    });
    if (!prima && document.querySelector(".bar")) radice.setProperty("--barra-alta", "0px"); // tutte nascoste
    // il riepilogo che resta in alto: lo spazio che copre, per il fuoco
    var fermo = Array.prototype.find.call(document.querySelectorAll(".riepilogo"), function (r) { return r.offsetHeight; });
    if (fermo) document.documentElement.style.setProperty("--riepilogo-alto", fermo.offsetHeight + "px");
  }
  // una volta per fotogramma, senza rimandare: chi cambia la pagina a ogni fotogramma non la ferma
  function pianificaBarre() {
    if (!giroBarre) giroBarre = requestAnimationFrame(function () { giroBarre = 0; misuraBarre(); });
  }
  var occhioBarre = new ResizeObserver(pianificaBarre);
  window.pindot.barre = pianificaBarre; // per disarma()
  function guardaBarre() {
    document.querySelectorAll(".bar, .bar > .acts, .bar-title, .riepilogo").forEach(function (el) { occhioBarre.observe(el); });
    pianificaBarre();
  }
  // anche le barre nate dopo e i comandi cambiati
  var SELB = ".bar,.riepilogo";
  function toccaBarra(n) { return n.nodeType === 1 && (n.matches(SELB) || !!n.querySelector(SELB)); }
  new MutationObserver(function (cambi) {
    if (cambi.some(function (c) {
      var el = c.target.nodeType === 1 ? c.target : c.target.parentElement;
      if (el && el.closest(SELB)) return true;
      if (c.type === "attributes") return !!el && toccaBarra(el);
      return c.type === "childList" && (Array.from(c.addedNodes).some(toccaBarra) || Array.from(c.removedNodes).some(toccaBarra));
    })) guardaBarre();
  }).observe(document.body, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ["hidden"] });
  guardaBarre();
  document.fonts.ready.then(pianificaBarre);

  // WebKitGTK 2.52 non ricalcola «:has(… :empty)» quando cambia il testo del figlio (lo stato nella barra, l'errore dell'avanzamento):
  // a ogni testo nuovo il figlio commuta data-mosso, che pindot.css nomina, e i conti si rifanno. Sempre, non secondo vuoto o pieno
  new MutationObserver(function (cambi) {
    var figli = new Set(); // una volta per figlio: due commutazioni si annullerebbero
    cambi.forEach(function (c) {
      var el = c.target.nodeType === 1 ? c.target : c.target.parentElement;
      var figlio = el && el.closest(".bar-stato>*,.avanzamento>*");
      if (figlio) figli.add(figlio);
    });
    figli.forEach(function (f) { f.toggleAttribute("data-mosso"); });
  }).observe(document.body, { childList: true, subtree: true, characterData: true });
})();

// ========== opzione e interruttore ==========
// l'interruttore che salva da solo (data-salva): il clic non lo sposta, lo sposta finito(true) a salvataggio riuscito
(function () {
  "use strict";
  document.addEventListener("click", function (e) {
    var el = e.target;
    if (!el.matches || !el.matches("input[type=checkbox][data-salva]")) return;
    var acceso = el.checked, fatto = false; // durante il clic la casella è già cambiata; preventDefault la rimette com'era
    e.preventDefault();
    if (el.getAttribute("aria-busy") === "true") return;
    el.setAttribute("aria-busy", "true");
    function finito(riuscito) {
      if (fatto) return;
      fatto = true;
      el.removeAttribute("aria-busy");
      if (!riuscito) return;
      var cambia = el.checked !== acceso; // prima di defaultChecked, che su un modulo azzerato nell'attesa sposta anche checked
      el.checked = el.defaultChecked = acceso; // è salvato: reset() e «Annulla» non lo rimettono indietro
      if (!cambia) return;
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
    }
    // a clic finito: chi risponde subito verrebbe annullato dal preventDefault
    setTimeout(function () { el.dispatchEvent(new CustomEvent("salva", { bubbles: true, detail: { acceso: acceso, finito: finito } })); });
  }, true);
})();

// ========== finestra: apertura, «Annulla», tocco fuori, fuoco, tastiera del telefono ==========
(function () {
  "use strict";
  var Finestra = window.HTMLDialogElement;
  if (!Finestra || !Finestra.prototype.showModal) return;

  var CAMPI = "input:not([type=hidden]),select,textarea,[contenteditable]:not([contenteditable=false])";
  var radice = document.documentElement;
  var dito = matchMedia("(pointer:coarse)").matches, tasti = false; // con che cosa si sta usando la pagina
  var cliccato = null; // l'ultimo comando premuto: Safari non gli dà il fuoco col clic
  var comando = null; // il comando che sta aprendo, se è un clic
  var velo = null; // la finestra sul cui velo è cominciata la pressione
  var aperte = new WeakMap();
  var basi = new WeakMap(); // il comando di partenza, fuori da ogni finestra: serve se la prima si chiude mentre se ne apre un'altra

  // dal fuori del rettangolo, non solo dal bersaglio: col dito il rilascio ha il bersaglio della pressione
  function fuori(d, e) {
    var r = d.getBoundingClientRect();
    return e.target === d && (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom);
  }
  document.addEventListener("pointerdown", function (e) {
    dito = e.pointerType !== "mouse";
    tasti = false;
    var d = e.target;
    velo = e.button === 0 && d.matches && d.matches("dialog.foglio[open]") && fuori(d, e) ? d : null;
  }, true);
  document.addEventListener("pointerup", function (e) { if (velo && !fuori(velo, e)) velo = null; }, true);
  document.addEventListener("pointercancel", function () { velo = null; }, true);
  document.addEventListener("keydown", function (e) {
    // scrivere sulla tastiera del telefono non vuol dire usare la tastiera
    if (!e.target.matches("input,textarea,select") || /^(Tab|Escape)$/.test(e.key)) tasti = true;
  }, true);
  document.addEventListener("click", function (e) { if (e.target.closest) cliccato = e.target.closest("a,button,summary,[role=button],[data-menu]"); }, true);

  // una voce di menu a quel punto è chiusa, e un riquadro lo chiude la finestra: conta chi li ha aperti (pindotDa), risalendo.
  // Il riquadro che contiene la finestra invece resta aperto
  function origine(el, d) {
    var m, visti = [];
    while (el && el.closest && (m = el.closest(".menu,.riquadro[popover]")) && !m.contains(d) && visti.indexOf(m) < 0 && m.pindotDa && m.pindotDa.isConnected) {
      visti.push(m);
      el = m.pindotDa;
    }
    return el;
  }

  // aprire d (finestra o menu) può chiudere un riquadro senza che WebKit lo dica (niente «toggle»): le finestre rimaste dentro, modali e
  // invisibili, bloccherebbero la pagina
  function sepolte(d) {
    if (d.showPopover) document.querySelectorAll(".riquadro[popover]:not(:popover-open) dialog:modal").forEach(function (x) { if (x !== d) x.close(); });
  }
  window.pindot.sepolte = sepolte; // per il menu

  var apriNativo = Finestra.prototype.showModal;
  Finestra.prototype.showModal = function () {
    var d = this;
    if (!d.classList.contains("foglio") || d.open || !d.isConnected) return apriNativo.apply(d, arguments);
    var prima = document.activeElement;
    var da = origine(comando || (prima && prima !== document.body ? prima : cliccato), d);
    var catena = [];
    for (var p = da && da.parentElement; p && p !== document.body; p = p.parentElement) catena.push(p);
    var scelto = d.matches("[autofocus]") || Array.from(d.querySelectorAll("[autofocus]")).some(function (x) { return x.closest("dialog") === d; });
    // col dito la tastiera non deve aprirsi da sola: il fuoco va alla finestra, prima che il browser scelga un campo
    var fermo = !scelto && dito && !tasti;
    if (fermo) { d.tabIndex = -1; d.setAttribute("autofocus", ""); }
    if (innerWidth > radice.clientWidth) radice.style.scrollbarGutter = "stable"; // la pagina non si sposta quando si blocca
    try { apriNativo.apply(d, arguments); } catch (e) {
      if (fermo) d.removeAttribute("autofocus");
      if (!document.querySelector("dialog.foglio:modal")) radice.style.scrollbarGutter = "";
      throw e;
    }
    sepolte(d);
    aperte.set(d, { da: da, prima: prima, catena: catena });
    var su = da && da.closest && da.closest("dialog.foglio");
    basi.set(d, su && basi.get(su) || da);
    misura(d);
    if (fermo) { d.removeAttribute("autofocus"); d.focus({ preventScroll: true }); }
    else if (!scelto) {
      var campo = Array.from(d.querySelectorAll(CAMPI)).find(function (c) { return !c.matches(":disabled") && c.getClientRects().length; });
      if (campo) campo.focus();
    }
  };

  function fuoco(el) {
    if (!el.isConnected) return false;
    el.focus({ preventScroll: true, focusVisible: tasti });
    return document.activeElement === el;
  }

  // «close» non risale: si ascolta in discesa, prima degli ascoltatori dell'app, che così possono spostare il fuoco
  document.addEventListener("close", function (e) {
    var d = e.target, a = aperte.get(d);
    if (!a || d.open) return; // non è nostra, o è già stata riaperta
    aperte.delete(d);
    if (!document.querySelector("dialog.foglio:modal")) radice.style.scrollbarGutter = "";
    var ora = document.activeElement;
    if (ora && ora !== document.body && ora !== a.prima && !d.contains(ora)) return; // l'app l'ha già spostato
    if (a.da && fuoco(a.da)) return;
    var base = basi.get(d);
    if (base && fuoco(base)) return;
    // chi l'ha aperta non c'è più (una riga cancellata): il fuoco resta lì vicino, non in cima alla pagina
    var vicino = a.catena.find(function (x) { return x.isConnected && x.getClientRects().length; });
    if (!vicino) return;
    if (!vicino.hasAttribute("tabindex")) {
      vicino.tabIndex = -1;
      vicino.addEventListener("blur", function () { vicino.removeAttribute("tabindex"); }, { once: true });
    }
    vicino.focus({ preventScroll: true, focusVisible: tasti });
  }, true);

  // su window: viene dopo gli ascoltatori dell'app su document, che così possono annullare il clic
  addEventListener("click", function (e) {
    var t = e.target, d = velo;
    velo = null;
    if (e.defaultPrevented || !t.closest) return;
    // tocco fuori: solo se non c'è niente da perdere
    // il modulo dell'avviso del server non è suo
    if (d && t === d && d.getAttribute("role") !== "alertdialog" && !d.querySelector("form:not(.toast form)," + CAMPI)) return d.close();
    var chiude = t.closest("[data-chiudi]");
    if (chiude) {
      d = chiude.closest("dialog.foglio");
      if (!d || !d.open) return;
      e.preventDefault(); // command="close" non chiude una seconda volta
      d.querySelectorAll("form").forEach(function (f) { HTMLFormElement.prototype.reset.call(f); });
      return d.close();
    }
    var apre = t.closest('[data-foglio],[commandfor][command="show-modal"]');
    d = apre && document.getElementById(apre.getAttribute("data-foglio") || apre.getAttribute("commandfor"));
    if (!d || !d.matches("dialog.foglio")) return;
    e.preventDefault(); // una strada sola anche dove il browser capisce command
    if (d.open) return;
    window.pindot.svela(d); // in un pannello di linguette chiuso sarebbe modale e invisibile
    comando = apre;
    try { d.showModal(); } finally { comando = null; }
    if (!d.getClientRects().length) d.close(); // linguetta spenta o sezione chiusa: modale e invisibile bloccherebbe la pagina
  });

  // Il conto della tastiera è di Basecoat 1.5.2 (drawer.js), Copyright (c) 2025 Ronan Berder, licenza MIT.
  // Si annulla da solo dove il browser accorcia già la pagina, e non segue lo zoom con le dita
  var vista = window.visualViewport;
  function misura(d) {
    var coperta = vista && vista.scale === 1 && innerHeight - vista.height >= 1;
    var valori = coperta && { sopra: vista.offsetTop, sotto: Math.max(0, innerHeight - vista.height - vista.offsetTop), alta: vista.height };
    ["sopra", "sotto", "alta"].forEach(function (n) {
      if (valori) d.style.setProperty("--finestra-" + n, valori[n] + "px");
      else d.style.removeProperty("--finestra-" + n);
    });
    window.pindot.tirabile(d);
  }
  function segui() { document.querySelectorAll("dialog.foglio[open]").forEach(misura); }
  if (vista) {
    var alta = vista.height * vista.scale; // lo zoom con le dita non la cambia, né ingrandendo né tornando
    vista.addEventListener("scroll", segui);
    vista.addEventListener("resize", function () {
      segui();
      var prima = alta;
      alta = vista.height * vista.scale;
      if (prima - alta <= 1) return;
      // la finestra si è accorciata: il campo in cui si scrive torna in vista
      var c = document.activeElement;
      if (c && c.matches("input,textarea,select") && c.closest("dialog.foglio")) c.scrollIntoView({ block: "nearest" });
    });
  }

  // il server la vuole già aperta (dopo un errore). Con «open» scritto si vede anche senza script.
  // Un giro dopo: le linguette hanno già chiuso i pannelli, e il fuoco va a un campo che si vede
  setTimeout(function () {
    document.querySelectorAll("dialog.foglio[data-aperto]").forEach(function (d) {
      d.removeAttribute("open");
      d.showModal();
    });
  });
})();

// ========== foglio dal basso: si chiude trascinandolo in giù ==========
// La finestra dal titolo e da ciò che gli sta sopra, il menu da tutta la sua superficie, dove c'è data-tira: lo mette e lo toglie
// solo tirabile(). Vale come Esc.
// Sta prima del menu: il suo ascoltatore del clic deve arrivare prima.
(function () {
  "use strict";
  // PARTE: quanto scende il dito prima che sia un trascinamento; STRAPPO in px/ms, contato sugli ultimi ULTIMI_MS
  var PARTE = 10, STRAPPO = .5, ULTIMI_MS = 100, QUOTA = 1 / 3, CLIC_MS = 450;
  var telefono = matchMedia("(max-width:519.98px)"), grosso = matchMedia("(pointer:coarse)"), ridotto = matchMedia("(prefers-reduced-motion:reduce)");
  var tiro = null, uscita = null, trascinato = false, fermo = null; // fermo: un dito su un comando sopra il titolo, che non trascina

  function pulisci(d) {
    if (!d.pindotMosso) return;
    d.pindotMosso = false;
    d.style.transform = d.style.transition = "";
  }

  // sopra il titolo un comando o un campo non trascina; dentro il titolo sì, come il testo
  function comando(t, titolo) {
    var c = !titolo.contains(t) && t.closest("a[href],button,input,select,textarea,label,summary,[role=button],[contenteditable],[tabindex]");
    var d = titolo.closest("dialog"); // conta solo ciò che sta dentro: non un contenitore della pagina col tabindex
    return !!c && c !== d && d.contains(c);
  }

  function puoScorrere(x) { return /auto|scroll/.test(getComputedStyle(x).overflowY); }
  // fra il punto toccato e la finestra c'è qualcosa che scorre in giù
  function scorre(x, d) {
    for (; x !== d; x = x.parentElement) if (x.scrollHeight > x.clientHeight && puoScorrere(x)) return true;
    return false;
  }

  // il dito è in un riquadro o un avviso scritto dentro la finestra, anche in un pezzo sopra il titolo
  function aParte(x, d) { var s = x.closest(".toast,[popover]"); return !!s && s !== d && d.contains(s); }

  // preventDefault sul movimento di un dito solo: senza, dopo uno strappo Chromium si mangia il tocco successivo.
  // Con due dita no: ingrandiscono. E il testo lungo di un avviso dentro il menu continua a scorrere
  // Entro PARTE nemmeno: in Safari un movimento annullato toglie il clic al dito che trema
  function tieni(e) {
    var t = e.touches[0], su = e.currentTarget, d = su.closest("dialog");
    if (!d) return; // portato dall'app fuori dalla finestra
    var titolo = d.matches(".foglio") && titoloDi(d);
    // sulla finestra e sul modulo contano solo i tocchi nei loro margini: il contenuto scorre come sempre
    if (titolo && titolo !== su && (su === d || su === titolo.parentElement) && e.target !== su) return;
    if (!e.cancelable || e.touches.length !== 1 || aParte(e.target, d) || e.target.closest("dialog") !== d) return;
    if (fermo && fermo.scorre) return;
    var p = tiro || fermo;
    // partiti da sopra il titolo, di lato e prima del gesto non si annulla: uno slider, una riga che scorre
    if (p && p.lato && (!tiro || tiro.base === null) && Math.abs(t.clientX - p.x) >= Math.abs(t.clientY - p.y)) return;
    if (!p || Math.hypot(t.clientX - p.x, t.clientY - p.y) > PARTE) e.preventDefault();
  }

  function titoloDi(d) { return d.querySelector(":scope>.sh-t,:scope>form>.sh-t"); }
  // la zona che fa da maniglia: il titolo e ciò che gli sta sopra. Non le superfici a parte (menu, riquadro, avviso)
  function zona(d, titolo) {
    var z = [titolo];
    for (var e = titolo; e !== d; e = e.parentElement)
      for (var x = e.previousElementSibling; x; x = x.previousElementSibling) if (!x.matches("dialog,[popover],.toast")) z.push(x);
    return z;
  }

  // una superficie che scorre resta al dito che la scorre, e a pagina ingrandita il dito la sposta
  function tirabile(d) {
    if ((!tiro || tiro.d !== d) && (!uscita || uscita.d !== d)) pulisci(d); // riaperta dopo un «movimento ridotto»: niente resti
    var titolo = d.matches(".foglio") && titoloDi(d), menu = d.matches(".menu");
    var vv = window.visualViewport, intera = !(vv && vv.scale > 1.01);
    d.toggleAttribute("data-tira", intera && (menu ? d.matches("[data-modo=foglio][open]")
      : !!titolo && d.matches(":modal") && d.getAttribute("role") !== "alertdialog" && telefono.matches && grosso.matches));
    // si misura con la maniglia addosso: è anche lei a poter far scorrere il menu. La finestra intera scorre sugli schermi bassi
    if (d.scrollHeight > d.clientHeight || titolo && titolo.scrollHeight > titolo.clientHeight) d.removeAttribute("data-tira");
    var z = !d.hasAttribute("data-tira") ? [] : menu ? [d] : zona(d, titolo);
    // chi può scorrere in giù, anche se ora è vuoto, non prende il touch-action di pindot.css: per lui decide lo script
    z.slice(1).forEach(function (x) { if (!menu) x.toggleAttribute("data-scorre", puoScorrere(x)); });
    if (titolo && z.length > 1) z.push(d, titolo.parentElement); // i margini fra i pezzi: di loro contano solo i tocchi sul contenitore
    (d.pindotZona || []).forEach(function (x) { x.removeEventListener("touchmove", tieni, { passive: false }); });
    (d.pindotZona = z).forEach(function (x) { x.addEventListener("touchmove", tieni, { passive: false }); });
  }
  window.pindot.tirabile = tirabile; // per la finestra, il menu e l'avviso

  function ricalcola() { document.querySelectorAll("dialog.foglio[open],dialog.menu[open]").forEach(tirabile); }
  window.addEventListener("resize", ricalcola);
  if (window.visualViewport) window.visualViewport.addEventListener("resize", ricalcola); // l'ingrandimento con le dita

  // il gesto cade: la finestra si è chiusa o è stata tolta intanto
  function molla() {
    if (tiro) pulisci(tiro.d);
    tiro = null;
  }

  // come Esc: l'app può trattenerla
  function chiudi(d) {
    if (d.requestClose) return d.requestClose();
    if (d.dispatchEvent(new Event("cancel", { cancelable: true }))) d.close();
  }

  document.addEventListener("pointerdown", function (e) {
    // un secondo dito ingrandisce la pagina, anche senza pointercancel: il foglio torna su.
    // Uno primo nuovo: il gesto di prima è rimasto senza fine
    molla();
    fermo = null;
    if (!e.isPrimary || !e.target.closest) return;
    trascinato = false;
    var d = e.target.closest("dialog");
    if (!d || !d.matches(".foglio,.menu") || uscita && uscita.d === d) return;
    tirabile(d); // il contenuto può essere cambiato a dialog aperto
    if (e.pointerType === "mouse" || !d.hasAttribute("data-tira") || aParte(e.target, d)) return;
    var lato = false; // comincia da un pezzo sopra il titolo: lì di lato può esserci qualcosa da scorrere
    if (d.matches(".foglio")) {
      // da tutto ciò che sta fra la cima e il titolo compreso
      var t = titoloDi(d), su = zona(d, t).some(function (x) { return x.contains(e.target); })
        || (e.target === d || e.target === t.parentElement) && e.clientY <= t.getBoundingClientRect().bottom;
      if (!su) return;
      if (scorre(e.target, d)) return void (fermo = { scorre: true }); // resta al dito che lo scorre
      // in giù va fermato lo stesso, se no Chromium si mangia il tocco dopo
      lato = !t.contains(e.target) && e.target !== d && e.target !== t.parentElement;
      if (comando(e.target, t)) return void (fermo = { x: e.clientX, y: e.clientY, lato: lato });
    }
    var r = d.getBoundingClientRect(); // anche il velo ha per bersaglio il dialog
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) return;
    tiro = { d: d, lato: lato, id: e.pointerId, x: e.clientX, y: e.clientY, base: null, ora: 0, passi: [{ t: e.timeStamp, y: e.clientY }] };
  }, true);

  document.addEventListener("pointermove", function (e) {
    var g = tiro;
    if (!g || e.pointerId !== g.id) return;
    if (!g.d.open || !g.d.isConnected) return molla();
    g.passi.push({ t: e.timeStamp, y: e.clientY });
    var giu = e.clientY - g.y;
    if (g.base === null) {
      if (giu <= PARTE || Math.abs(e.clientX - g.x) > giu) return; // un tocco, o un gesto di lato
      // da dove il foglio è, anche mentre sta ancora entrando o tornando su: niente salti
      // meno la soglia e basta: un primo passo lungo (uno strappo) non lascia il foglio indietro
      g.base = new DOMMatrix(getComputedStyle(g.d).transform).m42 - PARTE;
      g.d.style.transition = "none";
      g.d.pindotMosso = true;
    }
    g.ora = Math.max(0, g.base + giu);
    g.d.style.transform = "translateY(" + g.ora + "px)";
  }, true);

  function lascia(e) {
    var g = tiro;
    if (!g || e.pointerId !== g.id) return;
    var d = g.d;
    if (g.base === null || !d.open || !d.isConnected) return molla();
    tiro = null;
    trascinato = true;
    setTimeout(function () { trascinato = false; }, CLIC_MS); // il clic, se arriva, arriva subito
    var p = g.passi.filter(function (x) { return e.timeStamp - x.t < ULTIMI_MS; });
    var v = p.length > 1 ? (p[p.length - 1].y - p[0].y) / (p[p.length - 1].t - p[0].t || 1) : 0;
    // oltre la quota torna su solo chi la rimanda indietro: un tremolio al rilascio non conta
    var chiude = e.type === "pointerup" && (v > STRAPPO || v > -STRAPPO && g.ora > d.offsetHeight * QUOTA);
    function via() {
      uscita = null;
      d.offsetHeight; // la transizione riparte da dov'è il dito
      d.style.transition = "";
      if (chiude && d.open) chiudi(d);
      if (d.open || !ridotto.matches) pulisci(d); // col movimento ridotto svanisce da dov'è
    }
    if (!chiude || ridotto.matches || CSS.supports("overlay", "auto")) return via();
    // senza «overlay» (Safari, Firefox) chiusa sparirebbe di colpo: prima scende, poi si chiude
    d.style.transform = "translateY(100%)";
    uscita = { d: d, a: d.animate([{ transform: "translateY(" + g.ora + "px)" }, { transform: "translateY(100%)" }], {
      duration: window.pindot.durata(d, "--durata-normale", 240), easing: getComputedStyle(d).getPropertyValue("--movimento-curva-foglio").trim() || "ease" }) };
    uscita.a.onfinish = via;
  }
  document.addEventListener("pointerup", lascia, true);
  document.addEventListener("pointercancel", lascia, true);

  // chiusa da altri (Esc, Indietro, l'app) a metà del gesto o della discesa
  document.addEventListener("close", function (e) {
    if (tiro && tiro.d === e.target) molla();
    if (!uscita || uscita.d !== e.target) return;
    uscita.a.cancel();
    pulisci(uscita.d);
    uscita = null;
  }, true);

  // dopo un trascinamento il clic non è un tocco: non deve azionare la voce da cui si è partiti.
  // E sul foglio che sta scendendo per chiudersi non si preme più niente
  window.addEventListener("click", function (e) {
    if (!(uscita && uscita.d.contains(e.target)) && !(trascinato && e.detail)) return;
    trascinato = false;
    e.preventDefault();
    e.stopImmediatePropagation();
  }, true);
})();

// ========== menu ==========
// Un dialog.menu solo: popover accanto al comando col mouse o la tastiera, foglio dal basso (showModal) col dito.
// I contrassegni del dito e del clic stanno su window, per arrivare prima degli ascoltatori su document.
(function () {
  "use strict";

  var PAUSA_LUNGA = 450, SPOSTA_MAX = 10, BORDO = 8, STACCO = 4, RICERCA_MS = 700;
  var FUOCO = "a[href],button,input,select,textarea,summary,[tabindex]";
  var modo = matchMedia("(pointer: coarse)").matches ? "tocco" : "mouse"; // l'ultimo modo usato: "mouse", "tocco", "tasti"
  var aperto = null, premuto = null, puntatore = null, mangia = false, eraAperto = null, giuFuori = false, scelto = false, cercato = "", cercatoAlle = 0, daChi = null, invio = null;

  function ferma(e) { e.preventDefault(); e.stopImmediatePropagation(); }
  function menuDi(id) { var m = id && document.getElementById(id); return m && m.matches("dialog.menu") ? m : null; }
  function comandoDi(el) { var b = el.closest && el.closest("[popovertarget]"); return b && menuDi(b.getAttribute("popovertarget")) ? b : null; }
  function comandiDi(m) { return m.id ? Array.from(document.querySelectorAll('[popovertarget="' + CSS.escape(m.id) + '"]')) : []; }
  function voci(m) { return Array.from(m.querySelectorAll(".menu-v")).filter(function (v) { return !v.disabled && v.getClientRects().length; }); }
  // senza popover (iOS 16) «:popover-open» è un errore, non un no
  function eAperto(m) { return m.open || !!m.showPopover && m.matches(":popover-open"); }
  function dentro(r, x, y) { return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom; }
  // un campo di testo tiene il menu del browser
  function oggetto(t) {
    var og = t.closest && t.closest("[data-menu]");
    return og && menuDi(og.getAttribute("data-menu")) && !t.closest("input,textarea,select,[contenteditable]:not([contenteditable=false]),dialog.menu") ? og : null;
  }
  // il ⋯ dentro un oggetto con menu: col dito mostra il suo nome (primo blocco), non apre anche il menu
  function iconaDentro(t, og) {
    var c = window.pindot.soloIcona(t);
    return !!c && c !== og && og.contains(c);
  }

  function piazza() {
    if (!aperto || aperto.m.dataset.modo === "foglio") return;
    var m = aperto.m, a = aperto.ancora, r = a.nodeType ? a.getBoundingClientRect() : { left: a.x, right: a.x, top: a.y, bottom: a.y }, stacco = a.nodeType ? STACCO : 0;
    // comando nella barra: sopra e sotto si sta fuori dal suo gruppo (dalla barra, se è fissa e piena), per non coprirne il bordo
    var g = a.nodeType && a.closest(".acts,.bar-stato"), fissa = g && matchMedia("(min-width:760px)").matches && g.closest(".bar.fissa");
    var v = g ? (fissa || g).getBoundingClientRect() : r;
    m.style.left = m.style.top = "0px"; // si misura da un angolo: vicino a un bordo si stringerebbe
    var w = m.offsetWidth, h = m.offsetHeight, vw = document.documentElement.clientWidth, vh = document.documentElement.clientHeight;
    var sinistra = r.left + w > vw - BORDO, su = v.bottom + stacco + h > vh - BORDO && v.top - stacco - h >= BORDO;
    m.style.left = Math.max(BORDO, Math.min(sinistra ? r.right - w : r.left, vw - w - BORDO)) + "px";
    m.style.top = Math.max(BORDO, Math.min(su ? v.top - stacco - h : v.bottom + stacco, vh - h - BORDO)) + "px";
    m.style.transformOrigin = (sinistra ? "right " : "left ") + (su ? "bottom" : "top");
  }

  // tolto dalla pagina, o chiuso ma «close» non è ancora arrivato (arriva al disegno dopo): non è più aperto
  function scorda() { if (aperto && !(aperto.m.isConnected && eAperto(aperto.m))) finito(); }

  // la domanda di conferma allunga il menu: il fondo e il lato destro tornano dentro, il pulsante resta sotto il dito
  function rientra() {
    if (!aperto || aperto.m.dataset.modo === "foglio") return;
    var m = aperto.m, l = parseFloat(m.style.left), t = parseFloat(m.style.top);
    m.style.left = "0px"; // la larghezza vera: contro il bordo andrebbe a capo
    m.style.left = Math.max(BORDO, Math.min(l, document.documentElement.clientWidth - m.offsetWidth - BORDO)) + "px";
    m.style.top = Math.max(BORDO, Math.min(t, document.documentElement.clientHeight - m.offsetHeight - BORDO)) + "px";
  }

  // ancora: elemento o punto accanto a cui stare; da: dove torna il fuoco (e dove lo riporta una finestra aperta da una voce)
  function apri(m, ancora, da, come) {
    chiudi();
    if (eAperto(m)) return; // aperto dallo script dell'app: non si tocca
    var tocco = come === "tocco" || !m.showPopover, prima = document.activeElement; // senza popover: sempre a foglio
    m.dataset.modo = tocco ? "foglio" : come === "tasti" ? "tasti" : "riquadro";
    m.tabIndex = -1;
    m.style.left = m.style.top = m.style.transformOrigin = ""; // il posto di un riquadro di prima non vale per il foglio
    if (tocco) m.removeAttribute("role"); else m.setAttribute("role", "menu");
    m.querySelectorAll(".menu-v").forEach(function (v) { if (tocco) v.removeAttribute("role"); else v.setAttribute("role", "menuitem"); });
    // con la barra di scorrimento classica la pagina non si sposta quando si blocca, come per la finestra
    if (tocco && innerWidth > document.documentElement.clientWidth) document.documentElement.style.scrollbarGutter = "stable";
    if (tocco) m.showModal(); else m.showPopover();
    window.pindot.sepolte(m);
    window.pindot.tirabile(m);
    m.pindotDa = da;
    aperto = { m: m, ancora: ancora, da: da, prima: prima };
    comandiDi(m).concat(da && da.matches && da.matches("[aria-haspopup]") ? da : []).forEach(function (c) { c.setAttribute("aria-expanded", "true"); });
    cercato = "";
    m.scrollTop = 0;
    piazza();
    // col mouse e col dito il fuoco sta sul menu: nessuna voce sembra scelta. Da tastiera parte dalla prima che si può usare
    var lista = come === "tasti" ? voci(m) : [];
    (lista.find(function (v) { return v.getAttribute("aria-disabled") !== "true"; }) || lista[0] || m).focus({ preventScroll: true, focusVisible: come === "tasti" });
  }

  function finito() {
    var a = aperto;
    if (!a) return;
    aperto = null;
    comandiDi(a.m).concat(a.da && a.da.matches && a.da.matches("[aria-haspopup]") ? a.da : []).forEach(function (c) { c.setAttribute("aria-expanded", "false"); });
    // il fuoco torna da dove si è partiti, se nel frattempo nessuno se l'è preso
    var f = document.activeElement, torna = a.da && a.da.matches && a.da.matches(FUOCO) ? a.da : a.prima;
    // in una finestra WebKit lo rende a lei, che l'aveva prima: contiene il ⋯, quindi vale come nessuno
    if ((!f || f === document.body || a.m.contains(f) || f === a.prima && f.matches("dialog") && f.contains(torna)) && torna && torna.focus) torna.focus({ preventScroll: true, focusVisible: modo === "tasti" });
    if (a.m.dataset.modo === "foglio" && !document.querySelector("dialog.foglio:modal")) document.documentElement.style.scrollbarGutter = "";
    // un menu creato da window.menu se ne va, dopo la sua uscita
    if ("creato" in a.m.dataset) Promise.allSettled(a.m.getAnimations().map(function (x) { return x.finished; })).then(function () { a.m.remove(); });
  }

  function chiudi() {
    if (!aperto) return;
    var m = aperto.m;
    if (m.open) m.close();
    else if (m.isConnected && eAperto(m)) m.hidePopover();
    finito();
  }
  // le chiusure del browser: Esc, Indietro, clic fuori
  function chiuso(e) {
    if (!aperto) return;
    if (e.target === aperto.m) { if (!eAperto(e.target)) finito(); }
    else if (e.type === "close" && e.target.contains(aperto.m)) chiudi(); // l'app ha chiuso la finestra che lo contiene
  }
  window.addEventListener("close", chiuso, true); // su window: prima che la finestra ridia il fuoco, a pagina non più inerte
  document.addEventListener("toggle", chiuso, true);

  function apriOggetto(og, come, punto) {
    var m = menuDi(og.getAttribute("data-menu")), f = document.activeElement;
    // un oggetto che non prende il fuoco lo cede a chi l'aveva dentro, o al suo ⋯
    var da = og.matches(FUOCO) ? og : f !== document.body && og.contains(f) ? f : comandiDi(m)[0] || og;
    apri(m, punto || og, da, come);
  }

  // ----- dito e mouse -----
  function annulla() { if (premuto) { clearTimeout(premuto.t); premuto = null; } }
  window.addEventListener("pointerdown", function (e) {
    modo = e.pointerType === "touch" || e.pointerType === "pen" ? "tocco" : "mouse";
    mangia = false;
    puntatore = e.pointerId;
    annulla();
    scorda();
    daChi = aperto && aperto.da && aperto.da.contains && aperto.da.contains(e.target) ? aperto.da : null;
    giuFuori = !!aperto && e.target === aperto.m && !dentro(aperto.m.getBoundingClientRect(), e.clientX, e.clientY);
    var c = comandoDi(e.target);
    eraAperto = c && aperto && aperto.m.id === c.getAttribute("popovertarget") ? c : null;
    // si guarda ora: sul Mac il clic destro seleziona la parola prima di «contextmenu»
    var s = getSelection();
    scelto = !!s && !s.isCollapsed && s.rangeCount > 0 && Array.from(s.getRangeAt(0).getClientRects()).some(function (r) { return dentro(r, e.clientX, e.clientY); });
    if (modo === "mouse" || e.isPrimary === false) return;
    var og = oggetto(e.target);
    if (!og || iconaDentro(e.target, og)) return;
    var p = premuto = { x: e.clientX, y: e.clientY };
    p.t = setTimeout(function () { // iPhone non manda «contextmenu»
      premuto = null;
      if (!og.isConnected) return;
      mangia = true; // il rilascio non deve far scattare né la riga né una voce
      apriOggetto(og, "tocco");
    }, PAUSA_LUNGA);
  }, true);
  window.addEventListener("pointermove", function (e) {
    if (premuto && Math.hypot(e.clientX - premuto.x, e.clientY - premuto.y) > SPOSTA_MAX) annulla();
  }, true);
  function lasciato() {
    annulla();
    if (mangia) setTimeout(function () { mangia = false; }, PAUSA_LUNGA); // il clic, se arriva, arriva subito
  }
  window.addEventListener("pointerup", lasciato, true);
  window.addEventListener("pointercancel", lasciato, true);
  window.addEventListener("resize", piazza);
  document.addEventListener("scroll", function (e) {
    annulla();
    if (aperto && e.target !== aperto.m) piazza();
  }, true);
  // col mouse la voce sotto il puntatore ha il fuoco (solo se il puntatore si muove: un menu nato sotto non sceglie)
  document.addEventListener("pointermove", function (e) {
    if (e.pointerType !== "mouse" || !aperto || aperto.m.dataset.modo === "foglio") return;
    // col tasto ancora giù il puntatore può essere catturato dal menu: conta chi c'è sotto
    var t = e.buttons ? document.elementFromPoint(e.clientX, e.clientY) : e.target;
    if (!t || !aperto.m.contains(t)) return;
    var v = t.closest(".menu-v:not(:disabled)") || aperto.m;
    if (v !== document.activeElement) v.focus({ preventScroll: true });
  });

  // ----- clic -----
  window.addEventListener("click", function (e) {
    if (mangia) { mangia = false; return ferma(e); }
    var v = aperto && e.target.closest && e.target.closest(".menu-v");
    if (!v || !aperto.m.contains(v)) return;
    if (v.getAttribute("aria-disabled") === "true") return ferma(e);
    if (v.hasAttribute("data-conferma")) setTimeout(rientra); // dopo che la domanda è scritta
    // chi apre una finestra e i pulsanti semplici: il menu si chiude prima, così l'app porta il fuoco dove vuole
    if (!v.hasAttribute("data-conferma") && v.matches("[data-foglio],button[type=button]")) chiudi();
  }, true);
  document.addEventListener("click", function (e) {
    var c = comandoDi(e.target);
    if (c && !e.defaultPrevented) {
      e.preventDefault(); // il popover lo apre lo script: accanto al comando, o a foglio
      scorda();
      var m = menuDi(c.getAttribute("popovertarget")), era = eraAperto === c;
      eraAperto = null;
      if (era || aperto && aperto.m === m) return chiudi(); // il secondo clic chiude, non riapre
      return apri(m, c, c, modo);
    }
    if (!aperto) return;
    var a = aperto;
    if (e.target === a.m) { // il velo del foglio
      if (giuFuori && !dentro(a.m.getBoundingClientRect(), e.clientX, e.clientY)) chiudi();
      return;
    }
    var v = e.target.closest(".menu-v");
    // dopo il gesto: un modulo chiuso o tolto prima non partirebbe
    if (v && a.m.contains(v)) setTimeout(function () { if (aperto === a) chiudi(); });
  });

  // ----- tasto destro (il browser tiene il suo ovunque, tranne sugli oggetti con un menu) -----
  document.addEventListener("contextmenu", function (e) {
    if (modo === "tocco" && mangia) return e.preventDefault(); // già aperto dalla pressione lunga: su Android arrivano tutti e due
    if (modo === "tasti" && aperto && aperto.m.contains(e.target)) return e.preventDefault(); // Windows lo manda dopo il tasto Menu
    var og = oggetto(e.target);
    if (!og || scelto && modo !== "tasti" || modo === "tocco" && iconaDentro(e.target, og)) return;
    e.preventDefault();
    annulla();
    if (modo === "tocco") mangia = true;
    apriOggetto(og, modo, modo === "mouse" ? { x: e.clientX, y: e.clientY } : null);
    // WebKit e Firefox mandano «contextmenu» a tasto giù: senza cattura il rilascio chiude il popover come un clic fuori
    if (modo === "mouse" && puntatore !== null) menuDi(og.getAttribute("data-menu")).setPointerCapture(puntatore);
  });

  // ----- tastiera -----
  // Ricerca per lettera adattata da Basecoat 1.5.2 (dropdown-menu.js). MIT License, Copyright (c) 2025 Ronan Berder:
  // Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation
  // files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy,
  // modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software
  // is furnished to do so, subject to the following conditions: The above copyright notice and this permission notice shall be
  // included in all copies or substantial portions of the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
  // KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE
  // AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
  // WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
  // OTHER DEALINGS IN THE SOFTWARE.
  function perLettera(lista, i, k) {
    var ora = Date.now(), c = k.toLocaleLowerCase();
    cercato = ora - cercatoAlle > RICERCA_MS ? c : cercato + c;
    cercatoAlle = ora;
    var ripetuta = cercato.split("").every(function (x) { return x === c; }), cosa = ripetuta ? c : cercato;
    var da = ripetuta ? i + 1 : Math.max(i, 0);
    for (var o = 0; o < lista.length; o++) {
      var j = (da + o) % lista.length, v = lista[j];
      if ((v.getAttribute("aria-label") || v.textContent.trim()).toLocaleLowerCase().startsWith(cosa)) return j;
    }
    return i;
  }

  window.addEventListener("keydown", function (e) {
    modo = "tasti";
    eraAperto = null;
    mangia = false;
    daChi = null;
    var k = e.key, t = e.target;
    // Invio o Spazio tenuti giù: se il fuoco si è spostato, le ripetizioni non premono il nuovo (né inviano la finestra appena aperta)
    if (k === "Enter" || k === " ") {
      if (!e.repeat) invio = t;
      else if (t !== invio) return e.preventDefault();
    }
    if (k === "ContextMenu" || k === "F10" && e.shiftKey) {
      var og = oggetto(t);
      if (og) { e.preventDefault(); apriOggetto(og, "tasti"); }
      return;
    }
    if (!aperto || aperto.m.getAttribute("role") !== "menu" || !aperto.m.contains(t)) return;
    if (k === "Tab") return chiudi(); // il Tab prosegue da dove si era
    if (k === "Enter" && e.repeat) return e.preventDefault(); // Invio tenuto giù non sceglie una voce, né la ripete se la pagina è lenta a chiudere il menu
    var lista = voci(aperto.m), n = lista.length, i = lista.indexOf(document.activeElement);
    if (!n) return;
    if (k === "ArrowDown") i = (i + 1) % n;
    else if (k === "ArrowUp") i = i < 0 ? n - 1 : (i - 1 + n) % n;
    else if (k === "Home") i = 0;
    else if (k === "End") i = n - 1;
    // in un menu Spazio vale anche sui collegamenti, una volta per pressione
    else if (k === " " && t.matches("a.menu-v")) { e.preventDefault(); if (!e.repeat) t.click(); return; }
    else if (k.length === 1 && k !== " " && !e.ctrlKey && !e.metaKey && !e.altKey && !e.isComposing) i = perLettera(lista, i, k);
    else return;
    e.preventDefault();
    if (lista[i]) lista[i].focus();
  }, true);

  // ----- da script -----
  function daLista(lista, nome) {
    var m = document.createElement("dialog");
    m.className = "menu";
    m.popover = "auto";
    m.dataset.creato = "";
    m.setAttribute("aria-label", nome || window.pindot.parole.azioni);
    lista.forEach(function (v) {
      var x = document.createElement(v.href ? "a" : "button");
      if (v.href) x.href = v.href; else x.type = "button";
      x.className = v.pericolo ? "menu-v pericolo" : "menu-v";
      x.textContent = v.testo;
      if (v.azione) x.addEventListener("click", function (e) { e.preventDefault(); chiudi(); v.azione(); });
      m.appendChild(x);
    });
    return m;
  }
  window.menu = {
    apri: function (dove, cosa) {
      var el = dove && dove.nodeType === 1 ? dove : null, m = cosa;
      if (el && el === daChi) { daChi = null; return chiudi(); } // il secondo clic sullo stesso comando chiude
      if (Array.isArray(cosa)) {
        if (!cosa.length) return;
        chiudi();
        m = daLista(cosa, el && el.getAttribute("data-menu-titolo"));
        // dentro una finestra il menu deve starle dentro, se no non si tocca
        ((el || document.activeElement || document.body).closest("dialog:not(.menu)") || document.body).appendChild(m);
      }
      if (m) apri(m, el || dove || { x: 0, y: 0 }, el || document.activeElement, modo);
    },
    chiudi: chiudi
  };
})();

// ========== tendina e cerca ==========
// La tendina è un menu (sopra): qui c'è solo il ✕ della ricerca.
(function () {
  "use strict";
  document.documentElement.setAttribute("data-cerca", ""); // il ✕ si vede solo se c'è chi lo fa funzionare
  function svuota(campo) {
    campo.value = "";
    ["input", "change"].forEach(function (tipo) { campo.dispatchEvent(new Event(tipo, { bubbles: true })); }); // l'app aggiorna i risultati
  }
  // il fuoco resta nel campo: sul telefono la tastiera non va giù e su
  document.addEventListener("mousedown", function (e) { if (e.target.closest && e.target.closest(".cerca-x")) e.preventDefault(); });
  // Invio in un campo «clicca» il primo pulsante d'invio del modulo, che può essere la ✕: lo si riconosce dal tasto ancora giù.
  // Non dal clic (detail 0, fuoco altrove): lo danno uguale un lettore di schermo o un comando vocale
  var invio = null;
  document.addEventListener("keydown", function (e) { if (e.key === "Enter" && e.target.matches("input,select")) invio = e.target.form; }, true);
  function rilascia() { invio = null; }
  document.addEventListener("keyup", rilascia, true);
  document.addEventListener("pointerdown", rilascia, true); // il rilascio può finire in un'altra finestra
  addEventListener("blur", rilascia);
  document.addEventListener("click", function (e) {
    var x = e.target.closest && e.target.closest(".cerca-x"), campo = x && x.closest(".cerca").querySelector("input");
    if (!campo) return;
    if (invio && !e.detail && x.type === "submit" && x.form === invio) return; // l'invio di un campo, non la ✕
    campo.focus({ preventScroll: true });
    svuota(campo);
  });
  // in una finestra il primo Esc svuota il campo e basta
  document.addEventListener("keydown", function (e) {
    var campo = e.target;
    if (e.key !== "Escape" || e.isComposing || !campo.matches(".cerca input") || !campo.value || campo.readOnly || !campo.closest("dialog")) return;
    e.preventDefault();
    svuota(campo);
  });
})();

// ========== avviso breve ==========
// avviso(testo, annulla, etichetta, href): solo testo; con annulla il pulsante ↶; con etichetta una parola; con href un
// collegamento. Restituisce l'avviso. Lo stesso <div class="toast" role="status"> scritto dal server viene preso in carico.
(function () {
  "use strict";

  // undo-2 di icone.svg, in linea: lo script non sa dove sta quel file
  var ICONA = '<svg class="ic ic-media" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5 5.5 5.5 0 0 1-5.5 5.5H11"/></svg>';
  var DAL_SERVER = ".toast[role=status]";
  var attuale = null, vita = null, sopra = false, prima = null, attese = [], aperte = [], giro = 0;
  var stretto = matchMedia("(max-width:759.98px)");

  // le finestre modali in ordine di apertura: nella pagina possono stare in un ordine qualsiasi
  function segna(d) {
    var i = aperte.indexOf(d);
    if (i >= 0) aperte.splice(i, 1);
    if (d.matches(":modal")) aperte.push(d);
  }
  function inCima() {
    // una aperta in questo stesso giro: l'osservatore non è ancora passato
    document.querySelectorAll("dialog:modal").forEach(function (d) { if (aperte.indexOf(d) < 0) aperte.push(d); });
    aperte = aperte.filter(function (d) { return d.isConnected && d.matches(":modal"); });
    return aperte[aperte.length - 1];
  }

  // con una finestra modale il resto della pagina è inerte: l'avviso sta dentro quella in cima; chiusa, torna alla pagina
  function posa(t) {
    var f = inCima();
    if (f ? t.parentNode === f : t.isConnected && !t.closest("dialog")) return false;
    var dove = f || document.body;
    if (t.parentNode) t.setAttribute("data-entrato", "");
    if (dove.moveBefore && t.isConnected) dove.moveBefore(t, null); // non interrompe l'entrata; l'orologio regge comunque
    else dove.appendChild(t);
    return true;
  }
  // nel livello più alto, sopra il velo della finestra e senza esserne tagliato
  function davanti(t) {
    if (!t.showPopover) return;
    if (t.matches(":popover-open")) t.hidePopover();
    // source: dal comando che ha il fuoco un Tab arriva a ↶ (chi non lo capisce lo lascia in fondo alla pagina)
    // la voce di un menu si nasconde con lui: vale il comando che l'ha aperto, che riprende il fuoco
    var da = document.activeElement, m = da && da.closest(".menu");
    if (m && !m.contains(t) && m.pindotDa && m.pindotDa.isConnected) da = m.pindotDa; // nel foglio ci sta dentro: resta com'è
    t.pindotDa = da instanceof HTMLElement && da !== document.body && !t.contains(da) ? da : null;
    if (t.pindotDa) t.showPopover({ source: da }); else t.showPopover();
  }

  // quanto è coperto in basso: dalla tastiera del telefono (dove la pagina non si accorcia da sé) e dal piede della finestra
  function colloca() {
    giro = 0;
    var t = attuale;
    if (!t) return;
    var vv = window.visualViewport, sotto = vv && vv.scale < 1.01 ? Math.max(0, innerHeight - vv.height - vv.offsetTop) : 0;
    t.style.setProperty("--sotto", sotto + "px");
    var f = t.closest("dialog"), piede = f && f.querySelector(".sh-foot");
    // menu a foglio: l'avviso sopra; se non ci sta, in fondo al foglio si fa posto e l'ultima voce si raggiunge scorrendo
    if (f && f.matches(".menu")) {
      // sopra, l'avviso sta a --spazio-2 dal foglio: deve starci anche lo stacco
      if (f.offsetTop >= t.offsetHeight + parseFloat(getComputedStyle(t).getPropertyValue("--spazio-2"))) {
        f.style.removeProperty("--avviso-posto");
        window.pindot.tirabile(f); // prima di misurare: la maniglia cambia l'altezza
        t.style.setProperty("--sotto", Math.max(sotto, innerHeight - f.offsetTop) + "px");
      } else {
        f.style.setProperty("--avviso-posto", parseFloat(getComputedStyle(t).bottom) + t.offsetHeight + "px");
        window.pindot.tirabile(f); // il menu può cominciare a scorrere
      }
      return;
    }
    // sotto i 760 il pannello che galleggia sta in basso: l'avviso gli va sopra, se lo coprirebbe e sopra ci sta
    if (!f && stretto.matches) {
      var stacco = parseFloat(getComputedStyle(t).getPropertyValue("--spazio-2"));
      document.querySelectorAll(".pannello.galleggia").forEach(function (p) {
        if (!p.pindotSeguito) { p.pindotSeguito = true; altezze.observe(p); } // una sezione che si apre, un campo che cresce
        var r = p.getBoundingClientRect(), fondo = innerHeight - parseFloat(getComputedStyle(t).bottom);
        if (r.height && fondo > r.top && fondo - t.offsetHeight < r.bottom && r.top >= t.offsetHeight + stacco) t.style.setProperty("--sotto", Math.max(sotto, innerHeight - r.top) + "px");
      });
      return;
    }
    if (!piede || !piede.offsetHeight) return;
    // misure di impaginazione: valgono anche mentre la finestra sta ancora entrando
    var su = f.offsetTop + f.clientTop - f.scrollTop;
    for (var e = piede; e && e !== f; e = e.offsetParent) su += e.offsetTop;
    var fondo = innerHeight - parseFloat(getComputedStyle(t).bottom);
    if (fondo > su && fondo - t.offsetHeight < su + piede.offsetHeight && su >= t.offsetHeight) t.style.setProperty("--sotto", Math.max(sotto, innerHeight - su) + "px");
  }
  var altezze = new ResizeObserver(poi);
  function poi() { if (!giro) giro = requestAnimationFrame(colloca); }

  // un orologio solo (un'animazione da script: resta anche se l'avviso si sposta o la finestra sparisce), fermo col mouse sopra,
  // col fuoco dentro, a conferma armata e a scheda nascosta
  function riposa() {
    if (!attuale || vita.playState === "finished") return;
    if (document.hidden || sopra || attuale.matches(":focus-within,:has(.conferma)")) {
      var passato = Math.min(vita.currentTime, vita.effect.getTiming().delay); // fermato mentre se ne va, torna intero
      vita.pause();
      vita.currentTime = passato; // ferma subito: a scheda nascosta la pausa aspetterebbe il ritorno
    } else if (vita.playState === "paused") vita.play();
  }

  function via(t) {
    var fuoco = document.activeElement;
    if (t.contains(fuoco)) {
      fuoco.blur(); // disarma un'eventuale conferma
      if (prima && prima.isConnected) prima.focus({ preventScroll: true });
    }
    t.remove();
    document.querySelectorAll("dialog.menu[open]").forEach(window.pindot.tirabile); // senza avviso il menu può smettere di scorrere
    if (t === attuale) { vita.cancel(); attuale = null; attese.forEach(clearTimeout); }
  }

  // parla una regione sola, quella di parla(): un role="status" appena nato spesso non si sente, e insieme si sentirebbe due volte.
  // Prima si svuota, così lo stesso testo di fila si risente
  function di(t, testo) {
    attese.forEach(clearTimeout);
    attese = [window.pindot.parla(t, ""), setTimeout(function () { attese.push(window.pindot.parla(t, testo)); }, 100)];
  }

  // uno alla volta: il nuovo prende il posto del vecchio
  function metti(t, testo) {
    // un avviso con data-resta, finché si vede (inviato un suo modulo è nascosto), non si copre: quello nuovo si perde (uno con data-resta invece passa)
    if (attuale && attuale !== t && attuale.isConnected && !attuale.hidden && attuale.hasAttribute("data-resta") && !t.hasAttribute("data-resta")) return t.remove();
    if (attuale && attuale !== t) via(attuale);
    attuale = null; // finché l'orologio non c'è, un evento del fuoco non deve cercarlo
    sopra = false;
    t.setAttribute("data-vita", "");
    if (t.showPopover) t.popover = "manual";
    posa(t);
    davanti(t);
    var comando = t.querySelector("button,a"), fine = { opacity: 0 };
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) fine.transform = "translateY(var(--spazio-3))";
    vita = t.animate([{ opacity: 1 }, fine], { delay: window.pindot.durata(t, comando ? "--durata-avviso-azione" : "--durata-avviso", comando ? 8000 : 5000),
      duration: window.pindot.durata(t, "--durata-normale", 240), easing: "ease", fill: "forwards" });
    vita.onfinish = function () { if (t === attuale) via(t); };
    attuale = t;
    colloca();
    riposa();
    di(t, testo);
  }

  function adotta(t) {
    t.removeAttribute("role");
    metti(t, (t.querySelector("span") || t).textContent);
  }

  // finestre che si aprono e si chiudono, avvisi arrivati dopo, conferma armata (una classe)
  function guarda(cambi) {
    var aperta = false, nuovi = [];
    cambi.forEach(function (c) {
      if (c.attributeName === "open") {
        if (c.target.tagName === "DIALOG") { segna(c.target); aperta = true; }
      } else if (c.type === "childList") c.addedNodes.forEach(function (n) {
        if (n.nodeType !== 1) return;
        if (n.matches(DAL_SERVER)) nuovi.push(n);
        nuovi.push.apply(nuovi, n.querySelectorAll(DAL_SERVER));
      });
    });
    nuovi.forEach(adotta);
    if (!attuale) return;
    if (!attuale.isConnected && !attuale.closest("dialog")) return via(attuale); // l'ha tolto l'app
    // il comando della source è sparito: l'avviso resterebbe fuori dal giro del Tab
    var orfano = attuale.pindotDa && !attuale.pindotDa.isConnected && !attuale.contains(document.activeElement);
    if (orfano) attuale.setAttribute("data-entrato", ""); // non rientra in scena
    if (posa(attuale) || aperta || orfano) davanti(attuale);
    poi();
    riposa();
  }

  function avviso(testo, annulla, etichetta, href) {
    guarda(occhio.takeRecords()); // una finestra aperta un attimo fa
    var t = document.createElement("div"), s = document.createElement("span");
    t.className = "toast";
    s.textContent = testo;
    t.appendChild(s);
    if (annulla || href && etichetta) {
      var b = document.createElement(href ? "a" : "button");
      if (href) b.href = href; else b.type = "button";
      b.className = etichetta ? "btn" : "btn ib";
      if (etichetta) b.textContent = etichetta;
      else {
        b.setAttribute("aria-label", window.pindot.parole.annulla);
        b.innerHTML = ICONA;
      }
      if (annulla) b.addEventListener("click", function () { via(t); annulla(); });
      t.appendChild(b);
    }
    metti(t, s.textContent);
    return t;
  }

  var occhio = new MutationObserver(guarda);
  occhio.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["open", "class", "hidden"] });
  document.querySelectorAll("dialog:modal").forEach(segna);
  document.querySelectorAll(DAL_SERVER).forEach(adotta);
  window.avviso = avviso;
  window.pindot.inCima = inCima; // anche parla() sta nella finestra in cima

  // al tocco il passaggio sopra resterebbe appiccicato: conta solo il mouse
  document.addEventListener("pointerover", function (e) {
    if (!attuale || e.pointerType !== "mouse") return;
    sopra = attuale.contains(e.target);
    riposa();
  });
  document.addEventListener("pointerout", function (e) {
    if (e.relatedTarget || e.pointerType !== "mouse") return;
    sopra = false;
    riposa();
  });
  document.addEventListener("focusin", function (e) {
    if (attuale && attuale.contains(e.target) && !attuale.contains(e.relatedTarget)) prima = e.relatedTarget; // dove tornare
    riposa();
  });
  document.addEventListener("focusout", function () { setTimeout(riposa); });
  document.addEventListener("visibilitychange", riposa);
  // il modulo del server parte lo stesso: l'avviso si vede sparire subito
  document.addEventListener("submit", function (e) { if (attuale && attuale.contains(e.target)) attuale.hidden = true; });
  addEventListener("resize", poi);
  if (window.visualViewport) ["resize", "scroll"].forEach(function (tipo) { visualViewport.addEventListener(tipo, poi); });
})();

// ========== sezione che si apre ==========
// con name il browser chiude l'altra senza muovere la pagina: se era lunga e stava sopra, il titolo toccato finisce fuori schermo
(function () {
  "use strict";
  var fine = 0;
  // chi scorre o scrive comanda: non si riporta più il titolo in vista
  ["wheel", "touchmove", "keydown"].forEach(function (tipo) { addEventListener(tipo, function () { fine = 0; }, { capture: true, passive: true }); });
  document.addEventListener("click", function (e) { // il clic, non «toggle»: al caricamento la pagina non si sposta
    var s = e.target.closest && e.target.closest("details.sezione[name]>summary");
    if (!s) return;
    var sezione = s.parentNode; // il titolo può sparire dal documento mentre si segue
    var altra = document.querySelector('details[open][name="' + CSS.escape(sezione.getAttribute("name")) + '"]'); // prima che il browser la chiuda
    fine = altra && altra !== sezione ? performance.now() + window.pindot.durata(s, "--durata-normale", 240) : 0;
    // l'altra si richiude in un movimento (pindot.css): il titolo si tiene in vista finché dura
    setTimeout(function segui() {
      if (!sezione.open) return;
      s.scrollIntoView({ block: "nearest" });
      if (performance.now() < fine) requestAnimationFrame(function () { if (fine) segui(); });
    });
  });
})();

// ========== linguette ==========
// Solo i gruppi con data-viste (pannelli nella stessa pagina); i collegamenti fra pagine non hanno bisogno di niente.
// Il giro con frecce, Inizio e Fine e il cambio di pannello vengono da Basecoat 1.5.2 (tabs.js). MIT License, Copyright (c) 2025 Ronan Berder.
// Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files
// (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge,
// publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so,
// subject to the following conditions: The above copyright notice and this permission notice shall be included in all copies or
// substantial portions of the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING
// BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
// OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
(function () {
  "use strict";

  var GRUPPO = ".viste[data-viste]", LINGUETTA = GRUPPO + " > a[role=tab]";
  var PRENDE_FUOCO = 'a[href],button:not(:disabled),input:not([type=hidden],:disabled),select:not(:disabled),textarea:not(:disabled),summary,iframe,audio[controls],video[controls],[contenteditable]:not([contenteditable=false]),[tabindex]:not([tabindex^="-"])';
  var padrone = new WeakMap(); // pannello → la sua linguetta
  var iniziale = new WeakMap(); // gruppo → la linguetta che la pagina ha scritto come aperta
  var era = {}; // id del pannello → aperto o no: dentro una finestra fa le veci della cronologia
  var serie = null; // il gruppo di una fila di frecce: un solo passo di cronologia
  var filo = null, anello = false; // il gruppo che ha avuto l'ultimo fuoco, e se con l'anello
  var numero = 0;

  function gruppi() { return Array.from(document.querySelectorAll(GRUPPO)); }
  function voci(g) { return Array.from(g.querySelectorAll(":scope > a")); }
  function meta(href) { return href && href.charAt(0) === "#" ? document.getElementById(window.pindot.decodifica(href.slice(1))) : null; }
  function pannello(a) { return meta(a.getAttribute("href")); }
  function spenta(a) { return !a.hasAttribute("href") || a.getAttribute("aria-disabled") === "true"; }
  function apribili(g) { return voci(g).filter(function (a) { return !spenta(a) && pannello(a); }); }
  function aperta(g) { return g.querySelector(':scope > a[aria-selected="true"]'); }
  // dentro una finestra le linguette non toccano indirizzo né cronologia: Indietro resta della finestra e della pagina
  function inFinestra(g) { return !!g.closest("dialog"); }

  // col Tab si passa dalle linguette al contenuto: se dentro non c'è niente, al pannello intero
  function fuoco(p) {
    var dentro = Array.from(p.querySelectorAll(PRENDE_FUOCO)).some(function (el) {
      var nascosto = el.closest("[hidden]");
      return !nascosto || nascosto.contains(p);
    });
    if (!dentro && !p.hasAttribute("tabindex")) { p.tabIndex = 0; p.setAttribute("data-fuoco", ""); }
    else if (dentro && p.hasAttribute("data-fuoco")) { p.removeAttribute("tabindex"); p.removeAttribute("data-fuoco"); }
  }

  function mostra(g, scelta) {
    g.setAttribute("role", "tablist");
    voci(g).forEach(function (a) {
      var p = pannello(a), si = a === scelta;
      if (!a.id) a.id = "pd-linguetta-" + ++numero;
      a.setAttribute("role", "tab");
      a.setAttribute("aria-selected", si);
      a.removeAttribute("aria-current");
      a.tabIndex = si ? 0 : -1;
      // senza href è spenta anche per chi ascolta. Solo se cambia: chi osserva la pagina guarda questo attributo
      if (!a.hasAttribute("href")) {
        if (!a.hasAttribute("aria-disabled")) { a.setAttribute("aria-disabled", "true"); a.setAttribute("data-spenta", ""); }
      } else if (a.hasAttribute("data-spenta")) { a.removeAttribute("aria-disabled"); a.removeAttribute("data-spenta"); }
      if (!p) return;
      padrone.set(p, a);
      a.setAttribute("aria-controls", p.id);
      p.setAttribute("role", "tabpanel");
      // il nome scritto dalla pagina resta; il nostro (id in data-nome) segue la linguetta, anche ridisegnata da sola
      var suo = p.getAttribute("aria-labelledby");
      if (!suo || suo === p.getAttribute("data-nome")) { p.setAttribute("aria-labelledby", a.id); p.setAttribute("data-nome", a.id); }
      // un dialog modale dentro un pannello chiuso non si vede ma blocca la pagina
      if (!si) p.querySelectorAll("dialog:modal").forEach(function (d) { d.close(); });
      p.hidden = !si;
      era[p.id] = si;
      fuoco(p);
    });
  }

  // apre i pannelli chiusi attorno a el (anche uno dentro l'altro)
  function svela(el) {
    var fatto = false;
    for (; el; el = el.parentElement) {
      var a = padrone.get(el);
      if (a && el.hidden && a.isConnected && !spenta(a)) { mostra(a.parentNode, a); fatto = true; }
    }
    return fatto;
  }
  window.pindot.svela = function (el) { if (svela(el)) annota(); }; // per gesti.js, che riapre finestre da sé

  // quale linguetta: quella annotata nella cronologia, quella che contiene ciò che dice l'indirizzo, quella iniziale
  function annotate() { var s = history.state; return s && s.pindotViste; }
  function fra(g, ids) { return ids && apribili(g).find(function (a) { return ids.indexOf(pannello(a).id) >= 0; }); }
  function verso(g) { var el = location.hash && meta(location.hash); return el && apribili(g).find(function (a) { return pannello(a).contains(el); }); }
  function partenza(g) {
    var tutte = apribili(g), a = iniziale.get(g);
    return tutte.indexOf(a) >= 0 ? a : tutte[0];
  }

  // le linguette aperte si annotano nella voce di cronologia in cui si è; push e replace cambiano anche l'indirizzo
  function annota(modo, href) {
    var s = history.state, altro = Object.prototype.toString.call(s) === "[object Object]" ? s : null; // un elenco no: diventerebbe un oggetto
    var ids = gruppi().filter(function (g) { return !inFinestra(g); }).map(aperta).filter(Boolean).map(function (a) { return a.getAttribute("aria-controls"); });
    // senza cambiare indirizzo si scrive solo se serve, e uno stato dell'app che non è un oggetto semplice non si tocca
    if (!href && (!ids.length || s !== altro || String(annotate()) === String(ids))) return;
    // percorso intero: con <base href> «#id» da solo porterebbe altrove
    try { history[modo || "replaceState"](Object.assign({}, altro, { pindotViste: ids }), "", href ? location.pathname + location.search + href : location.href); }
    catch (e) {} // Safari mette un tetto ai cambi ravvicinati: il pannello cambia lo stesso
  }

  function passo(a, modo) {
    mostra(a.parentNode, a);
    if (!inFinestra(a)) annota(modo, a.getAttribute("href"));
  }

  // al caricamento e a ogni cambio della pagina: anche i gruppi nati dopo; quello che è già aperto resta
  function sistema() {
    gruppi().forEach(function (g) {
      var tutte = apribili(g);
      if (!tutte.length) return; // senza pannelli restano collegamenti
      var a = iniziale.has(g) && aperta(g);
      if (!iniziale.has(g)) iniziale.set(g, g.querySelector(':scope > a:is([aria-selected="true"],[aria-current]:not([aria-current="false"]))'));
      // un gruppo ridisegnato ritrova quella di prima: in pagina dalla cronologia o dal #, in finestra dalla memoria
      var prima = inFinestra(g) && tutte.find(function (v) { return era[pannello(v).id]; });
      mostra(g, tutte.indexOf(a) >= 0 ? a : prima || fra(g, annotate()) || verso(g) || partenza(g));
    });
    annota();
  }

  // clic, tocco e Invio. Con un tasto premuto (o col tasto centrale) il collegamento resta del browser
  document.addEventListener("click", function (e) {
    var a = e.target.closest && e.target.closest(LINGUETTA);
    if (!a || e.defaultPrevented || e.button || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
    if (spenta(a)) return e.preventDefault();
    if (!pannello(a)) return;
    e.preventDefault(); // la pagina non scorre
    serie = null;
    if (aperta(a.parentNode) !== a) passo(a, "pushState");
  });

  document.addEventListener("keydown", function (e) {
    var a = e.target;
    if (!a.matches || !a.matches(LINGUETTA) || e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return; // Alt+freccia è Indietro
    if (e.key === " ") { e.preventDefault(); return a.click(); }
    var g = a.parentNode, tutte = apribili(g), avanti = getComputedStyle(g).direction === "rtl" ? -1 : 1;
    var d = e.key === "ArrowRight" ? avanti : e.key === "ArrowLeft" ? -avanti : 0;
    if ((!d && e.key !== "Home" && e.key !== "End") || !tutte.length) return;
    e.preventDefault();
    // si parte dal posto fra tutte le voci: il fuoco può stare anche su una spenta, che ha preso un clic
    var fila = voci(g);
    if (d < 0) fila.reverse();
    var k = fila.indexOf(a);
    var b = !d ? tutte[e.key === "Home" ? 0 : tutte.length - 1] : fila.slice(k + 1).concat(fila).find(function (v) { return tutte.indexOf(v) >= 0; });
    b.focus();
    if (aperta(g) === b) return;
    passo(b, serie === g ? "replaceState" : "pushState");
    serie = g;
  });
  document.addEventListener("focusout", function (e) { if (serie && !serie.contains(e.relatedTarget)) serie = null; });
  // non su focusout: con Indietro, WebKit e Firefox tolgono il fuoco prima di popstate
  document.addEventListener("focusin", function (e) {
    filo = e.target.matches(LINGUETTA) ? e.target.parentNode : null;
    if (filo) anello = e.target.matches(":focus-visible");
  });
  document.addEventListener("pointerdown", function (e) { if (filo && !filo.contains(e.target)) filo = null; }, true); // è andato altrove

  // un collegamento a qualcosa in un pannello chiuso: quelli dell'elenco degli errori lo aprono subito (prima di campi),
  // gli altri dopo pulsante e app (in risalita), così valgono aria-disabled, aria-busy, data-conferma e preventDefault()
  function apriPerAncora(e, soloErrori) {
    var a = e.target.closest && e.target.closest('a[href^="#"]');
    if (!a || !a.parentNode || !a.parentNode.matches || a.parentNode.matches(GRUPPO) || e.button || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
    if (soloErrori ? !a.closest(".err.blocco") || a.closest('[aria-disabled="true"],[aria-busy="true"]') : e.defaultPrevented || a.closest(".err.blocco")) return;
    if (svela(meta(a.getAttribute("href")))) setTimeout(annota); // dopo il salto, nella voce nuova: quella di prima resta com'era
  }
  window.addEventListener("click", function (e) { apriPerAncora(e, true); }, true);
  window.addEventListener("click", function (e) { apriPerAncora(e, false); });

  // un campo non valido in un pannello chiuso non può prendere il fuoco, e l'invio si fermerebbe in silenzio: si apre quello del primo.
  // shortcut: anche checkValidity() chiamato dall'app apre il pannello (come l'elenco degli errori); per chiedere senza aprire, form.matches(":invalid")
  var moduli = new Set();
  window.addEventListener("invalid", function (e) {
    var chi = e.target.form || e.target;
    if (moduli.has(chi)) return;
    moduli.add(chi);
    setTimeout(function () { moduli.delete(chi); annota(); });
    svela(e.target);
  }, true);

  // Indietro, Avanti e ogni cambio di #
  window.addEventListener("popstate", function (e) {
    var ids = e.state && e.state.pindotViste, col = filo;
    serie = null;
    gruppi().forEach(function (g) {
      if (!iniziale.has(g)) return;
      // una voce già annotata torna com'era; una nuova cambia solo il gruppo nominato; senza # si riparte
      var a = inFinestra(g) ? verso(g) : ids ? fra(g, ids) || partenza(g) : verso(g) || (location.href.indexOf("#") < 0 ? partenza(g) : aperta(g));
      if (!a) return;
      var suo = g === col || g.contains(document.activeElement);
      mostra(g, a);
      if (!suo) return;
      // le frecce ripartono da quella aperta. Un giro dopo: Chromium sposta il fuoco sul pannello, o sulla pagina, dopo popstate
      setTimeout(function () {
        var f = document.activeElement, da = padrone.get(f);
        if (f === document.body || g.contains(f) || da && da.parentNode === g) a.focus({ preventScroll: true, focusVisible: anello });
      });
    });
    annota();
  });

  function toccaViste(n) { return n.nodeType === 1 && (n.matches(GRUPPO) || !!n.querySelector(GRUPPO)); }
  new MutationObserver(function (cambi) {
    var ci = !!document.querySelector(GRUPPO);
    if (cambi.some(function (c) {
      var el = c.target.nodeType === 1 ? c.target : c.target.parentElement;
      if (el && el.closest("[data-pindot-voce],.toast,.etichetta")) return false;
      if (ci) return true;
      return c.type === "attributes" && c.attributeName === "data-viste" || Array.from(c.addedNodes).some(toccaViste);
    })) sistema();
  }).observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["data-viste", "href", "aria-disabled"] });
  sistema();
})();

// ========== calendario ==========
// data-stessa: il collegamento è un'altra vista della stessa schermata (cambio mese, filtro). Sostituisce la voce della cronologia, così Indietro esce
// dalla schermata. Su window: arriva dopo gli ascoltatori dell'app su document, e un clic che l'app ha annullato resta annullato
(function () {
  "use strict";
  window.addEventListener("click", function (e) {
    var a = e.target.closest && e.target.closest("a[href]");
    if (!a || !a.closest("[data-stessa]") || e.defaultPrevented || e.button || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
    if (a.origin !== location.origin || a.hasAttribute("download") || a.target && a.target !== "_self") return;
    if (a.href.indexOf("#") >= 0 && a.pathname + a.search === location.pathname + location.search) return; // #qualcosa di questa pagina
    e.preventDefault();
    var meta = a.href;
    // la linguetta aperta sta solo nel # e nella cronologia, che qui si perdono: il # del suo pannello va con sé
    if (meta.indexOf("#") < 0 && a.pathname === location.pathname) {
      var id = window.pindot.decodifica(location.hash.slice(1));
      // prima il pannello che contiene il collegamento premuto: il # può dire altro (un altro gruppo, «Vai al contenuto»)
      [a, document.getElementById(id)].some(function (el) {
        var p = el && el.closest('[role="tabpanel"][id]');
        if (!p || p.closest("dialog") || !document.querySelector('.viste[data-viste] > a[aria-controls="' + CSS.escape(p.id) + '"]')) return false;
        meta += "#" + p.id;
        return true;
      });
    }
    if (meta === a.href || a.search !== location.search) return location.replace(meta);
    // lo stesso filtro di adesso: cambiando solo il # il browser salterebbe senza rifare la pagina
    history.replaceState(history.state, "", meta);
    location.reload();
  });
})();

// ========== riquadro a comparsa ==========
// Aprire e chiudere è tutto del browser. Qui solo ciò che il CSS non sa: da che lato del comando è nato (dopo un giro il punto da cui
// entra cambia), se è stato aperto da tastiera (niente movimento) e quanto è alto il piede; più il fuoco (dopo una finestra, e dove
// il browser non sa ridarlo) e l'elenco degli errori. Senza questo file entra sempre come se fosse sotto, a sinistra.
(function () {
  "use strict";
  var tasti = false; // «:focus-visible» non basta: dopo un Esc resta vero anche al clic
  // WebKit non dà il fuoco ai pulsanti cliccati: chiuso con Esc o col suo comando o «Chiudi», lo lascia alla pagina o alla finestra che contiene il comando.
  // Non si fa al tocco fuori: lì la persona ha scelto altro
  function torna(m) {
    setTimeout(function () { // a chiusura avvenuta
      var c = m.pindotDa, f = document.activeElement;
      if (c && c.isConnected && !m.matches(":popover-open") && (!f || (f === m.pindotPrima || f.matches("body,dialog")) && f.contains(c) || m.contains(f))) c.focus({ preventScroll: true, focusVisible: tasti });
    });
  }
  document.addEventListener("keydown", function (e) {
    tasti = true;
    if (e.key === "Escape" && document.body.showPopover) document.querySelectorAll(".riquadro:popover-open").forEach(torna);
  }, true);
  document.addEventListener("click", function (e) {
    var b = e.target.closest && e.target.closest("[popovertarget]"), m = b && document.getElementById(b.getAttribute("popovertarget"));
    if (m && b.showPopover && m.matches(".riquadro")) torna(m);
  }, true);
  document.addEventListener("pointerdown", function () { tasti = false; }, true);
  function riquadro(e) { return e.newState === "open" && e.target.matches && e.target.matches(".riquadro") ? e.target : null; }
  // «beforetoggle» e «toggle» non risalgono: si ascoltano in discesa
  document.addEventListener("beforetoggle", function (e) {
    var m = riquadro(e);
    if (!m) return;
    m.toggleAttribute("data-tasti", tasti);
    m.pindotPrima = document.activeElement; // al clic WebKit dà il fuoco a chi contiene il comando: se è ancora lì, nessuno l'ha spostato
    m.pindotDa = e.source || comandoDi(m); // subito: «toggle» arriva dopo, e intanto si può già aprire una finestra
  }, true);
  function comandoDi(m) { return m.id && document.querySelector('[popovertarget="' + CSS.escape(m.id) + '"]:not([popovertargetaction=hide])'); }
  document.addEventListener("toggle", function (e) {
    var m = riquadro(e);
    if (!m) return;
    // il piede può andare a capo: lo spazio sotto il campo col fuoco è la sua altezza vera
    var p = m.querySelector(":scope>.riquadro-foot,:scope>form>.riquadro-foot");
    if (p) m.style.scrollPaddingBottom = "calc(" + p.offsetHeight + "px + var(--spazio-5))";
    var c = m.pindotDa;
    if (!c) return;
    var r = c.getBoundingClientRect(); // il riquadro si misura con offset*: la scala dell'entrata non conta
    var x = m.offsetLeft + m.offsetWidth / 2 - r.left - r.width / 2;
    m.style.transformOrigin = (Math.abs(x) < 2 ? "center " : x < 0 ? "right " : "left ") + (m.offsetTop < r.top ? "bottom" : "top");
  }, true);

  // chiuso (lo fa anche il browser, quando si apre una finestra scritta altrove): una modale rimasta dentro non si vede ma blocca la pagina
  document.addEventListener("toggle", function (e) {
    if (e.newState === "closed" && e.target.matches(".riquadro")) e.target.querySelectorAll("dialog:modal").forEach(function (d) { d.close(); });
  }, true);

  // dall'elenco degli errori a un campo in un riquadro chiuso: si apre prima, se no il fuoco non ci arriva. Su window: prima dei campi
  addEventListener("click", function (e) {
    var a = e.target.closest && e.target.closest('.err.blocco a[href^="#"]');
    var meta = a && document.getElementById(window.pindot.decodifica(a.getAttribute("href").slice(1)));
    var m = meta && meta.closest(".riquadro[popover]");
    var c = m && m.showPopover && !m.matches(":popover-open") && comandoDi(m);
    if (!c) return;
    c.scrollIntoView({ block: "nearest" }); // il riquadro sta col comando: in vista ci va lui
    c.click();
  }, true);
})();

// ========== miniature: la scelta ==========
// .miniature[data-scelta]: lo stato sta in aria-pressed o nella casella, come senza script; qui i gesti del computer, del dito e della
// tastiera, e a ogni gesto che cambia qualcosa un evento «scelta» che risale dalla griglia
(function () {
  "use strict";
  var PAROLE = window.pindot.parole;
  var VOCE = ".miniature[data-scelta] .miniatura";
  var tipo = "", da = new WeakMap(); // di ogni griglia, l'ultima scelta senza ⇧
  var mia = false; // le caselle che cambio io non sono un gesto in più

  function casella(m) { return m.localName === "label" ? m.querySelector("input[type=checkbox]") : null; }
  // si sceglie un pulsante con aria-pressed che non invia un modulo, o un'etichetta con la casella
  function adatta(m) { return m.localName === "label" ? !!casella(m) : m.localName === "button" && m.hasAttribute("aria-pressed") && !(m.type === "submit" && m.form); }
  function scelta(m) { var c = casella(m); return c ? c.checked : m.getAttribute("aria-pressed") === "true"; }
  function spenta(m) { return (casella(m) || m).matches(":disabled") || m.getAttribute("aria-disabled") === "true"; }
  function tutte(g) { return Array.from(g.querySelectorAll(".miniatura")).filter(function (m) { return m.closest(".miniature") === g; }); }
  function libere(g) { return tutte(g).filter(function (m) { return adatta(m) && !spenta(m) && m.getClientRects().length; }); }

  function finito(g) {
    var scelte = tutte(g).filter(function (m) { return adatta(m) && scelta(m); }), n = scelte.length;
    g.dispatchEvent(new CustomEvent("scelta", { bubbles: true, detail: { scelte: scelte } }));
    window.pindot.parla(g, n === 0 ? PAROLE.nessunaScelta : n === 1 ? PAROLE.unaScelta : PAROLE.scelte.split("{n}").join(n));
  }
  // porta ogni voce allo stato voluto e avvisa una volta sola
  function applica(g, lista, voluta) {
    var cambiata = false;
    lista.forEach(function (m) {
      var si = voluta(m), c = casella(m);
      if (scelta(m) === si) return;
      cambiata = true;
      if (!c) return m.setAttribute("aria-pressed", String(si));
      c.checked = si;
      mia = true;
      ["input", "change"].forEach(function (t) { c.dispatchEvent(new Event(t, { bubbles: true })); });
      mia = false;
    });
    if (cambiata) finito(g);
  }

  // Safari può chiamare «mouse» il clic nato da un tocco: vale come si è appoggiato
  document.addEventListener("pointerdown", function (e) { tipo = e.pointerType; }, true);
  document.addEventListener("click", function (e) {
    var m = e.target.closest && e.target.closest(VOCE);
    if (!m || e.defaultPrevented || !adatta(m)) return;
    if (e.target === casella(m)) return spenta(m) ? e.preventDefault() : undefined; // la casella fa da sé, e lo dice «change»
    if (casella(m)) e.preventDefault(); // se no il clic sull'etichetta la commuta
    if (spenta(m)) return;
    if (!m.contains(document.activeElement)) (casella(m) || m).focus({ preventScroll: true, focusVisible: !e.detail }); // per i tasti: l'etichetta fermata e Safari non lo danno
    var g = m.closest(".miniature"), mouse = e.detail && tipo === "mouse"; // detail 0: tastiera, lettore di schermo, script
    if (mouse && e.shiftKey) {
      var lista = libere(g), primo = lista.indexOf(da.get(g)), qui = lista.indexOf(m);
      // dopo Esc o un reset non è più scelto niente, e ⇧ non riprende la vecchia partenza
      if (primo >= 0 && lista.some(scelta)) return applica(g, lista.slice(Math.min(primo, qui), Math.max(primo, qui) + 1), function () { return true; });
    }
    da.set(g, m);
    if (mouse && !e.ctrlKey && !e.metaKey) applica(g, tutte(g).filter(function (x) { return adatta(x) && !spenta(x); }), function (x) { return x === m; });
    else applica(g, [m], function () { return !scelta(m); });
  });
  document.addEventListener("change", function (e) {
    var c = e.target, m = !mia && c.type === "checkbox" && c.closest(VOCE);
    if (!m) return;
    var g = m.closest(".miniature");
    da.set(g, m);
    finito(g);
  });

  // con un menu, un riquadro o una finestra aperti Esc è loro
  function aperto() {
    try { return !!document.querySelector("dialog:modal,[popover]:not([popover=manual]):popover-open"); } catch (x) { return false; }
  }
  document.addEventListener("keydown", function (e) {
    var g = !e.defaultPrevented && e.target.closest && e.target.closest(".miniature[data-scelta]");
    if (!g || e.altKey || e.target.matches("textarea,select,input:not([type=checkbox])")) return;
    var comando = e.ctrlKey || e.metaKey;
    if (comando && !e.shiftKey && e.key.toLowerCase() === "a") {
      e.preventDefault();
      return applica(g, libere(g), function () { return true; });
    }
    if (comando || e.shiftKey) return;
    if (e.key === "Escape") {
      // dentro una finestra o un riquadro Esc chiude, e la scelta resta
      if (g.closest("dialog,[popover]") || aperto()) return;
      var via = tutte(g).filter(function (m) { return adatta(m) && !spenta(m) && scelta(m); });
      if (via.length) e.preventDefault();
      return applica(g, via, function () { return false; });
    }
    var m = e.target.closest(".miniatura");
    if (!m) return;
    if (e.key === "Enter" && e.target === casella(m)) { // Invio sulla casella invierebbe il modulo
      e.preventDefault();
      if (!e.repeat) e.target.click();
      return;
    }
    var passo = { ArrowLeft: -1, ArrowRight: 1 }[e.key], verso = { ArrowUp: -1, ArrowDown: 1 }[e.key];
    if (!passo && !verso) return;
    // le frecce passano solo da ciò che prende il fuoco
    var lista = tutte(g).filter(function (x) { return x.getClientRects().length && (casella(x) || x).matches("button,a[href],input,[tabindex]") && !(casella(x) || x).matches(":disabled"); });
    var qui = lista.indexOf(m), meta = lista[qui + (passo || 0)];
    if (qui < 0) return;
    if (verso) {
      // si guardano le celle: nelle libere le cime di una riga non coincidono. La riga è quella della cella più vicina da quella parte;
      // lì la foto più vicina di lato
      var cella = function (x) { return (x.closest(".miniatura-c") || x).getBoundingClientRect(); };
      var r = cella(m), oltre = lista.map(function (x) { return { x: x, q: cella(x) }; })
        .filter(function (v) { return verso > 0 ? v.q.top >= r.bottom - 1 : v.q.bottom <= r.top + 1; })
        .sort(function (u, v) { return verso > 0 ? u.q.top - v.q.top : v.q.bottom - u.q.bottom; });
      var lato = function (v) { return Math.abs(v.q.left + v.q.width / 2 - r.left - r.width / 2); };
      var riga = oltre.filter(function (v) { return v.q.top < oltre[0].q.bottom && v.q.bottom > oltre[0].q.top; })
        .sort(function (u, v) { return lato(u) - lato(v); });
      meta = riga.length ? riga[0].x : null;
    }
    if (!meta) return;
    e.preventDefault();
    (casella(meta) || meta).focus();
  });
})();

// ========== ricerca con le parole ==========
// input[data-parole]: le parole confermate diventano pillole davanti al campo, che resta quello della pagina (name, etichetta, errori).
// Il suo value è tutto, «a, b, c», e si legge e si scrive come sempre. Nel modulo lo mette «formdata»; reset riparte dal value della pagina
(function () {
  "use strict";
  var PAROLE = window.pindot.parole;
  var NATIVO = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
  // x di icone.svg, in linea come sopra
  var ICONA = '<svg class="ic ic-piccola" viewBox="0 0 24 24" aria-hidden="true"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>';
  var numero = 0;

  function leggi(el) { return NATIVO.get.call(el); }
  function scrivi(el, v) { NATIVO.set.call(el, v); }
  // aggiunge le parole di «testo», senza vuoti né doppioni (maiuscole comprese); torna quelle nuove
  function aggiungi(lista, testo) {
    return testo.split(",").map(function (p) { return p.trim(); }).filter(function (p) {
      if (!p || lista.some(function (q) { return q.toLowerCase() === p.toLowerCase(); })) return false;
      lista.push(p);
      return true;
    });
  }
  function nomina(frase, p) { return frase.split("{nome}").join(p); }

  // spento e sola lettura valgono per «Togli»; obbligatorio solo finché non c'è una parola
  function stato(el) {
    var fermo = el.matches(":disabled") || el.readOnly;
    el.pindotBox.querySelectorAll(".parole-x").forEach(function (b) { if (b.disabled !== fermo) b.disabled = fermo; });
    el.toggleAttribute("required", el.pindotObbligo && !el.pindotVoci.length);
    el.dataset.parole = el.pindotObbligo ? "pronto obbligo" : "pronto"; // una copia del campo riparte da qui
  }
  function obbligo(el, si) { el.pindotObbligo = si; stato(el); }
  function disegna(el) {
    var box = el.pindotBox;
    if (el.parentNode !== box) {
      if (!el.parentNode) return; // staccato: si ridisegna quando torna nella pagina
      el.before(box); // l'app ha spostato solo il campo: la scatola lo segue
      box.appendChild(el);
    }
    box.querySelectorAll(":scope > .pill").forEach(function (p) { p.remove(); });
    el.pindotVoci.forEach(function (p) {
      var pill = document.createElement("span"), x = document.createElement("button");
      pill.className = "pill";
      pill.textContent = p;
      x.type = "button";
      x.className = "parole-x";
      x.setAttribute("aria-label", nomina(PAROLE.togli, p));
      x.innerHTML = ICONA;
      pill.appendChild(x);
      box.insertBefore(pill, el);
    });
    stato(el);
  }
  function cambiato(el, eventi, frase, p) {
    if (frase) window.pindot.parla(el, nomina(frase, p));
    eventi.forEach(function (t) { el.dispatchEvent(new Event(t, { bubbles: true })); });
  }

  function monta(el) {
    if (!el.parentNode || el.parentNode.nodeType !== 1) return;
    if (el.pindotVoci) return el.parentNode === el.pindotBox ? undefined : disegna(el);
    var box = document.createElement("div"), fuoco = document.activeElement === el, l = el.closest("label"), testo = leggi(el);
    var vecchia = el.parentNode.matches(".parole") && el.parentNode; // campo clonato, o messo al posto di un altro
    el.pindotVoci = [];
    el.pindotObbligo = el.required || el.dataset.parole === "pronto obbligo";
    el.pindotBox = box;
    if (!el.enterKeyHint) el.enterKeyHint = "enter"; // se no con un altro campo dopo il tasto del telefono è «Avanti», e la parola non si conferma
    box.className = "parole";
    if (vecchia && el.dataset.parole && (!testo || testo === el.defaultValue)) { // clonato: le sue parole sono le pillole, se l'app non ne ha scritte altre
      testo = "";
      vecchia.querySelectorAll(":scope > .pill").forEach(function (p) { aggiungi(el.pindotVoci, p.textContent); });
    }
    (vecchia || el).before(box);
    box.appendChild(el);
    if (vecchia) vecchia.remove();
    if (l) l.htmlFor = el.id || (el.id = "pd-parole-" + ++numero); // se no il clic sull'etichetta andrebbe al primo «Togli»
    aggiungi(el.pindotVoci, testo);
    scrivi(el, "");
    var partenza = []; // dalla pagina, non da ciò che c'è: dopo Indietro il browser ci ha già rimesso le parole di prima
    aggiungi(partenza, el.defaultValue);
    el.defaultValue = partenza.join(", "); // nella stessa forma di value: se no «a,b» scritto dal server sembra già cambiato
    Object.defineProperty(el, "value", {
      configurable: true,
      get: function () { var l = el.pindotVoci.slice(); aggiungi(l, leggi(el)); return l.join(", "); },
      set: function (v) { el.pindotVoci = []; aggiungi(el.pindotVoci, v == null ? "" : String(v)); scrivi(el, ""); disegna(el); }
    });
    Object.defineProperty(el, "required", {
      configurable: true,
      get: function () { return el.pindotObbligo; },
      set: function (si) { obbligo(el, !!si); }
    });
    disegna(el);
    if (fuoco) el.focus();
  }
  function cerca(dove) { dove.querySelectorAll("input[data-parole]").forEach(monta); }

  // la virgola: dal tasto, dalla tastiera del telefono (che non dice quale tasto è) o incollando
  function digita(e) {
    var el = e.target;
    if (!el.pindotVoci || e.isComposing || el.readOnly || leggi(el).indexOf(",") < 0) return;
    var pezzi = leggi(el).split(","), resto = /^insertFrom/.test(e.inputType) ? "" : pezzi.pop();
    var nuove = aggiungi(el.pindotVoci, pezzi.join(","));
    scrivi(el, resto.replace(/^\s+/, ""));
    disegna(el);
    if (nuove.length) cambiato(el, ["change"], PAROLE.aggiunta, nuove.join(", "));
  }
  document.addEventListener("input", digita, true); // in cattura: l'app legge già il valore a posto
  document.addEventListener("compositionend", digita, true);
  function togli(el, i) {
    var p = el.pindotVoci.splice(i, 1)[0];
    disegna(el);
    cambiato(el, ["input", "change"], PAROLE.tolta, p);
  }
  document.addEventListener("keydown", function (e) {
    var el = e.target;
    // le tastiere dei telefoni compongono ogni parola: lì Invio la conferma. Col 229 Invio è della composizione (giapponese, cinese)
    if (!el.pindotVoci || e.keyCode === 229 || e.isComposing && e.key !== "Enter" || e.ctrlKey || e.metaKey || e.altKey || el.readOnly) return;
    if (e.key === "Enter") {
      if (e.repeat) return e.preventDefault(); // tenuto giù, il secondo invierebbe il modulo
      if (!leggi(el).trim()) return; // a campo vuoto Invio fa quello di sempre
      e.preventDefault();
      var nuove = aggiungi(el.pindotVoci, leggi(el));
      scrivi(el, "");
      disegna(el);
      if (nuove.length) cambiato(el, ["input", "change"], PAROLE.aggiunta, nuove.join(", "));
    } else if (e.key === "Backspace" && !leggi(el) && !e.repeat && el.pindotVoci.length) {
      e.preventDefault();
      togli(el, el.pindotVoci.length - 1);
    }
  });
  // premendo una pillola o il bordo il fuoco resta nel campo: sul telefono la tastiera non va giù e su
  document.addEventListener("mousedown", function (e) {
    var box = e.target.closest && e.target.closest(".parole"), el = box && box.querySelector(":scope > input");
    if (!el || e.target === el) return;
    e.preventDefault();
    if (e.target === box) el.focus();
  });
  document.addEventListener("click", function (e) {
    var x = e.target.closest && e.target.closest(".parole-x");
    if (!x || x.disabled) return;
    var pill = x.parentNode, el = pill.parentNode.querySelector(":scope > input");
    e.preventDefault();
    if (!el) return;
    togli(el, Array.from(pill.parentNode.querySelectorAll(":scope > .pill")).indexOf(pill));
    el.focus({ preventScroll: true });
  });
  // quante voci manda un altro campo del modulo
  function quante(c) {
    if (c.matches(":disabled,fieldset,output,object,button,input:is([type=submit],[type=button],[type=reset],[type=image])")) return 0;
    if (/^(checkbox|radio)$/.test(c.type)) return +c.checked;
    if (c.localName === "select") return Array.from(c.selectedOptions).filter(function (o) { return !o.matches(":disabled"); }).length;
    return c.type === "file" ? c.files.length || 1 : 1;
  }
  document.addEventListener("formdata", function (e) {
    Array.from(e.target.elements).forEach(function (el, qui, tutti) {
      if (!el.pindotVoci || !el.name || el.matches(":disabled")) return;
      // altri campi possono avere lo stesso name: si cambia solo la voce di questo, al suo posto
      var voci = e.formData.getAll(el.name);
      var i = tutti.slice(0, qui).reduce(function (n, c) { return c.name === el.name ? n + quante(c) : n; }, 0);
      if (voci[i] !== leggi(el)) i = voci.indexOf(leggi(el));
      voci[i < 0 ? voci.length : i] = el.value;
      e.formData.delete(el.name);
      voci.forEach(function (v) { e.formData.append(el.name, v); });
    });
  });
  // con Indietro il browser rimette ciò che c'era scritto nel campo: uscendo ci si scrive tutto, con una virgola in fondo che fa da segno
  function campi() { return Array.from(document.querySelectorAll(".parole > input")).filter(function (el) { return el.pindotVoci; }); }
  window.addEventListener("pagehide", function () { campi().forEach(function (el) { scrivi(el, el.value + ","); }); });
  window.addEventListener("pageshow", function () {
    campi().forEach(function (el) { if (leggi(el).indexOf(",") >= 0) el.value = leggi(el); });
  });
  document.addEventListener("reset", function (e) {
    var form = e.target;
    if (e.defaultPrevented) return;
    setTimeout(function () { Array.from(form.elements).forEach(function (el) { if (el.pindotVoci) el.value = leggi(el); }); }); // l'evento arriva prima dei valori
  });
  // anche i campi nati dopo, e chi viene spento o messo in sola lettura
  new MutationObserver(function (cambi) {
    cambi.forEach(function (c) {
      if (c.type === "attributes") {
        var el = c.target;
        if (c.attributeName !== "required") { if (el.matches("input,fieldset")) campi().forEach(stato); }
        else if (el.pindotVoci && el.hasAttribute("required") !== (el.pindotObbligo && !el.pindotVoci.length)) obbligo(el, el.hasAttribute("required"));
        return;
      }
      c.addedNodes.forEach(function (n) {
        if (n.nodeType !== 1) return;
        if (n.matches("input[data-parole]")) monta(n);
        cerca(n);
      });
    });
  }).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ["disabled", "readonly", "required"] });
  cerca(document);
})();

// ========== slider ==========
// .slider: la parte percorsa (--p, da 0 a 1). In una .slider-riga lo slider e il campo accanto hanno lo stesso numero. I limiti sono quelli
// dello slider: min, max e step li tiene il browser, decimali compresi. Comanda quello dei due che ha il name (se nessuno, il campo).
// Il campo scritto a mano si corregge al «change», non mentre si scrive. L'app che cambia un valore da script lancia «change» sul comando.
// Un solo stato, sui due comandi: pindotPrima, il loro ultimo valore a posto. Il campo si riscrive se è stato scritto o se lo slider si è mosso da lì.
// [data-passo] nella riga (meno e più): muove lo slider di tanti passi, e l'app sente «input» e «change» come col gesto
(function () {
  "use strict";
  // [slider, campo] di cui el è uno dei due (il campo manca se lo slider è da solo); null per tutto il resto
  function coppia(el) {
    var riga = el.closest && el.closest(".slider-riga"), s = el.matches && el.matches("input.slider") ? el : riga && riga.querySelector("input.slider");
    var campo = riga && riga.querySelector("input.inp");
    return s && (el === s || el === campo) ? [s, campo] : null;
  }
  var PASSO = ".slider-riga>[data-passo]";
  function numero(v) { return v.trim() !== "" && isFinite(v); }
  function riempi(s) {
    var min = +s.min || 0, max = s.max === "" ? 100 : +s.max;
    s.style.setProperty("--p", max > min ? (s.value - min) / (max - min) : 0);
  }
  function segna(s, campo) {
    s.pindotPrima = s.value;
    if (campo) campo.pindotPrima = campo.value;
    riempi(s);
  }
  // scritto: il campo l'ha cambiato qualcuno, e vale lui. Vuoto torna com'era; se il numero si corregge l'app risente «input»
  function sistema(s, campo, scritto) {
    if (!campo) return segna(s);
    var era = campo.value, noto = campo.pindotPrima !== undefined, torna = scritto && noto && !numero(era);
    if (torna) campo.value = campo.pindotPrima;
    if (scritto || !s.name) {
      if (numero(campo.value)) s.value = campo.value;
      else if (s.pindotPrima) s.value = s.pindotPrima; // un numero a metà, poi cancellato, l'aveva mosso
    }
    var mosso = noto && numero(campo.value) && s.value !== s.pindotPrima; // un valore salvato e mai toccato resta, anche fuori passo
    if ((s.name || scritto && !torna || mosso) && !(numero(campo.value) && +campo.value === +s.value)) campo.value = s.value; // «2,50» resta com'è scritto
    segna(s, campo);
    if (scritto && campo.value !== era) campo.dispatchEvent(new Event("input", { bubbles: true }));
  }
  // all'avvio e quando l'app cambia qualcosa. Il campo in cui si sta non si tocca: ci si pensa uscendo
  function guarda(s) {
    var campo = coppia(s)[1];
    if (campo && campo === document.activeElement && campo.pindotPrima !== undefined) riempi(s);
    else sistema(s, campo);
  }
  function tutti(dove) { dove.querySelectorAll("input.slider").forEach(guarda); }
  // si lascia il campo, o si invia da lì: true se il numero è cambiato
  function lascia(el) {
    var p = el && coppia(el), era = el && el.value;
    if (!p || el !== p[1]) return false;
    sistema(p[0], el, era !== el.pindotPrima);
    return el.value !== era;
  }

  // in cattura: l'app legge già il valore a posto
  function cambiato(e) {
    var el = e.target, p = coppia(el);
    if (!p) return;
    var s = p[0], campo = p[1];
    if (el === s) {
      if (campo) campo.value = s.value;
      return segna(s, campo);
    }
    if (e.type === "change") return sistema(s, campo, true);
    // mentre si scrive vale solo un numero già dentro i limiti, e il campo non si tocca
    var min = +s.min || 0, max = s.max === "" ? 100 : +s.max;
    if (!numero(el.value) || +el.value < min || +el.value > max) return;
    s.value = el.value;
    riempi(s);
  }
  document.addEventListener("input", cambiato, true);
  document.addEventListener("change", cambiato, true);
  // un valore scritto dall'app senza eventi: vuoto si torna a quello
  document.addEventListener("focusin", function (e) {
    var p = coppia(e.target);
    if (p && e.target === p[1]) e.target.pindotPrima = e.target.value;
  });
  // limiti o valori cambiati mentre si stava nel campo, e nessun «change» (non se esce solo la finestra)
  document.addEventListener("focusout", function (e) { if (e.target !== document.activeElement) lascia(e.target); }, true);
  // requestSubmit() dell'app col fuoco nel campo: il «change» non c'è ancora stato
  document.addEventListener("submit", function (e) {
    var el = document.activeElement;
    if (el && el.form === e.target) lascia(el);
  }, true);
  // un Invio che corregge ciò che si vede corregge e basta: il secondo invia (tenuto giù, invierebbe subito la correzione)
  document.addEventListener("keydown", function (e) {
    if (e.key === "Enter" && e.repeat && e.target.closest && e.target.closest(PASSO)) return e.preventDefault(); // tenuto giù non si ripete
    var el = e.target, p = e.key === "Enter" && !e.defaultPrevented && !e.isComposing && e.keyCode !== 229 && coppia(el);
    if (p && el === p[1] && el.form && (e.repeat || lascia(el))) e.preventDefault();
  });
  document.addEventListener("reset", function (e) {
    var form = e.target;
    setTimeout(function () { // l'evento arriva prima dei valori
      Array.from(form.elements).forEach(function (el) {
        var p = coppia(el);
        if (!p || el !== p[0]) return;
        if (p[1] && !e.defaultPrevented) el.pindotPrima = p[1].pindotPrima = undefined; // si riparte, anche nel campo in cui si sta
        guarda(el);
      });
    });
  });
  window.addEventListener("pageshow", function () { tutti(document); }); // con Indietro il browser rimette i valori di prima
  document.addEventListener("click", function (e) {
    var b = e.target.closest && e.target.closest(PASSO), s = b && !e.defaultPrevented && b.parentNode.querySelector("input.slider");
    if (!s || s.matches(":disabled")) return;
    var era = s.value, quanti = +b.dataset.passo || 0;
    if (s.step === "any") s.value = +era + quanti; else s.stepUp(quanti); // con «any» stepUp() lancia un errore
    if (s.value === era) return;
    s.dispatchEvent(new Event("input", { bubbles: true }));
    s.dispatchEvent(new Event("change", { bubbles: true }));
  });
  // nascono «hidden»: senza script non farebbero niente
  function scopri(dove) {
    if (dove.matches && dove.matches(PASSO)) dove.hidden = false;
    dove.querySelectorAll(PASSO).forEach(function (b) { b.hidden = false; });
  }
  // anche gli slider nati dopo, e i limiti cambiati dall'app
  new MutationObserver(function (cambi) {
    cambi.forEach(function (c) {
      (c.type === "attributes" ? [c.target] : c.addedNodes).forEach(function (n) {
        var p = coppia(n);
        if (p) guarda(p[0]);
        if (c.type === "childList" && n.nodeType === 1) { tutti(n); scopri(n); }
      });
    });
  }).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ["min", "max", "step", "value"] });
  tutti(document);
  scopri(document);
})();
