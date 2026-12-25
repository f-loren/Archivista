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

  var voce = document.createElement("div"); // l'unica regione che parla ai lettori di schermo
  voce.className = "sr";
  voce.setAttribute("aria-live", "polite");
  document.body.appendChild(voce);

  function ferma(e) { e.preventDefault(); e.stopImmediatePropagation(); }

  // e.pindotDoppio: il clic è il seguito di un gesto (doppio clic o tocco). Safari e Firefox col dito danno detail 1
  // a tutti e due: conta anche quanto è vicino al clic di prima. Col mouse il conto c'è e vale solo quello.
  // detail 0 (tastiera, script) non conta mai. Il seguito che cade in un'altra finestra, menu o avviso (o ne esce) si ferma:
  // il primo ha aperto o chiuso qualcosa, e lì sotto c'è ciò che non si è ancora visto.
  // Su window in cattura e per primo: lo leggono gli altri ascoltatori del clic
  var ultimo = null, tipo = ""; // tipo: di quando il dito si appoggia, perché Safari può chiamare «mouse» il clic di un tocco
  window.addEventListener("pointerdown", function (e) { tipo = e.pointerType; }, true);
  window.addEventListener("click", function (e) {
    if (!e.detail) return;
    e.pindotDoppio = e.detail > 1 || tipo !== "mouse" && !!ultimo && e.timeStamp - ultimo.t < DOPPIO_MS && Math.hypot(e.clientX - ultimo.x, e.clientY - ultimo.y) < DOPPIO_PX;
    var dove = e.target.closest && e.target.closest("dialog,.toast"), altrove = e.pindotDoppio && ultimo && dove !== ultimo.dove;
    if (e.pindotDoppio && ultimo) dove = ultimo.dove; // tutto il gesto conta da dove è cominciato
    ultimo = { t: e.timeStamp, x: e.clientX, y: e.clientY, dove: dove };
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
    document.body.appendChild(e);
    etichetta = { el: e, da: da, nome: nome, t: ms && setTimeout(togliEtichetta, ms) };
    // chiudendo un menu il browser ridà il fuoco mentre ancora non lascia aprire un popover: si riprova un giro dopo
    if (e.popover) try { e.showPopover(); } catch (x) { setTimeout(function () { if (e.isConnected) { e.showPopover(); piazza(); } }); }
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
  window.pindot = { parla: parla, decodifica: decodifica, soloIcona: soloIcona, durata: durata, disarma: disarma };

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
    ATTRIBUTI.forEach(function (nome, i) {
      if (a.prima[i] === null) el.removeAttribute(nome);
      else el.setAttribute(nome, a.prima[i]);
    });
    STILI.forEach(function (nome, i) { el.style[nome] = a.stile[i]; });
    if (etichetta && etichetta.da === el) togliEtichetta();
    voce.textContent = "";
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
        if (el.isConnected) a.t = parla(el, a.parole = el.getAttribute("data-attesa") || "In corso");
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
  var RADIO = ".choice input[type=radio],.chips input[type=radio],.opt input[type=radio]";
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

  function spazi(el) {
    if (!el.validity || !TESTI.test(el.type)) return;
    var mio = messi.get(el);
    if (el.validity.customError && el.validationMessage !== mio) return;
    if (el.required && el.value && !el.value.trim()) {
      var m = testo(el, "data-vuoto") || "Compila questo campo: gli spazi non bastano.";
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
    if (copia) copia.querySelectorAll("select,textarea,.hint,.err,.sr").forEach(function (x) { x.remove(); });
    return copia && copia.textContent.replace("(facoltativo)", "").trim() || el.getAttribute("aria-label") || el.name;
  }

  function messaggio(el) {
    var v = el.validity;
    if (v.customError && messi.get(el) !== el.validationMessage) return el.validationMessage;
    if (v.valueMissing || v.customError) {
      var come = el.type === "checkbox" ? "Spunta" : el.type === "radio" || el.tagName === "SELECT" ? "Scegli una voce in" : "Compila";
      return testo(el, "data-vuoto") || come + " «" + nome(el) + "».";
    }
    return testo(el, "data-errore") || "Controlla «" + nome(el) + "».";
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
      if (!fld) (el.closest(".fld-u,.fld-riga,label") || el).after(riga);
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
    sr.textContent = gia ? gia.textContent : riga.dataset.prefisso || el.form.getAttribute("data-prefisso") || "Errore: ";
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
    titolo.textContent = form.getAttribute("data-errori") || "Il modulo non è stato inviato";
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
    for (var d = meta.closest("details"); d; d = d.parentElement.closest("details")) d.open = true;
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
    var radice = document.documentElement.style;
    document.querySelectorAll(".bar").forEach(function (barra, n) {
      var nome = barra.querySelector(".bar-title"), comandi = barra.querySelector(":scope > .acts");
      if (nome) {
        // a conferma armata la barra non si riordina: il secondo tocco deve cadere dove è caduto il primo
        if (!barra.querySelector(".conferma")) {
          barra.classList.remove("lunga");
          if (nome.scrollWidth > nome.clientWidth) barra.classList.add("lunga");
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
      if (n) return; // per la pagina vale la prima barra
      radice.setProperty("--barra-alta", barra.offsetHeight + "px");
      if (alti) radice.setProperty("--comandi-alti", alti + "px");
    });
  }
  // una volta per fotogramma, senza rimandare: chi cambia la pagina a ogni fotogramma non la ferma
  function pianificaBarre() {
    if (!giroBarre) giroBarre = requestAnimationFrame(function () { giroBarre = 0; misuraBarre(); });
  }
  var occhioBarre = new ResizeObserver(pianificaBarre);
  function guardaBarre() {
    document.querySelectorAll(".bar, .bar > .acts, .bar-title").forEach(function (el) { occhioBarre.observe(el); });
    pianificaBarre();
  }
  // anche le barre nate dopo e i comandi cambiati
  new MutationObserver(guardaBarre).observe(document.body, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ["hidden"] });
  guardaBarre();
  document.fonts.ready.then(pianificaBarre);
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
    if (!d.classList.contains("foglio") || d.open) return apriNativo.apply(d, arguments);
    var prima = document.activeElement;
    var da = origine(comando || (prima && prima !== document.body ? prima : cliccato), d);
    var catena = [];
    for (var p = da && da.parentElement; p && p !== document.body; p = p.parentElement) catena.push(p);
    var scelto = d.matches("[autofocus]") || Array.from(d.querySelectorAll("[autofocus]")).some(function (x) { return x.closest("dialog") === d; });
    // col dito la tastiera non deve aprirsi da sola: il fuoco va alla finestra, prima che il browser scelga un campo
    var fermo = !scelto && dito && !tasti;
    if (fermo) { d.tabIndex = -1; d.setAttribute("autofocus", ""); }
    if (innerWidth > radice.clientWidth) radice.style.scrollbarGutter = "stable"; // la pagina non si sposta quando si blocca
    apriNativo.apply(d, arguments);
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
    comando = apre;
    try { d.showModal(); } finally { comando = null; }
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
    m.style.left = m.style.top = "0px"; // si misura da un angolo: vicino a un bordo si stringerebbe
    var w = m.offsetWidth, h = m.offsetHeight, vw = document.documentElement.clientWidth, vh = document.documentElement.clientHeight;
    var sinistra = r.left + w > vw - BORDO, su = r.bottom + stacco + h > vh - BORDO && r.top - stacco - h >= BORDO;
    m.style.left = Math.max(BORDO, Math.min(sinistra ? r.right - w : r.left, vw - w - BORDO)) + "px";
    m.style.top = Math.max(BORDO, Math.min(su ? r.top - stacco - h : r.bottom + stacco, vh - h - BORDO)) + "px";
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
    m.pindotDa = da;
    aperto = { m: m, ancora: ancora, da: da, prima: prima };
    comandiDi(m).concat(da && da.matches && da.matches("[aria-haspopup]") ? da : []).forEach(function (c) { c.setAttribute("aria-expanded", "true"); });
    cercato = "";
    m.scrollTop = 0;
    piazza();
    // col mouse e col dito il fuoco sta sul menu: nessuna voce sembra scelta
    (come === "tasti" && voci(m)[0] || m).focus({ preventScroll: true, focusVisible: come === "tasti" });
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
    scelto = !s.isCollapsed && s.rangeCount > 0 && Array.from(s.getRangeAt(0).getClientRects()).some(function (r) { return dentro(r, e.clientX, e.clientY); });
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
    m.setAttribute("aria-label", nome || "Azioni");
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
        t.style.setProperty("--sotto", Math.max(sotto, innerHeight - f.offsetTop) + "px");
      } else f.style.setProperty("--avviso-posto", parseFloat(getComputedStyle(t).bottom) + t.offsetHeight + "px");
      return;
    }
    if (!piede || !piede.offsetHeight) return;
    // misure di impaginazione: valgono anche mentre la finestra sta ancora entrando
    var su = f.offsetTop + f.clientTop - f.scrollTop;
    for (var e = piede; e && e !== f; e = e.offsetParent) su += e.offsetTop;
    var fondo = innerHeight - parseFloat(getComputedStyle(t).bottom);
    if (fondo > su && fondo - t.offsetHeight < su + piede.offsetHeight && su >= t.offsetHeight) t.style.setProperty("--sotto", Math.max(sotto, innerHeight - su) + "px");
  }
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
        b.setAttribute("aria-label", "Annulla");
        b.innerHTML = ICONA;
      }
      if (annulla) b.addEventListener("click", function () { via(t); annulla(); });
      t.appendChild(b);
    }
    metti(t, s.textContent);
    return t;
  }

  var occhio = new MutationObserver(guarda);
  occhio.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["open", "class"] });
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
  document.addEventListener("click", function (e) { // il clic, non «toggle»: al caricamento la pagina non si sposta
    var s = e.target.closest && e.target.closest("details.sezione[name]>summary");
    if (s) setTimeout(function () { if (s.parentNode.open) s.scrollIntoView({ block: "nearest" }); });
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

  // un collegamento a qualcosa in un pannello chiuso (anche dall'elenco degli errori) lo apre prima di tutti gli altri ascoltatori
  window.addEventListener("click", function (e) {
    var a = e.target.closest && e.target.closest('a[href^="#"]');
    if (!a || a.parentNode.matches(GRUPPO) || e.button || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
    if (svela(meta(a.getAttribute("href")))) setTimeout(annota); // dopo il salto, nella voce nuova: quella di prima resta com'era
  }, true);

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

  new MutationObserver(sistema).observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["data-viste", "href", "aria-disabled"] });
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
  function comandoDi(m) { return document.querySelector('[popovertarget="' + CSS.escape(m.id) + '"]:not([popovertargetaction=hide])'); }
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
    var c = m && !m.matches(":popover-open") && comandoDi(m);
    if (!c) return;
    c.scrollIntoView({ block: "nearest" }); // il riquadro sta col comando: in vista ci va lui
    c.click();
  }, true);
})();
