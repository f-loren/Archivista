// PindotUI, © 2026 f-loren, AGPL-3.0-only (LICENZA.txt).
// Gesti di pagina: file a parte, per le app che ricaricano la pagina a ogni gesto. Si carica con defer, dopo pindot.js.
// Senza questo file tutto funziona lo stesso. Che cosa dice l'app con gli attributi data-: docs/PEZZI.md, «Gesti di pagina».
(function () {
  "use strict";
  var POSTO = "pindot-posto", MODULO = "pindot-modulo", GETTONI = "pindot-gettoni";
  var ATTESA_POSTO = 15000, DURATA = 600000; // 10 minuti
  var COMANDI = "a[href],button,input,select,textarea,summary";

  // gli attributi di tutta la pagina stanno su <html> o su <body>, non su un elemento qualsiasi
  function pagina(nome) {
    var h = document.documentElement;
    return h.hasAttribute(nome) ? h.getAttribute(nome) : document.body.getAttribute(nome);
  }
  // sessionStorage può essere vietato o pieno: mai un errore. Se non si riesce a scrivere si toglie ciò che c'era: meglio niente che vecchio
  function leggi(k) { try { return JSON.parse(sessionStorage.getItem(k)); } catch (e) { return null; } }
  function togli(k) { try { sessionStorage.removeItem(k); } catch (e) {} }
  function scrivi(k, v) { try { sessionStorage.setItem(k, JSON.stringify(v)); } catch (e) { togli(k); } }

  var nav = performance.getEntriesByType("navigation")[0] || {};
  var fallita = nav.responseStatus >= 400 || pagina("data-non-inviato") !== null; // questa pagina non è la risposta a un invio riuscito
  var inizio = Date.now() - performance.now(); // quando è cominciata la navigazione che l'ha portata
  // è la risposta a ciò che è partito all'istante t. Un reindirizzamento da solo non lo dice: ce l'ha anche chi riapre l'app.
  // Ricaricando la pagina d'errore l'invio riparte, quando che sia: ricaricare una pagina già arrivata non reindirizza
  function daInvio(t) { return nav.type === "reload" ? nav.redirectCount > 0 : nav.type === "navigate" && Math.abs(inizio - t) < 2000; }

  // ciò che il pulsante d'invio dice al posto del modulo (formaction, formmethod, formtarget). Attributi: un campo «action» o «id» coprirebbe la proprietà
  function dice(f, b, nome) { return b && b.hasAttribute("form" + nome) ? b.getAttribute("form" + nome) : f.getAttribute(nome); }
  function indirizzo(f, b) {
    var u = new URL(dice(f, b, "action") || location.href, location.href);
    u.hash = "";
    return u;
  }
  function posta(f, b) { return (dice(f, b, "method") || "").toLowerCase() === "post"; }
  // false: un'altra scheda, un riquadro o uno scaricamento. La pagina resta e della risposta non si saprà
  function cambiaPagina(f, b) {
    var base = document.querySelector("base[target]"), t = dice(f, b, "target") || base && base.getAttribute("target");
    return (!t || t === "_self") && !f.hasAttribute("data-scaricamento") && !(b && b.hasAttribute("data-scaricamento"));
  }
  function segreto(c) { return c.type === "password" || /password|one-time-code|(^| )cc-/.test(c.getAttribute("autocomplete") || ""); }

  // ---------- posto: dopo un gesto che rimanda la stessa schermata, scorrimento e fuoco dov'erano ----------
  var tasti = true; // nessun evento: un lettore di schermo
  var ultimo = null;
  document.addEventListener("pointerdown", function () { tasti = false; }, true);
  document.addEventListener("keydown", function (e) {
    // scrivere sulla tastiera del telefono non vuol dire usare la tastiera
    if (/^(Tab|Escape)$/.test(e.key) || !e.target.matches("input,textarea,select")) tasti = true;
  }, true);
  document.addEventListener("click", function (e) { var c = e.target.closest && e.target.closest(COMANDI); if (c) ultimo = c; }, true);

  // come ritrovare un comando nella pagina nuova: l'id; se no il nome, l'indirizzo o il valore, dentro il modulo con la stessa action
  function chiave(c) {
    if (!c || !c.matches || !c.matches(COMANDI)) return null;
    var s = c.localName, modulo = c.closest("form");
    var nomi = c.id ? ["id"] : c.hasAttribute("aria-label") ? ["aria-label"] : ["href", "name", "value", "popovertarget", "data-foglio"];
    nomi.forEach(function (n) {
      if (n === "value" && !/^(radio|checkbox|submit|button)$/.test(c.type)) return; // il testo di un campo cambia
      if (c.hasAttribute(n)) s += "[" + n + '="' + CSS.escape(c.getAttribute(n)) + '"]';
    });
    if (!c.id && modulo && modulo.hasAttribute("action")) s = 'form[action="' + CSS.escape(modulo.getAttribute("action")) + '"] ' + s;
    // le parole solo dei collegamenti: in un'area di testo sono ciò che c'è scritto
    return { s: s, i: Array.prototype.indexOf.call(document.querySelectorAll(s), c), r: riga(c), t: c.localName === "a" ? c.textContent.trim() : "" };
  }
  // di quale riga è il modulo di un comando, dai suoi campi nascosti. Nel magazzino ne va l'impronta, non i valori
  function riga(c) {
    var m = c.closest("form"), v = m ? Array.from(m.querySelectorAll("input[type=hidden]:not([data-cambia]):not([data-rimetti])"), function (x) { return x.name + "=" + x.value; }).join("&") : "";
    return v && impronta(v);
  }
  function ritrova(k) {
    var tutti = document.querySelectorAll(k.s), el = tutti[k.i];
    // stesse parole in più righe: vale quella di prima, anche se l'elenco ha cambiato ordine
    if (k.r && !(el && riga(el) === k.r)) el = Array.from(tutti).find(function (c) { return riga(c) === k.r; }) || el;
    // una voce da accendere e spegnere cambia indirizzo: si ritrova dalle parole
    if (!el && k.t && /(^| )a\[/.test(k.s)) el = Array.from(document.links).find(function (a) { return a.textContent.trim() === k.t; });
    // sta in una finestra o in un riquadro ora chiusi: vale il comando che li apre, che può stare a sua volta in un riquadro
    for (var n = 0, d; n < 3 && el && !el.getClientRects().length && (d = el.closest("dialog,.riquadro[popover]")); n++) {
      var id = d.id && CSS.escape(d.id);
      el = id && document.querySelector('[data-foglio="' + id + '"],[commandfor="' + id + '"]:not([command$=close]),[popovertarget="' + id + '"]:not([popovertargetaction=hide])');
    }
    // dentro una sezione chiusa vale il suo titolo, della più esterna. I rettangoli non lo dicono: Chromium li dà anche al contenuto chiuso
    for (var z = el && el.closest("details:not([open])"); z; z = z.parentElement.closest("details:not([open])")) {
      var t = z.querySelector(":scope>summary");
      if (t && !t.contains(el)) el = t;
    }
    return el;
  }

  addEventListener("pagehide", function () {
    var href = ultimo && (ultimo.getAttribute("href") || ultimo.form && ultimo.form.getAttribute("action"));
    scrivi(POSTO, { p: location.pathname, t: Date.now(), y: scrollY, h: location.hash, a: /#/.test(href || ""),
      k: tasti ? chiave(document.activeElement) || chiave(ultimo) : null });
  });

  function rimettiPosto() {
    var v = leggi(POSTO);
    togli(POSTO);
    // Avanti, Indietro e ricarica li sa già fare il browser
    if (!v || nav.type !== "navigate" || v.p !== location.pathname || Date.now() - v.t > ATTESA_POSTO) return;
    // un #ancora vero chiede un altro punto, se è nuovo o se l'ha chiesto il gesto. Il # di una linguetta no
    var id = location.hash.slice(1), meta;
    try { id = decodeURIComponent(id); } catch (e) {}
    meta = id && document.getElementById(id);
    if (location.hash && !(meta && meta.getAttribute("role") === "tabpanel") && (v.a || v.h !== location.hash)) return;
    // anche una pagina d'errore, o con un suo autofocus, chiede un altro punto
    if (fallita || Array.from(document.querySelectorAll("[autofocus]")).some(function (x) { return x.getClientRects().length; })) return;
    function vai() {
      scrollTo({ top: v.y, behavior: "instant" });
      // il fuoco solo a chi usa la tastiera, e non si toglie a chi la pagina l'ha già dato (un pannello lo ha dal #, non dalla pagina)
      var ora = document.activeElement;
      var el = v.k && (ora === document.body || ora === meta && meta.getAttribute("role") === "tabpanel") && ritrova(v.k);
      if (el) el.focus({ preventScroll: true, focusVisible: true });
    }
    // con un # il browser va al frammento dopo gli script con defer, spostando scorrimento e fuoco: si viene dopo di lui
    if (location.hash) addEventListener("DOMContentLoaded", function () { setTimeout(vai); });
    else vai();
  }

  // ---------- modulo scritto: torna dopo un errore, senza rete o a sessione scaduta ----------
  // Una copia sola, nel sessionStorage della scheda. Solo se la pagina dice chi è l'utente (data-utente): su un telefono
  // di tutti, senza saperlo, il testo di uno potrebbe ricomparire a un altro.
  function campi(f) {
    return Array.from(f.elements).filter(function (c) {
      return c.name && c.matches("input,select,textarea") && !/^(file|submit|button|image|reset)$/.test(c.type) &&
        !segreto(c) && !c.closest("[data-non-salvare]") && !c.hasAttribute("data-cambia");
    });
  }
  function valore(c) {
    if (c.type === "checkbox" || c.type === "radio") return c.checked;
    return c.type === "select-multiple" ? Array.from(c.selectedOptions, function (o) { return o.value; }) : c.value;
  }
  function toccato(c) {
    if (c.pindotScritto) return true; // tornato scritto: un 422 che riscrive i valori li fa sembrare di partenza
    if ("pindotPartenza" in c) return String(valore(c)) !== c.pindotPartenza;
    if (c.type === "hidden") return false; // value e defaultValue sono la stessa cosa
    if (c.type === "checkbox" || c.type === "radio") return c.checked !== c.defaultChecked;
    if (!c.options) {
      var k = c.cloneNode(); // il browser riscrive il valore (datetime-local toglie i secondi zero): si confronta in quella forma
      k.value = c.defaultValue;
      return c.value !== k.value;
    }
    var scritte = Array.from(c.options).some(function (o) { return o.defaultSelected; }); // senza «selected» parte dalla prima voce
    return Array.from(c.options).some(function (o, i) { return o.selected !== (scritte || c.multiple ? o.defaultSelected : i === 0); });
  }
  function copia(f, b) {
    var utente = pagina("data-utente"), a = indirizzo(f), meta = indirizzo(f, b);
    if (!utente || meta.origin !== location.origin) return false;
    var v = campi(f).map(function (c) {
      var spento = c.matches(":disabled"); // non parte: tiene il posto nel confronto, senza valore
      var x = [c.name, c.type, spento ? null : "pindotVersione" in c ? c.pindotVersione : valore(c), !spento && (c.type === "hidden" ? c.hasAttribute("data-rimetti") : toccato(c))];
      if (c.type === "checkbox" || c.type === "radio") x.push(c.value); // quale voce è: l'elenco può cambiare ordine
      if (c.type === "hidden") x.push(!spento && toccato(c)); // per un nascosto x[3] dice solo data-rimetti
      return x;
    });
    // niente di scritto (un voto, un pulsante solo): non si copre la copia che aspetta
    // Se però la copia è di questo stesso modulo, rimettere i valori di partenza la sostituisce
    var m = leggi(MODULO), scritto = v.some(function (x) { return x[1] !== "hidden" && (x[3] || /^(text|textarea|email|tel|url|search|number|date)$/.test(x[1]) && x[2]); }) || !!m && stesso(f, m);
    if (scritto) scrivi(MODULO, { u: utente, a: a.pathname + a.search, i: f.getAttribute("id"), v: v, t: Date.now() });
    return scritto;
  }
  // lo stesso modulo: stessa action, stessi campi, e gli stessi campi nascosti (una riga non riceve il testo di un'altra)
  function stesso(f, m) {
    var a = indirizzo(f);
    if (!posta(f) || a.pathname + a.search !== m.a || f.getAttribute("id") !== m.i) return false;
    var c = campi(f);
    return c.length === m.v.length && m.v.every(function (x, i) {
      return c[i].name === x[0] && c[i].type === x[1] && (x[1] !== "hidden" || x[3] || x[2] === null || c[i].value === x[2]);
    });
  }
  // un errore già scritto nella pagina viene dal server: con «input» pindot.js lo toglierebbe, e «già usato» lo sa solo lui
  function conErrore(c) {
    return c.getAttribute("aria-invalid") === "true" || [c, c.closest("fieldset")].some(function (x) {
      return x && (x.getAttribute("aria-describedby") || "").split(/\s+/).some(function (id) {
        var r = id && document.getElementById(id);
        return r && r.matches(".err:not(.blocco)") && r.textContent.trim();
      });
    });
  }
  function apriSezioni(el) {
    for (var d = el.closest("details"); d; d = d.parentElement.closest("details")) {
      // di colpo, come dall'elenco degli errori (pindot.js): poi si rimette lo scorrimento, che vuole l'altezza intera
      d.style.interpolateSize = "numeric-only";
      d.open = true;
      d.offsetHeight;
      d.style.interpolateSize = "";
    }
  }
  function rimettiModulo() {
    var m = leggi(MODULO), utente = pagina("data-utente");
    if (!m) return;
    if (Date.now() - m.t > DURATA || utente && utente !== m.u) return togli(MODULO);
    // già data alla pagina d'errore (m.d): torna solo con Indietro, Avanti o ricaricando quella pagina. Un'altra pagina d'errore la tiene, le altre la buttano
    var qui = location.pathname + location.search;
    if (m.d && nav.type !== "back_forward" && !(fallita && nav.type === "reload" && m.d === qui)) {
      if (!fallita) return togli(MODULO);
      m.d = 1; // l'errore ora è di un altro gesto, anche se l'indirizzo è lo stesso
      return scrivi(MODULO, m);
    }
    // andato a buon fine: la risposta a quell'invio arriva con un reindirizzamento, senza errori e con l'utente di prima
    if (!m.x && !fallita && nav.redirectCount && utente && daInvio(m.t)) return togli(MODULO);
    m.x = 1; // da qui aspetta il suo modulo, anche passando per l'accesso
    scrivi(MODULO, m);
    var f = utente && Array.from(document.forms).find(function (f) { return stesso(f, m); });
    if (!f) return;
    // la pagina d'errore la riceve ma non la consuma: con Indietro il browser ridà il modulo vuoto
    if (fallita) { m.d = qui; scrivi(MODULO, m); f.pindotCopia = true; }
    else togli(MODULO); // una volta sola
    // pagina di conflitto: la versione è data-rimetti="no", vale quella scritta dal server
    var conflitto = campi(f).some(function (c) { return c.getAttribute("data-rimetti") === "no"; });
    var voci = m.v.slice(); // caselle e radio ancora da rimettere
    var messi = campi(f).filter(function (c, i) {
      var x = m.v[i];
      if (c.type === "checkbox" || c.type === "radio") { // la voce con lo stesso valore, ovunque sia finita; se non c'è, niente
        var j = voci.findIndex(function (y) { return y[0] === c.name && y[1] === c.type && y[4] === c.value; });
        if (j < 0) return false;
        x = voci.splice(j, 1)[0];
      }
      var scritto = c.type === "hidden" ? x[4] : x[3], v = x[2];
      if (v === null || c.type === "hidden" && !x[3]) return false; // spento allora, o nascosto che l'app non vuole indietro
      if (c.getAttribute("data-rimetti") === "no") {
        // la copia tiene la versione di allora: fuori da qui la nuova finirebbe accanto a campi vecchi, coprendo in silenzio
        c.pindotVersione = v;
        return false;
      }
      // solo ciò che era stato scritto, o dove la pagina non ha niente: un valore salvato intanto da altri non si copre
      if (!scritto && (conflitto || c.type !== "hidden" && (typeof v !== "string" || c.value !== ""))) return false;
      var uguale = String(valore(c)) === String(v);
      if (scritto) c.pindotScritto = uguale && !conflitto ? "pagina" : "copia"; // «pagina»: un 422 ha riscritto il testo, e un reset lo lascia lì
      if (uguale || c.type === "radio" && !v) return false; // un radio si spegne da sé
      if (c.type === "checkbox" || c.type === "radio") c.checked = v;
      else if (c.type === "select-multiple") Array.from(c.options).forEach(function (o) { o.selected = v.indexOf(o.value) >= 0; });
      else if (c.options && !Array.from(c.options).some(function (o) { return o.value === v; })) return false; // voce sparita
      else c.value = v;
      if (!scritto) c.pindotPartenza = String(valore(c)); // rimesso, ma mai scritto: resta non toccato
      return c.type !== "hidden";
    });
    var finestra = f.closest("dialog.foglio");
    if (finestra && !finestra.open && finestra.showModal) {
      // prima si apre ciò che la contiene: sezioni e linguetta
      apriSezioni(finestra);
      if (window.pindot && window.pindot.svela) window.pindot.svela(finestra);
      finestra.showModal();
      // se è ancora nascosta si richiude: modale e invisibile bloccherebbe tutta la pagina
      if (!finestra.getClientRects().length) finestra.close();
    }
    messi.forEach(function (c) {
      apriSezioni(c);
      // conti e controlli dell'app si rifanno. Mai «change»: c'è chi ci invia
      if (!conErrore(c)) c.dispatchEvent(new Event("input", { bubbles: true }));
    });
  }

  // «Annulla» o un reset sulla pagina d'errore: ciò che si scarta non deve tornare. Su window: dopo chi lo annulla
  addEventListener("reset", function (e) {
    if (e.defaultPrevented) return;
    Array.from(e.target.elements).forEach(function (c) {
      if (c.type === "hidden") return; // un reset non lo cambia
      if (c.pindotScritto !== "pagina") delete c.pindotScritto;
      delete c.pindotPartenza;
    });
    var m = leggi(MODULO);
    if (m && m.d && (e.target.pindotCopia || stesso(e.target, m))) togli(MODULO);
  });

  // ---------- gettone: un gesto già arrivato al server non si scrive due volte ----------
  // Quelli senza risposta: {"percorso impronta": [gettone, quando, 1 se la risposta è una pagina, impronta della riga]}. Nel magazzino vanno impronte, mai il testo
  function impronta(s) {
    var h = 2166136261, i;
    for (i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
    return (h >>> 0).toString(36) + "." + s.length;
  }
  // "" = non si può sapere se è lo stesso di prima (un file, un corpo che non si legge): gettone sempre nuovo
  function chiaveInvio(u, corpo, metodo) {
    var v = corpo || "";
    if (v instanceof FormData || v instanceof URLSearchParams) v = Array.from(v);
    if (Array.isArray(v)) {
      if (v.some(function (x) { return typeof x[1] !== "string"; })) return "";
      v = JSON.stringify(v);
    }
    return typeof v === "string" ? u.pathname + " " + impronta((metodo || "POST").toUpperCase() + " " + pagina("data-utente") + " " + u.search + " " + v) : "";
  }
  function sospesi() {
    var s = leggi(GETTONI) || {}, k;
    for (k in s) if (Date.now() - s[k][1] > DURATA) delete s[k];
    return s;
  }
  function sospendi(k, g, daPagina, riga) {
    var s = sospesi();
    s[k] = [g, Date.now(), daPagina ? 1 : 0, riga];
    scrivi(GETTONI, s);
  }
  function gettone(k, daPagina, riga) {
    var prima = k && sospesi()[k];
    var g = prima ? prima[0] : Array.from(crypto.getRandomValues(new Uint8Array(16)), function (b) { return (b + 256).toString(16).slice(1); }).join("");
    if (k) sospendi(k, g, daPagina, riga);
    return g;
  }
  // la risposta di un percorso butta solo i suoi: quella di un altro gesto non dice niente su questo
  function arrivata(percorso) {
    var s = sospesi(), k;
    for (k in s) if (k.indexOf(percorso + " ") === 0) delete s[k];
    scrivi(GETTONI, s);
  }

  // ---------- invio: non riparte, si copia, prende il gettone ----------
  var partiti = []; // [modulo, pulsante in attesa]
  var parte = null; // il modulo che sta partendo davvero: solo il suo «formdata» vuole il gettone
  // inVolo: c'è un invio senza risposta, anche se la sua finestra è chiusa e il pulsante libero. appena: sta partendo ora
  var inVolo = false, appena = false;
  function libera(quali) {
    partiti = partiti.filter(function (p) {
      if (quali && !quali(p)) return true;
      if (p[1]) p[1].removeAttribute("aria-busy");
      return false;
    });
  }
  // il secondo invio si ferma prima di ogni ascoltatore dell'app
  addEventListener("submit", function (e) {
    var f = e.target, b = e.submitter;
    if (posta(f, b) && cambiaPagina(f, b) && partiti.some(function (p) { return p[0] === f; })) {
      e.preventDefault();
      e.stopImmediatePropagation();
    }
  }, true);
  // su window viene dopo tutti: chi manda il modulo con fetch ha già chiamato preventDefault
  addEventListener("submit", function (e) {
    var f = e.target, b = e.submitter, copiato = false;
    if (e.defaultPrevented || !posta(f, b)) return;
    var qui = cambiaPagina(f, b);
    parte = { f: f, b: b, qui: qui };
    var prima = inVolo;
    if (qui) {
      if (inVolo) senzaRisposta(); // un altro modulo prende il posto di quello in volo
      inVolo = appena = true;
      // non «disabled»: toglierebbe il fuoco e il name=value del pulsante. Da script senza pulsante vale il primo d'invio
      var p = b || Array.from(f.elements).find(function (c) { return c.type === "submit"; });
      if (p && p.hasAttribute("aria-busy")) p = null;
      if (p) p.setAttribute("aria-busy", "true");
      partiti.push([f, p]);
      copiato = copia(f, b);
    }
    setTimeout(function () { // un ascoltatore venuto dopo può ancora annullare: allora non è partito niente
      parte = null;
      appena = false;
      if (!e.defaultPrevented) return;
      inVolo = prima;
      libera(function (x) { return x[0] === f; });
      if (copiato) togli(MODULO);
    });
  });
  document.addEventListener("formdata", function (e) {
    var f = e.target, ora = parte;
    if (!ora || ora.f !== f || pagina("data-gettone") === null || e.formData.has("gettone")) return;
    parte = null;
    var k = "", u = indirizzo(f, ora.b);
    if (ora.qui && !Array.from(f.elements).some(function (c) { return c.matches("input,select,textarea") && segreto(c); })) {
      k = chiaveInvio(u, Array.from(e.formData).filter(function (x) {
        var c = f.elements.namedItem(x[0]); // i campi che cambiano a ogni pagina non fanno un contenuto diverso
        var cambia = c && (c.hasAttribute ? c.hasAttribute("data-cambia") : c.length > 0 && Array.from(c).every(function (el) { return el.hasAttribute && el.hasAttribute("data-cambia"); }));
        return !cambia;
      }));
    }
    // lo stesso modulo sulla stessa riga: utente, indirizzo, nomi dei campi e valori di quelli nascosti
    var stessaRiga = impronta([pagina("data-utente"), u.pathname, u.search, Array.from(f.elements, function (c) { return c.name; }), riga(f)].join(" "));
    e.formData.set("gettone", gettone(k, true, stessaRiga));
  });
  // ciò che è partito non avrà una pagina di risposta: la copia aspetta il suo modulo, il gettone il prossimo invio uguale
  function senzaRisposta() {
    var m = leggi(MODULO), s = sospesi(), k;
    if (m) { m.x = 1; scrivi(MODULO, m); }
    for (k in s) s[k][2] = 0;
    if (Object.keys(s).length) scrivi(GETTONI, s);
  }
  // la pagina è rimasta, o è tornata dalla cache com'era: niente più in attesa
  function nonPassato() {
    inVolo = false;
    libera();
    senzaRisposta();
  }
  addEventListener("pageshow", function (e) { if (e.persisted) nonPassato(); });
  // Interrompi (✕, Esc): Chrome lo dice con «navigateerror». Lo dice anche quando un'altra navigazione prende il posto della prima:
  // per una linguetta o un #ancora «navigate» segue subito, per un secondo modulo più tardi (lo dice «appena»). Lì non si libera
  if (window.navigation) {
    var interrotta;
    navigation.addEventListener("navigateerror", function () { if (!appena) interrotta = setTimeout(nonPassato); });
    navigation.addEventListener("navigate", function (e) {
      clearTimeout(interrotta);
      // un collegamento o uno script porta altrove mentre si aspetta: l'invio è annullato, anche se poi la pagina resta
      // (un allegato, un numero di telefono), e la pagina che arriva, anche subito, non è la sua risposta
      if (inVolo && !e.formData && !e.destination.sameDocument && e.downloadRequest === null) nonPassato();
    });
  }
  // Safari non dice niente di un collegamento a telefono o posta: il pulsante si libera lo stesso. Copia e gettone restano come sono
  document.addEventListener("click", function (e) {
    if (!e.defaultPrevented && e.target.closest && e.target.closest('a[href^="tel:"],a[href^="mailto:"],a[href^="sms:"]')) libera();
  });
  document.addEventListener("close", function (e) {
    var d = e.target;
    if (d.matches && d.matches("dialog.foglio")) libera(function (p) { return d.contains(p[0]); });
  }, true);

  // fetch con l'intestazione X-Gettone, per gli invii fatti da script. url: un indirizzo (testo o URL)
  function invia(url, opzioni) {
    var o = opzioni || {}, u = new URL(url, location.href);
    if (/^(get|head)$/i.test(o.method || "get") || u.origin !== location.origin) return fetch(url, o);
    var k = chiaveInvio(u, o.body, o.method), g = gettone(k), testa = new Headers(o.headers);
    testa.set("X-Gettone", g);
    return fetch(url, Object.assign({}, o, { headers: testa })).then(function (r) {
      if (r.status < 400) arrivata(u.pathname); // il server non tiene gli errori, e un 504 può venire dopo la scrittura
      return r;
    }, function (e) {
      if (k) sospendi(k, g); // senza risposta: la prossima volta lo stesso
      throw e;
    });
  }
  window.gesti = { invia: invia };

  // prima di rimettere il modulo: un nascosto non ha un valore di partenza suo, e serve sapere quello della pagina
  document.querySelectorAll("input[type=hidden][data-rimetti]").forEach(function (c) {
    c.pindotPartenza = c.value;
  });
  rimettiPosto();
  rimettiModulo();
  // risposta arrivata: ciò che è partito con lei non è più in sospeso. Il resto aspetta i suoi 10 minuti
  if (fallita) return; // ricaricandola l'invio riparte: tutto com'era
  var s = sospesi(), k, risposte = [];
  // buttare può solo la prima pagina che si vede dopo l'invio: se non è la sua risposta, non lo sarà nessuna
  for (k in s) if (s[k][2] && daInvio(s[k][1])) { risposte.push(s[k]); delete s[k]; } else s[k][2] = 0;
  // vista la risposta, ciò che era rimasto in sospeso prima per la stessa riga è superato: lo stesso voto si deve poter rifare
  risposte.forEach(function (r) {
    for (k in s) if (s[k][3] === r[3] && s[k][1] <= r[1]) delete s[k];
  });
  if (Object.keys(s).length) scrivi(GETTONI, s); else togli(GETTONI);
})();
