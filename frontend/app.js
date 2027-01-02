/* Archivista — Interfaccia vetro darkroom rifinita (D270–D280) */
(() => {
  const api = window.ArchivistaAPI;
  const $ = (id) => document.getElementById(id);
  const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;

  const state = {
    view: "explore",
    diskOnline: true,
    session: null,
    planeCache: new Map(),
    activeLayer: null,
    tileEls: [],
    panX: 0,
    panY: 0,
    zoom: 1,
    dragging: false,
    dragMoved: false,
    dragStartX: 0,
    dragStartY: 0,
    panStartX: 0,
    panStartY: 0,
    // EAD state (D274: hero MUST remain 0 deg frontal always)
    eadFocus: null,
    eadOpened: 0,
    eadWant: 0,
    eadRaf: 0,
    ctxTile: null,
    // Archive state (Memory Lane ribbon default)
    archiveGroups: [],
    archiveActive: null,
    archiveMode: "ribbon", // "ribbon" | "grid"
    archiveFocusIdx: 0,
    // Search state & particle aperture
    searchCriteria: [],
    searchProposal: null,
    searchResults: null,
    particlesPaused: reducedMotion,
    particlesRaf: 0,
    // Collections & Drafts
    collections: [],
    activeCollection: null,
    collectionsMode: "grid",
    drafts: [],
    activeDraft: null,
    draftMode: "sequence", // "sequence" | "prep"
    draftFocusIdx: 0,
    cartPrepMode: false,
    pendingConflict: null,
    draftSource: null,
    lastCartCount: -1,
  };

  const F_PERSPECTIVE = 1570;
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const lerp = (a, b, t) => a + (b - a) * t;
  const smooth = (t) => {
    const c = clamp(t, 0, 1);
    return c * c * (3 - 2 * c);
  };
  const pad2 = (n) => String(n).padStart(2, "0");

  let toastTimer = 0;
  function showToast(msg) {
    const elNode = $("toast");
    elNode.textContent = msg;
    elNode.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      elNode.hidden = true;
    }, 3200);
  }

  async function withBusy(btn, busyLabel, fn) {
    if (!btn) return fn();
    if (btn.dataset.busy === "1") return;
    const prevDisabled = btn.disabled;
    const prevText = btn.textContent;
    btn.dataset.busy = "1";
    btn.disabled = true;
    btn.setAttribute("aria-busy", "true");
    if (busyLabel) btn.textContent = busyLabel;
    try {
      return await fn();
    } finally {
      delete btn.dataset.busy;
      btn.disabled = prevDisabled;
      btn.removeAttribute("aria-busy");
      if (busyLabel) btn.textContent = prevText;
    }
  }

  function renderLoading(host, msg) {
    host.innerHTML = "";
    host.append(
      el("div", { class: "empty-state is-loading", role: "status", "aria-live": "polite" }, [
        el("p", { text: msg || "Caricamento..." }),
      ])
    );
  }

  function renderError(host, msg, onRetry) {
    host.innerHTML = "";
    const children = [el("p", { text: msg || "Si è verificato un errore." })];
    if (typeof onRetry === "function") {
      children.push(
        el("button", { type: "button", class: "btn btn-primary", text: "Riprova", onclick: onRetry })
      );
    }
    host.append(el("div", { class: "empty-state", role: "alert" }, children));
  }

  function setProgress(ratio) {
    const fil = $("progress-filament");
    if (!fil) return;
    if (ratio === null || ratio <= 0 || ratio >= 1) {
      fil.classList.remove("is-active");
      fil.style.transform = "scaleX(0)";
      return;
    }
    fil.classList.add("is-active");
    fil.style.transform = `scaleX(${clamp(ratio, 0.04, 1).toFixed(3)})`;
  }

  function el(tag, attrs = {}, children = []) {
    const node = document.createElement(tag);
    Object.entries(attrs).forEach(([k, v]) => {
      if (v === null || v === undefined || v === false) return;
      if (k === "class") node.className = v;
      else if (k === "text") node.textContent = v;
      else if (k.startsWith("on") && typeof v === "function") node.addEventListener(k.slice(2), v);
      else if (v === true) node.setAttribute(k, "");
      else node.setAttribute(k, String(v));
    });
    for (const child of children) {
      if (child === null || child === undefined || child === false) continue;
      node.append(typeof child === "string" ? document.createTextNode(child) : child);
    }
    return node;
  }

  function svgIcon(paths) {
    const ns = "http://www.w3.org/2000/svg";
    const s = document.createElementNS(ns, "svg");
    s.setAttribute("class", "icon");
    s.setAttribute("viewBox", "0 0 24 24");
    s.setAttribute("aria-hidden", "true");
    for (const d of paths) {
      const p = document.createElementNS(ns, "path");
      p.setAttribute("d", d);
      s.append(p);
    }
    return s;
  }

  function openDialog(id) {
    const dlg = $(id);
    if (dlg && !dlg.open) dlg.showModal();
  }

  function closeDialog(id) {
    const dlg = $(id);
    if (dlg && dlg.open) {
      dlg.close();
      dlg.returnValue = "";
    }
  }

  function setupDialogs() {
    document.querySelectorAll("[data-close]").forEach((btn) => {
      btn.addEventListener("click", () => closeDialog(btn.getAttribute("data-close")));
    });
    document.querySelectorAll("dialog.app-dialog").forEach((dlg) => {
      dlg.addEventListener("close", () => {
        dlg.returnValue = "";
      });
    });
    if (!("closedBy" in HTMLDialogElement.prototype)) {
      const outside = (e, dlg) => {
        const r = dlg.getBoundingClientRect();
        return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
      };
      document.querySelectorAll('dialog.app-dialog[closedby="any"]').forEach((dlg) => {
        let downOut = false;
        dlg.addEventListener("pointerdown", (e) => {
          downOut = outside(e, dlg);
        });
        dlg.addEventListener("pointerup", (e) => {
          if (downOut && outside(e, dlg)) dlg.close();
        });
      });
    }
  }

  // --- Indicatore attivo scorrevole nella pillola di navigazione ---
  function updateNavIndicator() {
    const pill = $("nav-pill");
    const ind = $("nav-indicator");
    const active = pill && pill.querySelector('.nav-tab[aria-current="page"]');
    if (!pill || !ind || !active) return;
    const x = active.offsetLeft;
    const w = active.offsetWidth;
    if (w <= 0) return;
    ind.style.transform = `translateX(${x.toFixed(1)}px) scaleX(${(w / 100).toFixed(4)})`;
  }

  // --- Bootstrap ---
  async function init() {
    setupDialogs();
    bindTopNav();
    bindExploreInteractions();
    bindCartDock();
    bindContextMenu();
    bindArchiveControls();
    bindSearch();
    bindForms();
    bindKeyboard();
    initParticleAperture();

    setProgress(0.35);
    try {
      const [health, sess, rec] = await Promise.all([
        api.health(),
        api.cart(),
        api.recovery(),
      ]);
      state.diskOnline = health.disk_online;
      state.session = sess;
      updateOfflineUI();
      updateStatusPill(health.explore_count);
      renderCartDock();
      updateNavIndicator();

      if (rec && rec.has_recovery) {
        showRecoveryDialog(rec);
      }

      setProgress(0.75);
      await loadActiveBranch();
      setProgress(1);
      subscribeSSE();
      window.__archivistaReady = true;
    } catch (err) {
      setProgress(0);
      $("status-pill").textContent = "Errore di connessione";
      showToast(err.message || "Impossibile contattare il server");
    }
  }

  function subscribeSSE() {
    api.subscribeEvents({
      inventory_scanned: async () => {
        state.planeCache.clear();
        const health = await api.health();
        state.diskOnline = health.disk_online;
        updateOfflineUI();
        updateStatusPill(health.explore_count);
        if (state.view === "explore") await loadActiveBranch();
        if (state.view === "archive") await loadArchiveGroups();
        showToast("Catalogo aggiornato");
      },
      cart_updated: async () => {
        state.session = await api.cart();
        renderCartDock();
        syncExploreTileBadges();
      },
      collection_saved: async () => {
        state.collections = (await api.collections()).collections || [];
        if (state.view === "collections") renderCollectionsView();
      },
    });
  }

  function updateOfflineUI() {
    $("offline-banner").hidden = state.diskOnline;
    $("status-pill").classList.toggle("is-offline", !state.diskOnline);
    $("status-dot").classList.toggle("is-offline", !state.diskOnline);
    const diskBadge = $("status-detail-disk");
    diskBadge.textContent = state.diskOnline ? "Online" : "Offline";
    diskBadge.classList.toggle("is-ok", state.diskOnline);
    diskBadge.classList.toggle("is-warn", !state.diskOnline);
    const rescan = $("btn-rescan");
    if (rescan) rescan.disabled = !state.diskOnline;
  }

  function updateStatusPill(count) {
    const pill = $("status-pill");
    const n = count !== undefined ? count : state.activeLayer ? state.activeLayer.tiles.length : 0;
    $("status-detail-count").textContent = `${n} foto`;
    if (!state.diskOnline) {
      pill.textContent = "Offline · anteprime";
      return;
    }
    if (state.eadOpened > 0.5 && state.eadFocus) {
      pill.textContent = state.eadFocus.file_name || `Scatto ${state.eadFocus.shot_id}`;
      return;
    }
    pill.textContent = `${n} foto`;
  }

  // --- Navigation ---
  function bindTopNav() {
    document.querySelectorAll(".nav-tab").forEach((btn) => {
      btn.addEventListener("click", () => switchView(btn.getAttribute("data-view")));
    });

    $("status-capsule").addEventListener("click", () => {
      const card = $("status-popover-detail");
      const open = card.hidden;
      card.hidden = !open;
      $("status-capsule").setAttribute("aria-expanded", String(open));
    });

    document.addEventListener("click", (e) => {
      const card = $("status-popover-detail");
      if (!card.hidden && !e.target.closest("#status-capsule, #status-popover-detail")) {
        card.hidden = true;
        $("status-capsule").setAttribute("aria-expanded", "false");
      }
    });

    $("btn-new-tour").addEventListener("click", () => {
      if (state.session && (state.session.cart.length > 0 || state.session.flags.length > 0 || state.session.branches.length > 1)) {
        openDialog("dlg-new-tour");
      } else {
        confirmNewTour();
      }
    });

    $("btn-confirm-new-tour").addEventListener("click", (e) => {
      withBusy(e.currentTarget, "Avvio...", async () => {
        await confirmNewTour();
        closeDialog("dlg-new-tour");
      });
    });

    $("btn-back-origin").addEventListener("click", returnToOrigin);
    if (typeof ResizeObserver === "function" && $("nav-pill")) {
      const ro = new ResizeObserver(() => requestAnimationFrame(updateNavIndicator));
      ro.observe($("nav-pill"));
    }
    if (document.fonts && document.fonts.ready) {
      document.fonts.ready.then(updateNavIndicator).catch(() => {});
    }
    window.addEventListener("resize", () => {
      updateNavIndicator();
      requestAnimationFrame(updateNavIndicator);
      setTimeout(updateNavIndicator, 120);
      if (state.view === "explore") renderExploreWall();
      if (state.view === "archive" && state.archiveActive && state.archiveMode === "ribbon") {
        positionRibbonTrack();
      }
    });
  }

  async function confirmNewTour() {
    try {
      state.session = await api.newTour(Date.now());
      state.planeCache.clear();
      state.panX = 0;
      state.panY = 0;
      state.zoom = 1;
      closeEAD(true);
      await loadActiveBranch();
      renderCartDock();
      await switchView("explore");
      showToast("Nuovo giro avviato: Carrello e flag azzerati");
    } catch (err) {
      showToast(err.message);
    }
  }

  function updateBackOriginButton() {
    const btn = $("btn-back-origin");
    if (!state.session) {
      btn.hidden = true;
      return;
    }
    if (state.view === "archive" && state.session.archive_return) {
      btn.hidden = false;
      btn.textContent = "Torna a Esplora";
    } else if (state.view === "explore" && state.session.explore_return) {
      btn.hidden = false;
      btn.textContent = "Torna ad Archivio";
    } else {
      btn.hidden = true;
    }
  }

  async function returnToOrigin() {
    if (!state.session) return;
    if (state.view === "archive" && state.session.archive_return) {
      const snap = state.session.archive_return;
      state.session.archive_return = null;
      state.session.active_layer_id = snap.branch_id;
      await api.saveNavState({
        active_view: "explore",
        active_layer_id: snap.branch_id,
        archive_return: null,
        explore_return: state.session.explore_return,
      });
      await switchView("explore");
      await loadActiveBranch();
      state.panX = snap.pan_x || 0;
      state.panY = snap.pan_y || 0;
      state.zoom = snap.zoom || 1;
      renderExploreWall();
      updateBackOriginButton();
      return;
    }
    if (state.view === "explore" && state.session.explore_return) {
      const snap = state.session.explore_return;
      state.session.explore_return = null;
      await api.saveNavState({
        active_view: "archive",
        explore_return: null,
        archive_return: state.session.archive_return,
      });
      await switchView("archive");
      await openArchiveGroup(snap.origin_kind, snap.origin_label);
      updateBackOriginButton();
    }
  }

  async function switchView(view) {
    if (state.eadOpened > 0 && view !== "explore") {
      closeEAD(true);
    }
    state.view = view;
    document.querySelectorAll(".nav-tab").forEach((btn) => {
      if (btn.getAttribute("data-view") === view) btn.setAttribute("aria-current", "page");
      else btn.removeAttribute("aria-current");
    });
    ["explore", "archive", "search", "collections", "drafts"].forEach((v) => {
      $(`view-${v}`).hidden = v !== view;
    });
    updateNavIndicator();
    updateBackOriginButton();
    syncParticleLoop();

    if (view === "archive" && !state.archiveActive) {
      await loadArchiveGroups();
    } else if (view === "collections") {
      await loadCollectionsView();
    } else if (view === "drafts") {
      await loadDraftsView();
    } else if (view === "explore") {
      renderExploreWall();
    }
  }

  // --- Esplora: piano toroidale + layer associativi + EAD (D185-D190, D240, D274, D279) ---
  function currentBranch() {
    if (!state.session || !state.session.branches.length) return null;
    return (
      state.session.branches.find((b) => b.id === state.session.active_layer_id) ||
      state.session.branches[0]
    );
  }

  function saveCurrentBranchViewport() {
    const b = currentBranch();
    if (!b) return;
    b.pan_x = Math.round(state.panX * 10) / 10;
    b.pan_y = Math.round(state.panY * 10) / 10;
    b.zoom = Math.round(state.zoom * 100) / 100;
  }

  let navPersistTimer = 0;
  function scheduleNavPersist() {
    saveCurrentBranchViewport();
    clearTimeout(navPersistTimer);
    navPersistTimer = setTimeout(() => {
      if (!state.session) return;
      api.saveNavState({
        active_view: state.view,
        active_layer_id: state.session.active_layer_id,
        default_compass: state.session.default_compass,
        branches: state.session.branches,
        archive_return: state.session.archive_return,
        explore_return: state.session.explore_return,
      }).catch(() => {});
    }, 350);
  }

  async function loadActiveBranch() {
    const br = currentBranch();
    if (!br) return;
    let data = state.planeCache.get(br.id);
    if (!data) {
      setProgress(0.4);
      if (br.kind === "associative" && br.anchor_shot_id) {
        data = await api.exploreLayer(br.anchor_shot_id, br.compass || {});
      } else {
        data = await api.explorePlane(state.session.seed);
      }
      state.planeCache.set(br.id, data);
      setProgress(1);
    }
    state.activeLayer = { ...data, id: br.id };
    state.panX = br.pan_x || 0;
    state.panY = br.pan_y || 0;
    state.zoom = clamp(br.zoom || 1, 0.35, 2.8);
    updateCompassLabels(br);
    renderBranchBar();
    updateStatusPill(data.tiles.length);
    renderExploreWall();
  }

  function renderBranchBar() {
    const bar = $("branch-bar");
    bar.innerHTML = "";
    if (!state.session) return;
    for (const br of state.session.branches) {
      bar.append(
        el("button", {
          type: "button",
          class: "branch-chip",
          role: "tab",
          "aria-current": br.id === state.session.active_layer_id ? "true" : null,
          text: br.label || (br.kind === "random" ? "Piano libero" : `Layer ${br.anchor_shot_id}`),
          onclick: async () => {
            if (br.id === state.session.active_layer_id) return;
            saveCurrentBranchViewport();
            state.session.active_layer_id = br.id;
            closeEAD(true);
            await loadActiveBranch();
            scheduleNavPersist();
          },
        })
      );
    }
    $("btn-compass").hidden = !currentBranch() || currentBranch().kind !== "associative";
  }

  function updateCompassLabels(br) {
    const isAssoc = br && br.kind === "associative";
    const c = (br && br.compass) || {
      north: "Affinità visiva",
      south: "Contrasto visivo",
      west: "Affinità concettuale",
      east: "Contrasto concettuale",
    };
    $("compass-n").textContent = c.north;
    $("compass-s").textContent = c.south;
    $("compass-w").textContent = c.west;
    $("compass-e").textContent = c.east;
    if (!isAssoc) $("explore-stage").classList.remove("show-compass");
  }

  async function openAssociativeLayer(tile, fromArchive = false) {
    saveCurrentBranchViewport();
    const label = tile.file_name
      ? tile.file_name.replace(/\.[^.]+$/, "")
      : `Scatto ${tile.shot_id}`;
    const id = `layer-${tile.shot_id}-${Date.now().toString(36)}`;
    const parent = currentBranch();
    const branch = {
      id,
      kind: "associative",
      label,
      anchor_shot_id: tile.shot_id,
      compass: { ...(state.session.default_compass || {}) },
      pan_x: 0,
      pan_y: 0,
      zoom: 1,
      parent_branch_id: parent ? parent.id : "root",
      created_at_ns: Date.now() * 1e6,
    };
    state.session.branches.push(branch);
    state.session.active_layer_id = id;
    if (fromArchive) {
      state.session.explore_return = {
        origin_kind: state.archiveActive ? state.archiveActive.kind : "",
        origin_label: state.archiveActive ? state.archiveActive.label : "",
        shot_id: tile.shot_id,
        scroll_top: 0,
      };
    }
    closeEAD(true);
    if (state.view !== "explore") await switchView("explore");
    await loadActiveBranch();
    scheduleNavPersist();
    updateBackOriginButton();
  }

  function isShotCollected(shotId) {
    return !!(state.session && state.session.cart.some((it) => it.shot_id === shotId));
  }

  function isShotFlagged(shotId) {
    return !!(state.session && state.session.flags.find((f) => f.shot_id === shotId));
  }

  function renderExploreWall() {
    const wall = $("explore-wall");
    const stage = $("explore-stage");
    const layer = state.activeLayer;
    if (!layer || !layer.tiles) return;

    const vw = stage.clientWidth || window.innerWidth;
    const vh = stage.clientHeight || window.innerHeight;
    const cx = vw / 2;
    const cy = vh / 2;
    const z = state.zoom;
    $("zoom-value").textContent = `${Math.round(z * 100)}%`;

    const isRandom = layer.kind === "random" && layer.world_width > 0 && layer.world_height > 0;
    const wrapOffsets = isRandom
      ? [
          [-layer.world_width, -layer.world_height],
          [0, -layer.world_height],
          [layer.world_width, -layer.world_height],
          [-layer.world_width, 0],
          [0, 0],
          [layer.world_width, 0],
          [-layer.world_width, layer.world_height],
          [0, layer.world_height],
          [layer.world_width, layer.world_height],
        ]
      : [[0, 0]];

    wall.innerHTML = "";
    state.tileEls = [];
    const frag = document.createDocumentFragment();
    const margin = 240;

    for (const tile of layer.tiles) {
      for (const [ox, oy] of wrapOffsets) {
        const sx = cx + (tile.x + ox + state.panX) * z;
        const sy = cy + (tile.y + oy + state.panY) * z;
        const sw = tile.w * z;
        const sh = tile.h * z;
        if (sx + sw / 2 < -margin || sx - sw / 2 > vw + margin || sy + sh / 2 < -margin || sy - sh / 2 > vh + margin) {
          continue;
        }
        const entry = createTileElement(tile, sx, sy, sw, sh, ox === 0 && oy === 0);
        state.tileEls.push(entry);
        frag.append(entry.node);
      }
    }
    wall.append(frag);
    if (state.eadOpened > 0) paintEAD(state.eadOpened);
  }

  function createTileElement(tile, sx, sy, sw, sh, isPrimaryCopy) {
    const collected = isShotCollected(tile.shot_id);
    const flag = isShotFlagged(tile.shot_id);
    const label = tile.file_name || `Scatto ${tile.shot_id}`;

    const node = el("div", {
      class: `tile${tile.is_anchor ? " is-anchor" : ""}${collected ? " is-collected" : ""}${flag ? " is-flagged" : ""}`,
      "data-shot-id": tile.shot_id,
      style: `width:${sw.toFixed(1)}px;height:${sh.toFixed(1)}px;left:${(sx - sw / 2).toFixed(1)}px;top:${(sy - sh / 2).toFixed(1)}px;`,
    });

    const openBtn = el(
      "button",
      {
        type: "button",
        class: "tile-open",
        "aria-label": `Apri fotografia ${label}`,
        onclick: (e) => {
          if (state.dragMoved) {
            e.preventDefault();
            return;
          }
          if (e.detail >= 2) {
            e.preventDefault();
            e.stopPropagation();
            openAssociativeLayer(tile, false);
            return;
          }
          openEAD(tile, { sx, sy, sw, sh }, openBtn);
        },
        ondblclick: (e) => {
          e.preventDefault();
          e.stopPropagation();
          openAssociativeLayer(tile, false);
        },
      },
      [
        el("img", {
          src: api.previewUrl(tile.content_sha256),
          alt: label,
          loading: "lazy",
          draggable: "false",
        }),
      ]
    );

    const badgeText = tile.version_num > 1 ? `v.${tile.version_num}` : tile.origin_label || String(tile.shot_id);
    const badge = el("span", { class: "tile-badge", text: badgeText });
    const etched = el("span", { class: "tile-etched", "aria-hidden": "true" });

    // D279: hover/focus quick-collect + flag icons in top-right corner of the photo.
    const collectBtn = el(
      "button",
      {
        type: "button",
        class: `tile-act-btn${collected ? " is-active" : ""}`,
        "aria-pressed": String(collected),
        "aria-label": collected ? `Nel Carrello: ${label}` : `Raccogli ${label}`,
        title: collected ? "Già nel Carrello" : "Raccogli nel Carrello (C)",
        onclick: (e) => {
          e.stopPropagation();
          collectTile(tile);
        },
      },
      [svgIcon(collected ? ["M5 13l4 4L19 7"] : ["M12 5v14M5 12h14"])]
    );

    const flagBtn = el(
      "button",
      {
        type: "button",
        class: `tile-act-btn${flag ? " is-active" : ""}`,
        "aria-pressed": String(!!flag),
        "aria-label": flag ? `Rimuovi Flag da ${label}` : `Segna Flag su ${label}`,
        title: flag ? "Rimuovi Flag" : "Segna Flag (F)",
        onclick: (e) => {
          e.stopPropagation();
          toggleFlag(tile);
        },
      },
      [svgIcon(["M5 21V4h11l-2 4 2 4H5"])]
    );

    const actions = el("div", { class: "tile-quick-actions" }, [collectBtn, flagBtn]);

    node.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      openContextMenu(e.clientX, e.clientY, tile);
    });
    node.addEventListener("keydown", (e) => {
      if (e.key.toLowerCase() === "c" && !e.metaKey && !e.ctrlKey && !e.altKey) {
        e.preventDefault();
        collectTile(tile);
      } else if (e.key.toLowerCase() === "f" && !e.metaKey && !e.ctrlKey && !e.altKey) {
        e.preventDefault();
        toggleFlag(tile);
      }
    });

    node.append(openBtn, etched, badge, actions);
    return { node, tile, sx, sy, sw, sh, isPrimaryCopy, collectBtn, flagBtn, openBtn };
  }

  function syncExploreTileBadges() {
    for (const entry of state.tileEls) {
      const col = isShotCollected(entry.tile.shot_id);
      const flg = !!isShotFlagged(entry.tile.shot_id);
      const label = entry.tile.file_name || `Scatto ${entry.tile.shot_id}`;
      entry.node.classList.toggle("is-collected", col);
      entry.node.classList.toggle("is-flagged", flg);
      entry.collectBtn.classList.toggle("is-active", col);
      entry.collectBtn.setAttribute("aria-pressed", String(col));
      entry.collectBtn.setAttribute("aria-label", col ? `Nel Carrello: ${label}` : `Raccogli ${label}`);
      entry.collectBtn.setAttribute("title", col ? "Già nel Carrello" : "Raccogli nel Carrello (C)");
      entry.collectBtn.replaceChildren(svgIcon(col ? ["M5 13l4 4L19 7"] : ["M12 5v14M5 12h14"]));
      entry.flagBtn.classList.toggle("is-active", flg);
      entry.flagBtn.setAttribute("aria-pressed", String(flg));
      entry.flagBtn.setAttribute("aria-label", flg ? `Rimuovi Flag da ${label}` : `Segna Flag su ${label}`);
      entry.flagBtn.setAttribute("title", flg ? "Rimuovi Flag" : "Segna Flag (F)");
    }
  }

  function currentNeighbors(centerTile) {
    if (!state.activeLayer || !state.activeLayer.tiles) return [];
    return state.activeLayer.tiles
      .filter((t) => t.shot_id !== centerTile.shot_id)
      .map((t) => ({ id: t.shot_id, d: Math.hypot(t.x - centerTile.x, t.y - centerTile.y) }))
      .sort((a, b) => a.d - b.d)
      .slice(0, 6)
      .map((x) => x.id);
  }

  async function collectTile(tile) {
    const br = currentBranch();
    try {
      const res = await api.cartAdd({
        shot_id: tile.shot_id,
        version_id: tile.version_id,
        version_num: tile.version_num || 1,
        content_sha256: tile.content_sha256,
        encounter: {
          branch_id: br ? br.id : "root",
          pan_x: state.panX,
          pan_y: state.panY,
          zoom: state.zoom,
          neighbor_shot_ids: currentNeighbors(tile),
        },
        pos_x: 0,
        pos_y: 0,
        scale: 1,
      });
      state.session = res.state;
      renderCartDock();
      syncExploreTileBadges();
      showToast(res.status === "already_in_cart" ? "Già raccolta in questo giro" : "Aggiunta al Carrello");
    } catch (err) {
      showToast(err.message);
    }
  }

  async function toggleFlag(tile) {
    try {
      if (isShotFlagged(tile.shot_id)) {
        state.session = await api.flagRemove(tile.shot_id);
        showToast("Flag rimosso");
      } else {
        state.session = await api.flagAdd(tile.shot_id, tile.content_sha256);
        showToast("Flag aggiunto");
      }
      renderCartDock();
      syncExploreTileBadges();
    } catch (err) {
      showToast(err.message);
    }
  }

  // --- Animazione EAD (460ms open / 320ms close, hero SEMPRE 0° D274) ---
  let eadOrigin = { sx: 640, sy: 400, sw: 300, sh: 200 };
  let eadInvoker = null;

  function openEAD(tile, geom, invokerBtn) {
    cancelAnimationFrame(state.eadRaf);
    state.eadFocus = tile;
    eadOrigin = geom;
    eadInvoker = invokerBtn || null;
    const heroImg = $("ead-hero-img");
    heroImg.src = api.previewUrl(tile.content_sha256);
    heroImg.alt = tile.file_name || `Scatto ${tile.shot_id}`;
    animateEAD(1);
  }

  function closeEAD(instant = false) {
    if (!state.eadFocus && state.eadOpened === 0) return;
    cancelAnimationFrame(state.eadRaf);
    if (instant) {
      state.eadWant = 0;
      state.eadOpened = 0;
      paintEAD(0);
      state.eadFocus = null;
      return;
    }
    animateEAD(0);
  }

  function animateEAD(target) {
    if (target === state.eadWant && target === 1) return;
    const from = state.eadOpened;
    const duration = reducedMotion ? 80 : Math.max(90, (target ? 460 : 320) * Math.abs(target - from));
    const start = performance.now();
    state.eadWant = target;

    function tick(now) {
      const t = clamp((now - start) / duration, 0, 1);
      const ease = target ? 1 - Math.pow(1 - t, 2.7) : 1 - Math.pow(1 - t, 2.15);
      state.eadOpened = lerp(from, target, ease);
      paintEAD(state.eadOpened);
      if (t < 1) {
        state.eadRaf = requestAnimationFrame(tick);
        return;
      }
      if (target) {
        $("ead-hero").focus({ preventScroll: true });
      } else {
        const inv = eadInvoker;
        state.eadFocus = null;
        if (inv && inv.isConnected) inv.focus({ preventScroll: true });
      }
    }
    tick(start);
  }

  function paintEAD(p) {
    const stage = $("explore-stage");
    const vw = stage.clientWidth || window.innerWidth;
    const vh = stage.clientHeight || window.innerHeight;
    const cx = vw / 2;
    const cy = vh / 2;

    const moving = p > 0.001;
    const arc = reducedMotion ? 0 : Math.sin(Math.PI * p);
    const side = Math.tanh((eadOrigin.sx - cx) / Math.max(200, vw * 0.25));
    const depth = smooth(p);
    const glow = Math.pow(arc, 1.3);

    const wall = $("explore-wall");
    if (wall.inert !== (moving || !!state.eadWant)) {
      wall.inert = moving || !!state.eadWant;
    }

    $("explore-veil").style.opacity = String(0.85 * (p * 0.54 + depth * 0.46));
    $("explore-light").style.opacity = String(0.26 * glow);
    wall.style.filter = depth < 0.03 ? "none" : `blur(${(3.8 * depth).toFixed(2)}px)`;

    for (const entry of state.tileEls) {
      const dist = Math.hypot(entry.sx - eadOrigin.sx, entry.sy - eadOrigin.sy);
      const z = -depth * (112 + dist * 0.105);
      const dx = (14 + 28 * side) * arc;
      const dy = 8 * arc;
      entry.node.style.transform =
        reducedMotion || !moving
          ? "none"
          : `translate3d(${dx.toFixed(1)}px,${dy.toFixed(1)}px,${z.toFixed(1)}px) rotateY(${((cx - entry.sx) * depth * 0.0048).toFixed(3)}deg)`;
      const isSameFocus = state.eadFocus && entry.tile.shot_id === state.eadFocus.shot_id && Math.hypot(entry.sx - eadOrigin.sx, entry.sy - eadOrigin.sy) < 12;
      entry.node.style.opacity = isSameFocus && moving ? "0" : "1";
    }

    const hero = $("ead-hero");
    const shine = $("ead-hero-shine");
    hero.style.display = moving ? "block" : "none";
    hero.tabIndex = moving ? 0 : -1;

    if (moving && state.eadFocus) {
      const aspect = state.eadFocus.aspect || 1.5;
      const maxW = vw * 0.72;
      const maxH = vh * 0.66;
      let targetW = maxW;
      let targetH = targetW / aspect;
      if (targetH > maxH) {
        targetH = maxH;
        targetW = targetH * aspect;
      }
      hero.style.width = `${targetW.toFixed(1)}px`;
      hero.style.height = `${targetH.toFixed(1)}px`;
      hero.style.marginLeft = `${(-targetW / 2).toFixed(1)}px`;
      hero.style.marginTop = `${(-targetH / 2).toFixed(1)}px`;

      const w = lerp(eadOrigin.sw, targetW, p);
      const d = targetW / Math.max(1, w);
      const x = lerp(eadOrigin.sx, cx, p) - (16 + side * 20) * arc;
      const y = lerp(eadOrigin.sy, cy, p) - 18 * arc;
      const tx = (x - cx) * d;
      const ty = (y - cy) * d;
      const tz = F_PERSPECTIVE * (1 - d);

      // D274 INVARIANT: NEVER rotate or skew #ead-hero (exact 0 deg frontal).
      hero.style.setProperty("--hero-tx", `${tx.toFixed(2)}px`);
      hero.style.setProperty("--hero-ty", `${ty.toFixed(2)}px`);
      hero.style.setProperty("--hero-tz", `${tz.toFixed(2)}px`);
      hero.style.transform = reducedMotion
        ? "none"
        : `translate3d(${tx.toFixed(2)}px,${ty.toFixed(2)}px,${tz.toFixed(2)}px)`;
      hero.style.opacity = reducedMotion ? String(p) : "1";

      shine.style.background = `linear-gradient(112deg, transparent ${p * 156 - 62}%, var(--light-sheen) ${p * 156 - 28}%, transparent ${p * 156 + 6}%)`;
      shine.style.opacity = String(0.7 * glow);
    }

    const r = smooth((p - 0.74) / 0.26);
    const retWrap = $("ead-return-wrap");
    const retBtn = $("ead-return-btn");
    retWrap.style.opacity = String(r);
    retWrap.style.transform = reducedMotion
      ? "translateX(-50%)"
      : `translate(-50%, ${(16 * (1 - r)).toFixed(1)}px) scale(${(0.92 + 0.08 * r).toFixed(3)})`;
    retWrap.style.pointerEvents = r > 0.75 ? "auto" : "none";
    retBtn.tabIndex = r > 0.75 ? 0 : -1;
    updateStatusPill();
  }

  function bindExploreInteractions() {
    const stage = $("explore-stage");

    $("ead-hero").addEventListener("click", (e) => {
      if (e.detail >= 2 && state.eadFocus) {
        e.preventDefault();
        e.stopPropagation();
        openAssociativeLayer(state.eadFocus, false);
        return;
      }
      closeEAD(false);
    });
    $("ead-hero").addEventListener("dblclick", (e) => {
      if (!state.eadFocus) return;
      e.preventDefault();
      e.stopPropagation();
      openAssociativeLayer(state.eadFocus, false);
    });
    $("ead-return-btn").addEventListener("click", () => closeEAD(false));

    stage.addEventListener("contextmenu", (e) => {
      const tileNode = e.target.closest(".tile[data-shot-id]");
      if (!tileNode || !state.activeLayer) return;
      e.preventDefault();
      const shotId = Number(tileNode.getAttribute("data-shot-id"));
      const tile = state.activeLayer.tiles.find((t) => t.shot_id === shotId);
      if (tile) openContextMenu(e.clientX, e.clientY, tile);
    });

    stage.addEventListener("pointerdown", (e) => {
      if (state.eadOpened > 0 || e.button !== 0) return;
      if (e.target.closest(".tile-act-btn, .explore-hud-top, .zoom-readout, .ead-return-wrap")) return;
      state.dragging = true;
      state.dragMoved = false;
      state.dragStartX = e.clientX;
      state.dragStartY = e.clientY;
      state.panStartX = state.panX;
      state.panStartY = state.panY;
    });

    window.addEventListener("pointermove", (e) => {
      const br = currentBranch();
      if (state.view === "explore" && br && br.kind === "associative" && state.eadOpened === 0) {
        const edge = 76;
        const nearEdge =
          e.clientY < edge + 56 ||
          e.clientY > window.innerHeight - edge - 56 ||
          e.clientX < edge ||
          e.clientX > window.innerWidth - edge;
        stage.classList.toggle("show-compass", nearEdge);
      } else {
        stage.classList.remove("show-compass");
      }

      if (!state.dragging) return;
      const dx = e.clientX - state.dragStartX;
      const dy = e.clientY - state.dragStartY;
      if (Math.hypot(dx, dy) > 6) {
        state.dragMoved = true;
        stage.classList.add("is-dragging");
      }
      if (!state.dragMoved) return;

      let nx = state.panStartX + dx / state.zoom;
      let ny = state.panStartY + dy / state.zoom;
      if (state.activeLayer && state.activeLayer.kind === "random") {
        const w = state.activeLayer.world_width;
        const h = state.activeLayer.world_height;
        if (w > 0) nx = ((((nx + w / 2) % w) + w) % w) - w / 2;
        if (h > 0) ny = ((((ny + h / 2) % h) + h) % h) - h / 2;
      }
      state.panX = nx;
      state.panY = ny;
      renderExploreWall();
    });

    window.addEventListener("pointerup", () => {
      if (!state.dragging) return;
      state.dragging = false;
      stage.classList.remove("is-dragging");
      if (state.dragMoved) {
        scheduleNavPersist();
        setTimeout(() => {
          state.dragMoved = false;
        }, 0);
      }
    });

    stage.addEventListener(
      "wheel",
      (e) => {
        if (state.view !== "explore" || state.eadOpened > 0) return;
        e.preventDefault();
        if (e.ctrlKey || e.metaKey) {
          state.zoom = clamp(state.zoom * (e.deltaY < 0 ? 1.1 : 0.91), 0.35, 2.8);
        } else {
          let nx = state.panX - e.deltaX / state.zoom;
          let ny = state.panY - e.deltaY / state.zoom;
          if (state.activeLayer && state.activeLayer.kind === "random") {
            const w = state.activeLayer.world_width;
            const h = state.activeLayer.world_height;
            if (w > 0) nx = ((((nx + w / 2) % w) + w) % w) - w / 2;
            if (h > 0) ny = ((((ny + h / 2) % h) + h) % h) - h / 2;
          }
          state.panX = nx;
          state.panY = ny;
        }
        renderExploreWall();
        scheduleNavPersist();
      },
      { passive: false }
    );

    $("btn-zoom-in").addEventListener("click", () => {
      state.zoom = clamp(state.zoom * 1.18, 0.35, 2.8);
      renderExploreWall();
      scheduleNavPersist();
    });
    $("btn-zoom-out").addEventListener("click", () => {
      state.zoom = clamp(state.zoom * 0.85, 0.35, 2.8);
      renderExploreWall();
      scheduleNavPersist();
    });
    $("btn-reset-view").addEventListener("click", () => {
      state.panX = 0;
      state.panY = 0;
      state.zoom = 1;
      renderExploreWall();
      scheduleNavPersist();
    });
    $("btn-compass").addEventListener("click", () => {
      const br = currentBranch();
      if (!br) return;
      const c = br.compass || {};
      $("cmp-north").value = c.north || "Affinità visiva";
      $("cmp-south").value = c.south || "Contrasto visivo";
      $("cmp-west").value = c.west || "Affinità concettuale";
      $("cmp-east").value = c.east || "Contrasto concettuale";
      $("cmp-global").checked = false;
      openDialog("dlg-compass");
    });
  }

  // --- Menu contestuale ([popover]) ---
  function bindContextMenu() {
    const menu = $("ctx-menu");
    menu.querySelectorAll("[data-action]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const tile = state.ctxTile;
        if (typeof menu.hidePopover === "function" && menu.matches(":popover-open")) {
          menu.hidePopover();
        }
        if (!tile) return;
        const action = btn.getAttribute("data-action");
        switch (action) {
          case "archive":
            await jumpToArchiveFromExplore(tile);
            break;
          case "layer":
            await openAssociativeLayer(tile, false);
            break;
          case "collect":
            await collectTile(tile);
            break;
          case "flag":
            await toggleFlag(tile);
            break;
          case "versions":
            await showVersionsDialog(tile.shot_id);
            break;
          case "biography":
            await showBiographyDialog(tile.shot_id);
            break;
        }
      });
    });
  }

  function openContextMenu(x, y, tile) {
    state.ctxTile = tile;
    const menu = $("ctx-menu");
    menu.style.left = `${clamp(x, 8, window.innerWidth - 236)}px`;
    menu.style.top = `${clamp(y, 8, window.innerHeight - 256)}px`;
    if (typeof menu.showPopover === "function") {
      menu.showPopover();
    } else {
      menu.classList.add(":popover-open");
    }
  }

  async function jumpToArchiveFromExplore(tile) {
    saveCurrentBranchViewport();
    const br = currentBranch();
    state.session.archive_return = {
      branch_id: br ? br.id : "root",
      pan_x: state.panX,
      pan_y: state.panY,
      zoom: state.zoom,
    };
    await api.saveNavState({
      active_view: "archive",
      active_layer_id: state.session.active_layer_id,
      branches: state.session.branches,
      archive_return: state.session.archive_return,
      explore_return: state.session.explore_return,
    });
    await switchView("archive");
    await openArchiveGroup(tile.origin_kind, tile.origin_label);
    updateBackOriginButton();
  }

  // --- Archivio · Nastro cronologico Memory Lane + Griglia (D191, D206, D210) ---
  function bindArchiveControls() {
    $("btn-archive-back-groups").addEventListener("click", loadArchiveGroups);
    $("btn-archive-ribbon").addEventListener("click", () => {
      state.archiveMode = "ribbon";
      $("btn-archive-ribbon").setAttribute("aria-pressed", "true");
      $("btn-archive-grid").setAttribute("aria-pressed", "false");
      renderActiveArchiveGroup();
    });
    $("btn-archive-grid").addEventListener("click", () => {
      state.archiveMode = "grid";
      $("btn-archive-ribbon").setAttribute("aria-pressed", "false");
      $("btn-archive-grid").setAttribute("aria-pressed", "true");
      renderActiveArchiveGroup();
    });
    $("btn-rescan").addEventListener("click", (e) => {
      withBusy(e.currentTarget, "Scansione...", async () => {
        setProgress(0.45);
        try {
          const rep = await api.scan();
          setProgress(1);
          showToast(`Scansione completata: ${rep.presences} file, ${rep.shots_created} nuovi scatti`);
        } catch (err) {
          setProgress(0);
          showToast(err.message);
        }
      });
    });
  }

  async function loadArchiveGroups() {
    const content = $("archive-content");
    $("btn-archive-back-groups").hidden = true;
    $("archive-mode-toggle").hidden = true;
    state.archiveActive = null;
    renderLoading(content, "Caricamento gruppi Archivio...");
    try {
      const res = await api.archiveGroups();
      state.archiveGroups = res.groups || [];
      content.innerHTML = "";
      if (!state.archiveGroups.length) {
        content.append(el("div", { class: "empty-state" }, [el("p", { text: "Nessun Rullino o Raccolta di origine nel catalogo." })]));
        return;
      }
      const grid = el("div", { class: "group-grid" });
      state.archiveGroups.forEach((g, idx) => {
        const kindLabel = g.origin_kind === "roll" ? "Rullino" : g.origin_kind === "origin_collection" ? "Origine digitale" : "Origine da definire";
        const card = el(
          "article",
          {
            class: "card stagger-item",
            style: `animation-delay:${Math.min(idx, 8) * 32}ms`,
          },
          [
            el("div", { class: "card-media" }, [
              g.cover_sha256 ? el("img", { src: api.previewUrl(g.cover_sha256), alt: g.origin_label || kindLabel, loading: "lazy" }) : null,
            ]),
            el("div", { class: "card-body" }, [
              el("div", { class: "card-title-row" }, [
                el("strong", { text: g.origin_label || kindLabel }),
                el("span", { class: "badge", text: kindLabel }),
              ]),
              el("div", { class: "card-meta", text: `${g.total_shots} scatti · ${g.developed_shots} sviluppati · ${g.undeveloped_count} solo originali` }),
              el("div", { class: "card-actions" }, [
                el("button", {
                  type: "button",
                  class: "btn btn-primary",
                  text: "Apri gruppo",
                  onclick: () => openArchiveGroup(g.origin_kind, g.origin_label),
                }),
              ]),
            ]),
          ]
        );
        grid.append(card);
      });
      content.append(grid);
    } catch (err) {
      renderError(content, err.message, loadArchiveGroups);
    }
  }

  async function openArchiveGroup(kind, label) {
    const content = $("archive-content");
    $("btn-archive-back-groups").hidden = false;
    $("archive-mode-toggle").hidden = false;
    $("btn-archive-ribbon").setAttribute("aria-pressed", String(state.archiveMode === "ribbon"));
    $("btn-archive-grid").setAttribute("aria-pressed", String(state.archiveMode === "grid"));
    renderLoading(content, "Caricamento scatti del gruppo...");
    try {
      const res = await api.archiveGroup(kind, label);
      state.archiveActive = { kind, label, shots: res.shots || [] };
      state.archiveFocusIdx = 0;
      renderActiveArchiveGroup();
    } catch (err) {
      renderError(content, err.message, () => openArchiveGroup(kind, label));
    }
  }

  function formatGroupLabel(kind, label) {
    if (!label) return kind === "roll" ? "Rullino" : "Origine";
    return label.replace(/_/g, " · ");
  }

  function positionRibbonTrack() {
    const track = $("archive-ribbon-track");
    if (!track) return;
    const items = Array.from(track.querySelectorAll(".ribbon-item"));
    if (!items.length) return;
    const active = items[state.archiveFocusIdx];
    if (!active) return;
    const centerOffset = active.offsetLeft + active.offsetWidth / 2;
    track.style.transform = `translateX(${(-centerOffset).toFixed(1)}px)`;

    items.forEach((node, idx) => {
      const dist = Math.abs(idx - state.archiveFocusIdx);
      const op = dist === 0 ? 1 : dist === 1 ? 0.68 : dist === 2 ? 0.4 : 0.22;
      node.style.opacity = String(op);
      node.classList.toggle("is-active", dist === 0);
    });
  }

  function renderActiveArchiveGroup() {
    const content = $("archive-content");
    content.innerHTML = "";
    const active = state.archiveActive;
    if (!active || !active.shots.length) {
      content.append(el("div", { class: "empty-state" }, [el("p", { text: "Nessuno scatto in questo gruppo." })]));
      return;
    }

    if (state.archiveMode === "grid") {
      const grid = el("div", { class: "photo-grid" });
      active.shots.forEach((s, idx) => {
        const latestDev = s.versions.find((v) => v.role === "developed" && v.is_latest);
        const noteText = s.notes.map((n) => `${n.field}: ${n.value}${n.certainty === "uncertain" ? " (?)" : ""}`).join(" · ");
        grid.append(
          el("article", { class: "card stagger-item", style: `animation-delay:${Math.min(idx, 8) * 28}ms` }, [
            el("div", { class: "card-media" }, [el("img", { src: api.previewUrl(s.preview_sha256), alt: `Scatto ${s.shot_id}`, loading: "lazy" })]),
            el("div", { class: "card-body" }, [
              el("div", { class: "card-title-row" }, [
                el("strong", { text: `Scatto #${s.shot_id}` }),
                el("span", {
                  class: `badge${s.is_developed ? " is-ok" : " is-warn"}`,
                  text: s.is_developed ? `v.${latestDev ? latestDev.version_num : 1}` : "Solo originale",
                }),
              ]),
              el("div", { class: "card-meta", text: `${s.versions.length} versioni${s.capture_date_exif ? " · " + s.capture_date_exif : ""}` }),
              noteText ? el("div", { class: "card-meta", text: noteText }) : null,
              el("div", { class: "card-actions" }, [
                latestDev
                  ? el("button", {
                      type: "button",
                      class: "btn btn-primary",
                      text: "Esplora da qui",
                      onclick: () => openAssociativeLayer({ shot_id: s.shot_id, version_id: latestDev.id, version_num: latestDev.version_num, content_sha256: latestDev.content_sha256, file_name: `Scatto ${s.shot_id}` }, true),
                    })
                  : null,
                el("button", { type: "button", class: "btn", text: "Versioni", onclick: () => showVersionsDialog(s.shot_id) }),
                el("button", { type: "button", class: "btn", text: "Appunto", onclick: () => showAddNoteDialog(s.shot_id) }),
              ]),
            ]),
          ])
        );
      });
      content.append(grid);
      return;
    }

    // Memory Lane Ribbon Mode
    const current = active.shots[state.archiveFocusIdx] || active.shots[0];
    const latestDev = current.versions.find((v) => v.role === "developed" && v.is_latest);
    const kindWord = active.kind === "roll" ? "Rullino" : "Origine";

    const header = el("div", { class: "ribbon-header", id: "archive-ribbon-header" }, [
      el("h2", { class: "ribbon-title", text: formatGroupLabel(active.kind, active.label) }),
      el("p", {
        class: "ribbon-subtitle",
        text: `${kindWord} · Scatto #${current.shot_id}${current.capture_date_exif ? " · " + current.capture_date_exif : ""}`,
      }),
    ]);

    const track = el("div", { class: "ribbon-track", id: "archive-ribbon-track" });
    active.shots.forEach((s, idx) => {
      const refVer = s.versions.find((v) => v.role === "developed" && v.is_latest) || s.versions[0];
      const aspect = refVer && refVer.width > 0 && refVer.height > 0 ? clamp(refVer.width / refVer.height, 0.62, 1.9) : 1.5;
      const itemBtn = el(
        "button",
        {
          type: "button",
          class: `ribbon-item${idx === state.archiveFocusIdx ? " is-active" : ""}`,
          style: `aspect-ratio:${aspect.toFixed(3)}`,
          "aria-label": `Seleziona scatto ${s.shot_id}`,
          onclick: () => {
            if (idx === state.archiveFocusIdx) return;
            setArchiveRibbonIndex(idx);
          },
        },
        [el("img", { src: api.previewUrl(s.preview_sha256), alt: `Scatto ${s.shot_id}` })]
      );
      track.append(itemBtn);
    });

    const stage = el("div", { class: "ribbon-stage" }, [
      el("span", { class: "ribbon-tick", "aria-hidden": "true" }),
      el("div", { class: "ribbon-viewport" }, [track]),
    ]);

    const controls = el("div", { class: "ribbon-controls" }, [
      el("button", {
        type: "button",
        class: "btn btn-icon",
        "aria-label": "Scatto precedente",
        disabled: state.archiveFocusIdx <= 0,
        onclick: () => setArchiveRibbonIndex(state.archiveFocusIdx - 1),
      }, [svgIcon(["M15 18l-6-6 6-6"])]),
      el("span", {
        class: "counter-glass",
        text: `${pad2(state.archiveFocusIdx + 1)} / ${pad2(active.shots.length)}`,
      }),
      el("button", {
        type: "button",
        class: "btn btn-icon",
        "aria-label": "Scatto successivo",
        disabled: state.archiveFocusIdx >= active.shots.length - 1,
        onclick: () => setArchiveRibbonIndex(state.archiveFocusIdx + 1),
      }, [svgIcon(["M9 18l6-6-6-6"])]),
      el("span", { class: "bar-divider", "aria-hidden": "true" }),
      el("span", {
        class: `badge${current.is_developed ? " is-ok" : " is-warn"}`,
        text: current.is_developed ? `v.${latestDev ? latestDev.version_num : 1}` : "Solo originale",
      }),
      latestDev
        ? el("button", {
            type: "button",
            class: "btn btn-primary",
            text: "Esplora da qui",
            onclick: () => openAssociativeLayer({ shot_id: current.shot_id, version_id: latestDev.id, version_num: latestDev.version_num, content_sha256: latestDev.content_sha256, file_name: `Scatto ${current.shot_id}` }, true),
          })
        : null,
      el("button", { type: "button", class: "btn", text: "Versioni", onclick: () => showVersionsDialog(current.shot_id) }),
      el("button", { type: "button", class: "btn", text: "Appunto", onclick: () => showAddNoteDialog(current.shot_id) }),
      el("button", { type: "button", class: "btn", text: "Biografia", onclick: () => showBiographyDialog(current.shot_id) }),
    ]);

    content.append(el("div", { class: "ribbon-view" }, [header, stage, controls]));
    requestAnimationFrame(positionRibbonTrack);
  }

  function setArchiveRibbonIndex(nextIdx) {
    if (!state.archiveActive) return;
    const maxIdx = state.archiveActive.shots.length - 1;
    const clamped = clamp(nextIdx, 0, maxIdx);
    if (clamped === state.archiveFocusIdx) return;
    const header = $("archive-ribbon-header");
    if (header && !reducedMotion) header.classList.add("is-fading");
    state.archiveFocusIdx = clamped;
    setTimeout(() => renderActiveArchiveGroup(), reducedMotion ? 0 : 90);
  }

  // --- Ricerca dai ricordi + diaframma particellare monocromatico ---
  let particleDots = [];
  function initParticleAperture() {
    const canvas = $("search-particles");
    if (!canvas) return;
    particleDots = [];
    const total = 380;
    for (let i = 0; i < total; i++) {
      const angle = (i / total) * Math.PI * 2 * 3 + (i % 7) * 0.19;
      const ring = 0.56 + ((i * 73) % 100) / 100 * 0.34;
      const z = ((i * 37) % 100) / 100 * 2 - 1;
      const size = 0.7 + ((i * 19) % 10) / 10 * 1.1;
      particleDots.push({ angle, ring, z, size, phase: i * 0.08 });
    }
    const pauseBtn = $("btn-particles-pause");
    if (pauseBtn) {
      pauseBtn.setAttribute("aria-pressed", String(state.particlesPaused));
      pauseBtn.textContent = state.particlesPaused ? "Riprendi animazione" : "Pausa animazione";
      pauseBtn.addEventListener("click", () => {
        state.particlesPaused = !state.particlesPaused;
        pauseBtn.setAttribute("aria-pressed", String(state.particlesPaused));
        pauseBtn.textContent = state.particlesPaused ? "Riprendi animazione" : "Pausa animazione";
        syncParticleLoop();
      });
    }
    document.addEventListener("visibilitychange", syncParticleLoop);
    drawParticleFrame(0);
  }

  function drawParticleFrame(timeSec) {
    const canvas = $("search-particles");
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const w = canvas.width;
    const h = canvas.height;
    const cx = w / 2;
    const cy = h / 2;
    ctx.clearRect(0, 0, w, h);

    const rot = timeSec * 0.09;
    const maxR = Math.min(w, h) * 0.44;
    for (const d of particleDots) {
      const a = d.angle + rot;
      const wave = 1 + 0.08 * Math.sin(d.phase + timeSec * 0.6);
      const x = cx + Math.cos(a) * maxR * d.ring * wave;
      const y = cy + Math.sin(a) * maxR * d.ring * (0.72 + 0.18 * Math.cos(d.phase * 0.5 + timeSec * 0.35));
      const alpha = clamp(0.18 + (d.z + 1) * 0.34, 0.14, 0.85);
      ctx.fillStyle = `rgba(255,255,255,${alpha.toFixed(2)})`;
      ctx.beginPath();
      ctx.arc(x, y, d.size, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  function syncParticleLoop() {
    cancelAnimationFrame(state.particlesRaf);
    const shouldAnimate = state.view === "search" && !state.particlesPaused && !reducedMotion && !document.hidden;
    if (!shouldAnimate) {
      if (state.view === "search") drawParticleFrame(0);
      return;
    }
    const start = performance.now();
    const tick = (now) => {
      if (state.view !== "search" || state.particlesPaused || document.hidden) return;
      drawParticleFrame((now - start) / 1000);
      state.particlesRaf = requestAnimationFrame(tick);
    };
    state.particlesRaf = requestAnimationFrame(tick);
  }

  function bindSearch() {
    $("search-form").addEventListener("submit", (e) => {
      e.preventDefault();
      const phrase = $("search-input").value.trim();
      if (!phrase) return;
      const submitBtn = e.currentTarget.querySelector('button[type="submit"]');
      withBusy(submitBtn, "Traduzione...", async () => {
        try {
          const tr = await api.searchTranslate(phrase);
          state.searchProposal = tr;
          renderSearchProposal();
        } catch (err) {
          showToast(err.message);
        }
      });
    });
    $("btn-search-run").addEventListener("click", (e) => {
      withBusy(e.currentTarget, "Ricerca...", runSearch);
    });
  }

  function renderSearchProposal() {
    const host = $("search-proposal");
    host.innerHTML = "";
    const tr = state.searchProposal;
    if (!tr) return;

    const card = el("div", { class: "conflict-card" });
    card.append(el("strong", { text: `Proposta per «${tr.phrase}»` }));
    const chips = el("div", { class: "criteria-row" });
    for (const c of tr.proposed_criteria) {
      chips.append(el("span", { class: "criterion-chip is-legend", text: `${c.field}: ${c.value}` }));
    }
    if (!tr.proposed_criteria.length) {
      chips.append(el("span", { class: "card-meta", text: "Nessun criterio corrispondente trovato nel catalogo." }));
    }
    card.append(chips);
    if (tr.unmatched_terms && tr.unmatched_terms.length) {
      for (const u of tr.unmatched_terms) {
        card.append(
          el("div", { class: "card-meta" }, [
            el("span", { text: `Termine non presente nel catalogo: «${u.term}» ` }),
            ...u.suggestions.map((sug) =>
              el("button", {
                type: "button",
                class: "btn",
                text: `Usa «${sug}»`,
                onclick: () => {
                  state.searchCriteria.push({ id: `u-${Date.now()}`, field: "text", value: sug, mode: "strict" });
                  renderSearchCriteria();
                  runSearch();
                },
              })
            ),
          ])
        );
      }
    }
    card.append(
      el("div", { class: "card-actions" }, [
        tr.proposed_criteria.length
          ? el("button", {
              type: "button",
              class: "btn btn-primary",
              text: "Conferma e cerca",
              onclick: () => {
                state.searchCriteria = tr.proposed_criteria.map((c) => ({ ...c }));
                state.searchProposal = null;
                renderSearchProposal();
                renderSearchCriteria();
                runSearch();
              },
            })
          : null,
        el("button", {
          type: "button",
          class: "btn",
          text: "Chiudi",
          onclick: () => {
            state.searchProposal = null;
            renderSearchProposal();
          },
        }),
      ])
    );
    host.append(card);
  }

  function renderSearchCriteria() {
    const host = $("search-criteria");
    host.innerHTML = "";
    state.searchCriteria.forEach((c, idx) => {
      const chip = el("button", {
        type: "button",
        class: `criterion-chip${c.mode === "hint" ? " is-hint" : ""}`,
        title: "Clic per commutare tra Vincolo e Indizio",
        text: `${c.field}: ${c.value} · ${c.mode === "hint" ? "Indizio" : "Vincolo"}`,
        onclick: () => {
          state.searchCriteria[idx].mode = c.mode === "hint" ? "strict" : "hint";
          renderSearchCriteria();
          runSearch();
        },
      });
      const remove = el("button", {
        type: "button",
        class: "btn btn-icon",
        "aria-label": `Rimuovi criterio ${c.value}`,
        text: "×",
        onclick: () => {
          state.searchCriteria.splice(idx, 1);
          renderSearchCriteria();
          runSearch();
        },
      });
      host.append(chip, remove);
    });
  }

  async function runSearch() {
    const host = $("search-results");
    renderLoading(host, "Ricerca nel catalogo...");
    try {
      const res = await api.search(state.searchCriteria);
      state.searchResults = res;
      host.innerHTML = "";
      if (!res.results.length) {
        const blockers = el("div", { class: "blocker-list" });
        for (const b of res.blocking_criteria || []) {
          blockers.append(
            el("button", {
              type: "button",
              class: "btn btn-primary",
              text: `Allenta «${b.field}: ${b.value}» (${b.count_if_relaxed} foto)`,
              onclick: () => {
                const target = state.searchCriteria.find((c) => c.id === b.criterion_id);
                if (target) target.mode = "hint";
                renderSearchCriteria();
                runSearch();
              },
            })
          );
        }
        host.append(
          el("div", { class: "empty-state" }, [
            el("strong", { text: "Nessuna fotografia soddisfa tutti i vincoli" }),
            el("p", {
              class: "panel-subtitle",
              text: res.blocking_criteria.length
                ? "I seguenti criteri impediscono di trovare risultati. Puoi allentarli singolarmente a indizi:"
                : "Prova a rimuovere o modificare un termine di ricerca.",
            }),
            blockers,
          ])
        );
        return;
      }
      const grid = el("div", { class: "photo-grid" });
      res.results.forEach((r, idx) => {
        grid.append(
          el("article", { class: "card stagger-item", style: `animation-delay:${Math.min(idx, 8) * 28}ms` }, [
            el("div", { class: "card-media" }, [el("img", { src: api.previewUrl(r.content_sha256), alt: `Scatto ${r.shot_id}`, loading: "lazy" })]),
            el("div", { class: "card-body" }, [
              el("div", { class: "card-title-row" }, [
                el("strong", { text: `Scatto #${r.shot_id}` }),
                r.matched_uncertain ? el("span", { class: "badge is-warn", text: "Indizio incerto" }) : el("span", { class: "badge", text: `Punti ${r.score}` }),
              ]),
              el("div", { class: "card-actions" }, [
                el("button", {
                  type: "button",
                  class: "btn",
                  text: "Esplora da qui",
                  onclick: () => openAssociativeLayer({ shot_id: r.shot_id, version_id: r.version_id, content_sha256: r.content_sha256 }),
                }),
                el("button", {
                  type: "button",
                  class: "btn btn-primary",
                  text: "Raccogli",
                  onclick: () => collectTile({ shot_id: r.shot_id, version_id: r.version_id, version_num: 1, content_sha256: r.content_sha256, x: 0, y: 0 }),
                }),
              ]),
            ]),
          ])
        );
      });
      host.append(grid);
    } catch (err) {
      renderError(host, err.message, runSearch);
    }
  }

  // --- Pillola Carrello flottante + Flag (D194, D195, D214, D223, D245) ---
  function bindCartDock() {
    $("btn-cart-toggle").addEventListener("click", () => {
      const body = $("cart-dock-body");
      const open = body.hidden;
      body.hidden = !open;
      $("btn-cart-toggle").setAttribute("aria-expanded", String(open));
    });
    $("btn-cart-clear").addEventListener("click", () => {
      if (!state.session || !state.session.cart.length) return;
      openDialog("dlg-clear-cart");
    });
    $("btn-confirm-clear-cart").addEventListener("click", (e) => {
      withBusy(e.currentTarget, "Svuotamento...", async () => {
        try {
          state.session = await api.cartClear();
          closeDialog("dlg-clear-cart");
          renderCartDock();
          syncExploreTileBadges();
          showToast("Carrello svuotato");
        } catch (err) {
          showToast(err.message);
        }
      });
    });
    $("btn-cart-save").addEventListener("click", openSaveCartDialog);
    $("btn-cart-prep").addEventListener("click", async () => {
      state.cartPrepMode = true;
      state.activeCollection = null;
      state.collectionsMode = "prep";
      await switchView("collections");
    });
  }

  function renderCartDock() {
    const cart = state.session ? state.session.cart || [] : [];
    const flags = state.session ? state.session.flags || [] : [];
    const badge = $("cart-count");
    badge.textContent = pad2(cart.length);
    if (state.lastCartCount !== -1 && state.lastCartCount !== cart.length && !reducedMotion) {
      badge.classList.add("is-tick");
      setTimeout(() => badge.classList.remove("is-tick"), 180);
    }
    state.lastCartCount = cart.length;

    $("flag-summary").textContent = `${flags.length} flag`;
    $("btn-cart-prep").disabled = cart.length === 0;
    $("btn-cart-save").disabled = cart.length === 0;
    $("btn-cart-clear").disabled = cart.length === 0;

    const strip = $("cart-strip");
    strip.innerHTML = "";
    if (!cart.length) {
      strip.append(el("span", { class: "card-meta", text: "Nessuna fotografia raccolta nel giro corrente." }));
    } else {
      for (const it of cart) {
        strip.append(
          el("div", { class: "cart-card" }, [
            el("img", { src: api.previewUrl(it.content_sha256), alt: `Scatto ${it.shot_id}`, loading: "lazy" }),
            el("div", { class: "cart-card-meta" }, [
              el("span", { text: `#${it.shot_id} v.${it.version_num || 1}` }),
              el("button", {
                type: "button",
                class: "btn btn-icon",
                "aria-label": `Rimuovi scatto ${it.shot_id} dal Carrello`,
                text: "×",
                onclick: async () => {
                  state.session = await api.cartRemove(it.shot_id);
                  renderCartDock();
                  syncExploreTileBadges();
                },
              }),
            ]),
            el("div", { class: "cart-card-actions" }, [
              el("button", {
                type: "button",
                class: "btn",
                text: "Incontro",
                onclick: async () => {
                  const enc = it.encounter || {};
                  if (enc.branch_id && state.session.branches.some((b) => b.id === enc.branch_id)) {
                    state.session.active_layer_id = enc.branch_id;
                    await switchView("explore");
                    await loadActiveBranch();
                    state.panX = enc.pan_x || 0;
                    state.panY = enc.pan_y || 0;
                    state.zoom = enc.zoom || 1;
                    renderExploreWall();
                    showToast("Tornato al luogo dell'incontro");
                  }
                },
              }),
            ]),
          ])
        );
      }
    }

    const flagStrip = $("flag-strip");
    flagStrip.innerHTML = "";
    flagStrip.hidden = flags.length === 0;
    for (const f of flags) {
      flagStrip.append(
        el("span", { class: `flag-chip${f.visited ? " is-visited" : ""}` }, [
          el("button", {
            type: "button",
            text: `Flag #${f.shot_id}${f.visited ? " (visitato)" : ""}`,
            onclick: async () => {
              state.session = await api.flagVisit(f.shot_id);
              renderCartDock();
              await openAssociativeLayer({ shot_id: f.shot_id, content_sha256: f.content_sha256 });
            },
          }),
          el("button", {
            type: "button",
            "aria-label": `Rimuovi Flag ${f.shot_id}`,
            text: "×",
            onclick: async () => {
              state.session = await api.flagRemove(f.shot_id);
              renderCartDock();
              syncExploreTileBadges();
            },
          }),
        ])
      );
    }
  }

  async function openSaveCartDialog() {
    const cart = state.session ? state.session.cart || [] : [];
    if (!cart.length) return;
    state.collections = (await api.collections()).collections || [];
    const sel = $("save-col-select");
    sel.innerHTML = "";
    sel.append(el("option", { value: "0", text: "— Crea nuova Raccolta —" }));
    for (const c of state.collections) {
      sel.append(el("option", { value: String(c.id), text: `${c.name} (${c.item_count} foto)` }));
    }
    $("save-col-new").value = "";
    $("save-keep-layout").checked = true;
    const grid = $("save-items-grid");
    grid.innerHTML = "";
    for (const it of cart) {
      grid.append(
        el("label", { class: "check-thumb" }, [
          el("img", { src: api.previewUrl(it.content_sha256), alt: `Scatto ${it.shot_id}` }),
          el("span", {}, [
            el("input", { type: "checkbox", value: String(it.shot_id), checked: true }),
            el("span", { text: ` #${it.shot_id} v.${it.version_num || 1}` }),
          ]),
        ])
      );
    }
    openDialog("dlg-save");
  }

  // --- Raccolte & Preparazione 2D (D196, D205, D225, D257, D277) ---
  async function loadCollectionsView() {
    if (state.cartPrepMode) {
      renderCollectionsView();
      return;
    }
    const host = $("collections-content");
    renderLoading(host, "Caricamento Raccolte...");
    try {
      state.collections = (await api.collections()).collections || [];
      if (state.activeCollection) {
        state.activeCollection = await api.collection(state.activeCollection.id);
      }
      renderCollectionsView();
    } catch (err) {
      renderError(host, err.message, loadCollectionsView);
    }
  }

  function renderCollectionsView() {
    const host = $("collections-content");
    const acts = $("collections-actions");
    host.innerHTML = "";
    acts.innerHTML = "";

    if (state.cartPrepMode) {
      $("collections-title").textContent = "Preparazione — Carrello";
      $("collections-subtitle").textContent = "Tavolo 2D frontale: sposta e ridimensiona le fotografie; lo zoom del piano è indipendente.";
      acts.append(
        el("button", {
          type: "button",
          class: "btn btn-glass",
          text: "Torna alle Raccolte",
          onclick: () => {
            state.cartPrepMode = false;
            loadCollectionsView();
          },
        }),
        el("button", { type: "button", class: "btn btn-primary", text: "Salva dal Carrello", onclick: openSaveCartDialog }),
        el("button", {
          type: "button",
          class: "btn btn-glass",
          text: "Crea Bozza",
          onclick: () => {
            state.draftSource = { type: "cart" };
            openDialog("dlg-draft");
          },
        })
      );
      host.append(
        buildPreparationBoard(
          (state.session ? state.session.cart : []).map((it) => ({
            shot_id: it.shot_id,
            content_sha256: it.content_sha256,
            label: `#${it.shot_id} v.${it.version_num || 1}`,
            pos_x: it.pos_x || 0,
            pos_y: it.pos_y || 0,
            scale: it.scale || 1,
          })),
          async (shotId, layout) => {
            state.session = await api.cartItemLayout(shotId, layout);
          }
        )
      );
      return;
    }

    if (!state.activeCollection) {
      $("collections-title").textContent = "Raccolte";
      $("collections-subtitle").textContent = "Ogni Raccolta fissa la propria versione di ciascuno scatto.";
      acts.append(
        el("button", {
          type: "button",
          class: "btn btn-primary",
          text: "Nuova Raccolta",
          onclick: () => {
            $("new-collection-name").value = "";
            openDialog("dlg-new-collection");
          },
        })
      );
      if (!state.collections.length) {
        host.append(el("div", { class: "empty-state" }, [el("p", { text: "Ancora nessuna Raccolta salvata." })]));
        return;
      }
      const grid = el("div", { class: "group-grid" });
      state.collections.forEach((c, idx) => {
        grid.append(
          el("article", { class: "card stagger-item", style: `animation-delay:${Math.min(idx, 8) * 32}ms` }, [
            el("div", { class: "card-body" }, [
              el("div", { class: "card-title-row" }, [
                el("strong", { text: c.name }),
                c.newer_count > 0 ? el("span", { class: "badge is-warn", text: `${c.newer_count} aggiornamenti` }) : null,
              ]),
              el("div", { class: "card-meta", text: `${c.item_count} foto` }),
              el("div", { class: "card-actions" }, [
                el("button", {
                  type: "button",
                  class: "btn btn-primary",
                  text: "Apri",
                  onclick: async () => {
                    state.activeCollection = await api.collection(c.id);
                    state.collectionsMode = "grid";
                    renderCollectionsView();
                  },
                }),
              ]),
            ]),
          ])
        );
      });
      host.append(grid);
      return;
    }

    const col = state.activeCollection;
    $("collections-title").textContent = col.name;
    $("collections-subtitle").textContent = `${col.item_count} foto · modifiche isolate dalle altre Raccolte e dalle Bozze.`;
    acts.append(
      el("button", {
        type: "button",
        class: "btn btn-glass",
        text: "Tutte le Raccolte",
        onclick: () => {
          state.activeCollection = null;
          loadCollectionsView();
        },
      }),
      el("div", { class: "segmented" }, [
        el("button", {
          type: "button",
          class: "seg-btn",
          "aria-pressed": String(state.collectionsMode === "grid"),
          text: "Griglia",
          onclick: () => {
            state.collectionsMode = "grid";
            renderCollectionsView();
          },
        }),
        el("button", {
          type: "button",
          class: "seg-btn",
          "aria-pressed": String(state.collectionsMode === "prep"),
          text: "Preparazione",
          onclick: () => {
            state.collectionsMode = "prep";
            renderCollectionsView();
          },
        }),
      ]),
      el("button", {
        type: "button",
        class: "btn btn-glass",
        text: "Crea Bozza",
        onclick: () => {
          state.draftSource = { type: "collection", id: col.id };
          openDialog("dlg-draft");
        },
      })
    );

    if (state.collectionsMode === "prep") {
      host.append(
        buildPreparationBoard(
          (col.items || []).map((it) => ({
            shot_id: it.shot_id,
            content_sha256: it.content_sha256,
            label: `#${it.shot_id} v.${it.version_num}`,
            pos_x: it.pos_x,
            pos_y: it.pos_y,
            scale: it.scale,
            isStaging: it.pos_x === -1 && it.pos_y === -1,
          })),
          async (shotId, layout) => {
            await api.updateCollectionLayout(col.id, shotId, layout);
          }
        )
      );
      return;
    }

    const grid = el("div", { class: "photo-grid" });
    (col.items || []).forEach((it, idx) => {
      grid.append(
        el("article", { class: "card stagger-item", style: `animation-delay:${Math.min(idx, 8) * 28}ms` }, [
          el("div", { class: "card-media" }, [el("img", { src: api.previewUrl(it.content_sha256), alt: `Scatto ${it.shot_id}` })]),
          el("div", { class: "card-body" }, [
            el("div", { class: "card-title-row" }, [
              el("strong", { text: `Scatto #${it.shot_id} · v.${it.version_num}` }),
              it.has_newer_version ? el("span", { class: "badge is-warn", text: "Nuova versione" }) : null,
            ]),
            el("div", { class: "card-actions" }, [
              it.has_newer_version
                ? el("button", {
                    type: "button",
                    class: "btn btn-primary",
                    text: "Passa all'ultima",
                    onclick: async () => {
                      state.activeCollection = await api.replaceCollectionVersion(col.id, it.shot_id, it.latest_version_id);
                      renderCollectionsView();
                      showToast("Versione aggiornata nella sola Raccolta corrente");
                    },
                  })
                : null,
              el("button", {
                type: "button",
                class: "btn",
                text: "Rimuovi",
                onclick: async () => {
                  await api.removeCollectionItem(col.id, it.shot_id);
                  state.activeCollection = await api.collection(col.id);
                  renderCollectionsView();
                },
              }),
            ]),
          ]),
        ])
      );
    });
    host.append(grid);
  }

  // --- Tavolo Preparazione 2D frontale (D196, D225, D257) ---
  function buildPreparationBoard(items, onSaveLayout) {
    let boardZoom = 1;
    const shell = el("div", { class: "prep-shell" });
    const wrap = el("div", { class: "prep-canvas-wrap" });
    const canvas = el("div", { class: "prep-canvas" });
    const zoomLabel = el("span", { class: "counter-glass", text: "Piano 100%" });

    const setBoardZoom = (z) => {
      boardZoom = clamp(z, 0.4, 2.2);
      canvas.style.transform = `scale(${boardZoom.toFixed(2)})`;
      zoomLabel.textContent = `Piano ${Math.round(boardZoom * 100)}%`;
    };

    const zoomPill = el("div", { class: "prep-zoom-pill" }, [
      el("button", { type: "button", class: "btn btn-icon", "aria-label": "Riduci piano", text: "-", onclick: () => setBoardZoom(boardZoom * 0.85) }),
      zoomLabel,
      el("button", { type: "button", class: "btn btn-icon", "aria-label": "Aumenta piano", text: "+", onclick: () => setBoardZoom(boardZoom * 1.18) }),
      el("button", { type: "button", class: "btn", text: "Reset", onclick: () => setBoardZoom(1) }),
    ]);

    items.forEach((it, idx) => {
      let px = it.pos_x;
      let py = it.pos_y;
      let sc = it.scale || 1;
      if (px === 0 && py === 0) {
        const col = idx % 4;
        const row = Math.floor(idx / 4);
        px = (col - Math.min(items.length - 1, 3) / 2) * 244;
        py = (row - Math.floor((items.length - 1) / 4) / 2) * 184;
      } else if (it.isStaging) {
        px = -340 + (idx % 3) * 40;
        py = -180 + (idx % 3) * 28;
      }

      const card = el("div", {
        class: `prep-item${it.isStaging ? " is-staging" : ""}`,
        style: `transform: translate(${px}px, ${py}px) translate(-50%, -50%) scale(${sc});`,
      });
      const img = el("img", { src: api.previewUrl(it.content_sha256), alt: it.label, draggable: "false" });
      const bar = el("div", { class: "prep-item-bar" }, [
        el("span", { text: it.isStaging ? `${it.label} (in attesa)` : it.label }),
        el("span", {}, [
          el("button", {
            type: "button",
            class: "btn btn-icon",
            "aria-label": `Riduci ${it.label}`,
            text: "-",
            onclick: (e) => {
              e.stopPropagation();
              sc = clamp(sc * 0.85, 0.45, 2.6);
              apply();
              onSaveLayout(it.shot_id, { pos_x: px, pos_y: py, scale: sc }).catch(() => {});
            },
          }),
          el("button", {
            type: "button",
            class: "btn btn-icon",
            "aria-label": `Ingrandisci ${it.label}`,
            text: "+",
            onclick: (e) => {
              e.stopPropagation();
              sc = clamp(sc * 1.18, 0.45, 2.6);
              apply();
              onSaveLayout(it.shot_id, { pos_x: px, pos_y: py, scale: sc }).catch(() => {});
            },
          }),
        ]),
      ]);
      const apply = () => {
        card.style.transform = `translate(${px.toFixed(1)}px, ${py.toFixed(1)}px) translate(-50%, -50%) scale(${sc.toFixed(2)})`;
      };

      let drag = false;
      let sx = 0, sy = 0, ox = 0, oy = 0;
      card.addEventListener("pointerdown", (e) => {
        if (e.target.closest("button")) return;
        drag = true;
        sx = e.clientX;
        sy = e.clientY;
        ox = px;
        oy = py;
        card.setPointerCapture(e.pointerId);
      });
      card.addEventListener("pointermove", (e) => {
        if (!drag) return;
        px = ox + (e.clientX - sx) / boardZoom;
        py = oy + (e.clientY - sy) / boardZoom;
        apply();
      });
      card.addEventListener("pointerup", () => {
        if (!drag) return;
        drag = false;
        card.classList.remove("is-staging");
        onSaveLayout(it.shot_id, { pos_x: px, pos_y: py, scale: sc }).catch(() => {});
      });

      card.append(img, bar);
      canvas.append(card);
    });

    wrap.append(canvas, zoomPill);
    shell.append(wrap);
    return shell;
  }

  // --- Bozze indipendenti · Sequenza con ventaglio + Preparazione 2D (D197, D226, D260) ---
  async function loadDraftsView() {
    const host = $("drafts-content");
    renderLoading(host, "Caricamento Bozze...");
    try {
      state.drafts = (await api.drafts()).drafts || [];
      if (state.activeDraft) {
        state.activeDraft = await api.draft(state.activeDraft.id);
      }
      renderDraftsView();
    } catch (err) {
      renderError(host, err.message, loadDraftsView);
    }
  }

  function renderDraftsView() {
    const host = $("drafts-content");
    const acts = $("drafts-actions");
    host.innerHTML = "";
    acts.innerHTML = "";

    if (!state.activeDraft) {
      $("drafts-title").textContent = "Bozze di Progetto";
      if (!state.drafts.length) {
        host.append(el("div", { class: "empty-state" }, [el("p", { text: "Nessuna bozza creata. Puoi generarne una dal Carrello o da una Raccolta." })]));
        return;
      }
      const grid = el("div", { class: "group-grid" });
      state.drafts.forEach((d, idx) => {
        grid.append(
          el("article", { class: "card stagger-item", style: `animation-delay:${Math.min(idx, 8) * 32}ms` }, [
            el("div", { class: "card-body" }, [
              el("strong", { text: d.name }),
              el("div", { class: "card-meta", text: `${d.item_count} foto · ${d.keep_layout ? "con layout" : "griglia pulita"}` }),
              el("div", { class: "card-actions" }, [
                el("button", {
                  type: "button",
                  class: "btn btn-primary",
                  text: "Apri bozza",
                  onclick: async () => {
                    state.activeDraft = await api.draft(d.id);
                    state.draftFocusIdx = 0;
                    state.draftMode = "sequence";
                    renderDraftsView();
                  },
                }),
              ]),
            ]),
          ])
        );
      });
      host.append(grid);
      return;
    }

    const d = state.activeDraft;
    $("drafts-title").textContent = d.name;
    acts.append(
      el("button", {
        type: "button",
        class: "btn btn-glass",
        text: "Tutte le Bozze",
        onclick: () => {
          state.activeDraft = null;
          loadDraftsView();
        },
      }),
      el("div", { class: "segmented" }, [
        el("button", {
          type: "button",
          class: "seg-btn",
          "aria-pressed": String(state.draftMode === "sequence"),
          text: "Sequenza",
          onclick: () => {
            state.draftMode = "sequence";
            renderDraftsView();
          },
        }),
        el("button", {
          type: "button",
          class: "seg-btn",
          "aria-pressed": String(state.draftMode === "prep"),
          text: "Preparazione",
          onclick: () => {
            state.draftMode = "prep";
            renderDraftsView();
          },
        }),
      ])
    );

    if (state.draftMode === "prep") {
      host.append(
        buildPreparationBoard(
          (d.items || []).map((it) => ({
            shot_id: it.shot_id,
            content_sha256: it.content_sha256,
            label: `#${it.shot_id}`,
            pos_x: it.pos_x,
            pos_y: it.pos_y,
            scale: it.scale,
          })),
          async (shotId, layout) => {
            await api.updateDraftLayout(d.id, shotId, layout);
          }
        )
      );
      return;
    }

    const items = d.items || [];
    if (!items.length) {
      host.append(el("div", { class: "empty-state" }, [el("p", { text: "Questa bozza non contiene fotografie." })]));
      return;
    }
    state.draftFocusIdx = clamp(state.draftFocusIdx, 0, items.length - 1);
    const active = items[state.draftFocusIdx];

    const frame = el("div", { class: "seq-frame", id: "seq-frame" }, [
      el("img", { src: api.previewUrl(active.content_sha256), alt: `Scatto ${active.shot_id}` }),
    ]);

    const mainRow = el("div", { class: "seq-main-row" }, [
      el("button", {
        type: "button",
        class: "btn btn-circle",
        "aria-label": "Foto precedente",
        disabled: state.draftFocusIdx <= 0,
        onclick: () => setDraftSeqIndex(state.draftFocusIdx - 1),
      }, [svgIcon(["M15 18l-6-6 6-6"])]),
      frame,
      el("button", {
        type: "button",
        class: "btn btn-circle",
        "aria-label": "Foto successiva",
        disabled: state.draftFocusIdx >= items.length - 1,
        onclick: () => setDraftSeqIndex(state.draftFocusIdx + 1),
      }, [svgIcon(["M9 18l6-6-6-6"])]),
    ]);

    const fan = el("div", { class: "seq-fan" });
    const start = Math.max(0, state.draftFocusIdx - 2);
    const end = Math.min(items.length, start + 5);
    for (let i = start; i < end; i++) {
      const it = items[i];
      const delta = i - state.draftFocusIdx;
      const deg = delta * 5;
      const yShift = Math.abs(delta) * 4;
      fan.append(
        el("button", {
          type: "button",
          class: `seq-thumb${i === state.draftFocusIdx ? " is-active" : ""}`,
          style: `transform: translateY(${yShift}px) rotate(${deg}deg);`,
          "aria-label": `Vai a scatto ${it.shot_id}`,
          onclick: () => setDraftSeqIndex(i),
        }, [el("img", { src: api.previewUrl(it.content_sha256), alt: `Miniatura scatto ${it.shot_id}` })])
      );
    }

    const counter = el("span", {
      class: "counter-glass",
      text: `${pad2(state.draftFocusIdx + 1)} / ${pad2(items.length)}`,
    });

    host.append(el("div", { class: "seq-stage" }, [mainRow, fan, counter]));
  }

  function setDraftSeqIndex(nextIdx) {
    if (!state.activeDraft || !state.activeDraft.items) return;
    const clamped = clamp(nextIdx, 0, state.activeDraft.items.length - 1);
    if (clamped === state.draftFocusIdx) return;
    const fr = $("seq-frame");
    if (fr && !reducedMotion) fr.classList.add("is-swapping");
    state.draftFocusIdx = clamped;
    setTimeout(() => renderDraftsView(), reducedMotion ? 0 : 120);
  }

  // --- Dialoghi informativi, conflitti D277 e recovery D267 ---
  async function showVersionsDialog(shotId) {
    const res = await api.shotVersions(shotId);
    $("dlg-info-title").textContent = `Versioni — Scatto #${shotId}`;
    const body = $("dlg-info-body");
    body.innerHTML = "";
    const list = el("div", { class: "list-stack" });
    (res.versions || []).forEach((v, idx) => {
      const role = v.role === "original_raw" ? "RAW originale" : v.role === "original_scan" ? "Scansione originale" : `Sviluppo v.${v.version_num}${v.is_latest ? " (ultima)" : ""}`;
      list.append(
        el("div", { class: "list-row stagger-item", style: `animation-delay:${Math.min(idx, 8) * 32}ms` }, [
          el("span", { text: role }),
          el("span", { class: "card-meta", text: v.rel_path || v.content_sha256.slice(0, 12) }),
        ])
      );
    });
    body.append(list);
    openDialog("dlg-info");
  }

  async function showBiographyDialog(shotId) {
    const bio = await api.shotBiography(shotId);
    $("dlg-info-title").textContent = `Biografia — Scatto #${shotId}`;
    const body = $("dlg-info-body");
    body.innerHTML = "";
    body.append(el("div", { class: "card-meta", text: `Origine: ${bio.shot.origin_label || bio.shot.origin_kind} · Versioni: ${bio.versions.length}` }));
    const list = el("div", { class: "list-stack" });
    let idx = 0;
    const addRow = (node) => {
      node.classList.add("stagger-item");
      node.style.animationDelay = `${Math.min(idx++, 8) * 32}ms`;
      list.append(node);
    };
    for (const c of bio.collections || []) {
      addRow(el("div", { class: "list-row" }, [
        el("span", { text: `Raccolta: ${c.collection_name}` }),
        el("span", { class: `badge${c.has_newer_version ? " is-warn" : ""}`, text: `v.${c.version_num}${c.has_newer_version ? " · nuova disponibile" : ""}` }),
      ]));
    }
    for (const d of bio.drafts || []) {
      addRow(el("div", { class: "list-row" }, [el("span", { text: `Bozza: ${d.draft_name}` })]));
    }
    for (const n of bio.notes || []) {
      addRow(el("div", { class: "list-row" }, [
        el("span", { text: `${n.field}: ${n.value}` }),
        el("span", { class: "badge", text: n.certainty === "user_override" ? "Correzione" : "Incerto" }),
      ]));
    }
    body.append(list);
    openDialog("dlg-info");
  }

  function showAddNoteDialog(shotId) {
    $("dlg-info-title").textContent = `Appunto — Scatto #${shotId}`;
    const body = $("dlg-info-body");
    body.innerHTML = "";
    const form = el("form", { class: "list-stack" });
    const fieldIn = el("input", { class: "text-input", type: "text", placeholder: "Campo (es. place, year, note)", value: "note" });
    const valIn = el("input", { class: "text-input", type: "text", placeholder: "Testo o ricordo incerto", required: true });
    const certSel = el("select", { class: "text-input" }, [
      el("option", { value: "uncertain", text: "Ricordo incerto (mantiene il dubbio)" }),
      el("option", { value: "user_override", text: "Correzione personale (protetta)" }),
    ]);
    form.append(
      el("label", { class: "field-label" }, [el("span", { text: "Campo" }), fieldIn]),
      el("label", { class: "field-label" }, [el("span", { text: "Valore" }), valIn]),
      el("label", { class: "field-label" }, [el("span", { text: "Tipo" }), certSel]),
      el("button", { type: "submit", class: "btn btn-primary", text: "Salva appunto" })
    );
    form.addEventListener("submit", async (e) => {
      e.preventDefault();
      await api.addShotNote(shotId, { field: fieldIn.value, value: valIn.value, certainty: certSel.value });
      closeDialog("dlg-info");
      if (state.archiveActive) await openArchiveGroup(state.archiveActive.kind, state.archiveActive.label);
      showToast("Appunto salvato");
    });
    body.append(form);
    openDialog("dlg-info");
  }

  function showConflictDialog(payload, conflicts) {
    state.pendingConflict = { payload, conflicts };
    const host = $("conflict-list");
    host.innerHTML = "";
    for (const c of conflicts) {
      host.append(
        el("div", { class: "conflict-card" }, [
          el("strong", { text: `Scatto #${c.shot_id}` }),
          el("div", { class: "conflict-thumbs" }, [
            el("figure", {}, [
              el("img", { src: api.previewUrl(c.existing_sha256), alt: `Versione attuale v.${c.existing_version_num}` }),
              el("figcaption", { text: `In Raccolta: v.${c.existing_version_num}` }),
            ]),
            el("figure", {}, [
              el("img", { src: api.previewUrl(c.candidate_sha256), alt: `Versione candidata v.${c.candidate_ver_num}` }),
              el("figcaption", { text: `Dal Carrello: v.${c.candidate_ver_num}` }),
            ]),
          ]),
          el("div", { class: "radio-row" }, [
            el("label", {}, [
              el("input", { type: "radio", name: `res-${c.shot_id}`, value: "keep", checked: true }),
              el("span", { text: ` Mantieni v.${c.existing_version_num}` }),
            ]),
            el("label", {}, [
              el("input", { type: "radio", name: `res-${c.shot_id}`, value: "replace" }),
              el("span", { text: ` Sostituisci con v.${c.candidate_ver_num}` }),
            ]),
          ]),
        ])
      );
    }
    openDialog("dlg-conflict");
  }

  function showRecoveryDialog(rec) {
    const body = $("dlg-recovery-body");
    body.innerHTML = "";
    const cartCount = rec.session && rec.session.cart ? rec.session.cart.length : 0;
    const flagCount = rec.session && rec.session.flags ? rec.session.flags.length : 0;
    const brCount = rec.session && rec.session.branches ? rec.session.branches.length : 0;
    body.append(
      el("p", { class: "panel-subtitle", text: "La sessione precedente è terminata in modo imprevisto. Vuoi recuperare l'intero stato di lavoro?" }),
      el("div", { class: "list-row" }, [el("span", { text: "Carrello" }), el("span", { class: "badge", text: `${cartCount} foto` })]),
      el("div", { class: "list-row" }, [el("span", { text: "Flag" }), el("span", { class: "badge", text: `${flagCount}` })]),
      el("div", { class: "list-row" }, [el("span", { text: "Rami aperti" }), el("span", { class: "badge", text: `${brCount}` })])
    );
    if (rec.pending_save) {
      body.append(el("div", { class: "badge is-warn", text: "Salvataggio interrotto prima della conferma: verifica la Raccolta." }));
    }
    openDialog("dlg-recovery");
  }

  function bindForms() {
    $("form-new-collection").addEventListener("submit", (e) => {
      e.preventDefault();
      const name = $("new-collection-name").value.trim();
      if (!name) return;
      const submitBtn = e.currentTarget.querySelector('button[type="submit"]');
      withBusy(submitBtn, "Creazione...", async () => {
        try {
          await api.createCollection(name);
          closeDialog("dlg-new-collection");
          await loadCollectionsView();
          showToast("Raccolta creata");
        } catch (err) {
          showToast(err.message);
        }
      });
    });

    $("form-save-cart").addEventListener("submit", (e) => {
      e.preventDefault();
      const colId = Number($("save-col-select").value) || 0;
      const newName = $("save-col-new").value.trim();
      const keepLayout = $("save-keep-layout").checked;
      const selected = Array.from($("save-items-grid").querySelectorAll("input:checked")).map((i) => Number(i.value));
      if (!selected.length) {
        showToast("Seleziona almeno una fotografia");
        return;
      }
      const payload = {
        collection_id: colId,
        new_collection_name: colId === 0 ? newName : "",
        selected_shot_ids: selected,
        preserve_layout: colId === 0 && keepLayout,
      };
      const submitBtn = e.currentTarget.querySelector('button[type="submit"]');
      withBusy(submitBtn, "Salvataggio...", async () => {
        try {
          const res = await api.cartSave(payload);
          state.session = res.state;
          closeDialog("dlg-save");
          renderCartDock();
          syncExploreTileBadges();
          showToast("Salvataggio riuscito: Carrello svuotato");
        } catch (err) {
          if (err.status === 409 && err.code === "version_conflict") {
            closeDialog("dlg-save");
            showConflictDialog(payload, err.body.conflicts || []);
          } else {
            showToast(err.message);
          }
        }
      });
    });

    $("form-conflict").addEventListener("submit", (e) => {
      e.preventDefault();
      if (!state.pendingConflict) return;
      const resolutions = {};
      for (const c of state.pendingConflict.conflicts) {
        const chosen = document.querySelector(`input[name="res-${c.shot_id}"]:checked`);
        resolutions[c.shot_id] = chosen ? chosen.value : "keep";
      }
      const submitBtn = e.currentTarget.querySelector('button[type="submit"]');
      withBusy(submitBtn, "Applicazione...", async () => {
        try {
          const res = await api.cartSave({ ...state.pendingConflict.payload, resolutions });
          state.session = res.state;
          state.pendingConflict = null;
          closeDialog("dlg-conflict");
          renderCartDock();
          syncExploreTileBadges();
          showToast("Scelta applicata e Carrello svuotato");
        } catch (err) {
          showToast(err.message);
        }
      });
    });

    $("form-compass").addEventListener("submit", async (e) => {
      e.preventDefault();
      const br = currentBranch();
      if (!br) return;
      const compass = {
        north: $("cmp-north").value.trim() || "Affinità visiva",
        south: $("cmp-south").value.trim() || "Contrasto visivo",
        west: $("cmp-west").value.trim() || "Affinità concettuale",
        east: $("cmp-east").value.trim() || "Contrasto concettuale",
      };
      br.compass = compass;
      if ($("cmp-global").checked) state.session.default_compass = { ...compass };
      state.planeCache.delete(br.id);
      closeDialog("dlg-compass");
      await loadActiveBranch();
      scheduleNavPersist();
    });

    $("form-draft").addEventListener("submit", (e) => {
      e.preventDefault();
      const name = $("draft-name-input").value.trim();
      const keep = $("draft-keep-layout").checked;
      if (!name || !state.draftSource) return;
      const payload = { name, keep_layout: keep };
      if (state.draftSource.type === "collection") {
        payload.source_collection_id = state.draftSource.id;
      } else {
        payload.items = (state.session.cart || []).map((it) => ({
          shot_id: it.shot_id,
          version_id: it.version_id,
          content_sha256: it.content_sha256,
          pos_x: it.pos_x || 0,
          pos_y: it.pos_y || 0,
          scale: it.scale || 1,
        }));
      }
      const submitBtn = e.currentTarget.querySelector('button[type="submit"]');
      withBusy(submitBtn, "Creazione...", async () => {
        try {
          const draft = await api.createDraft(payload);
          state.activeDraft = draft;
          state.draftMode = "sequence";
          state.draftFocusIdx = 0;
          closeDialog("dlg-draft");
          await switchView("drafts");
          showToast("Bozza indipendente creata");
        } catch (err) {
          showToast(err.message);
        }
      });
    });

    $("btn-recovery-restore").addEventListener("click", (e) => {
      withBusy(e.currentTarget, "Ripristino...", async () => {
        try {
          const res = await api.recoveryRestore();
          state.session = res.state;
          state.planeCache.clear();
          closeDialog("dlg-recovery");
          renderCartDock();
          await loadActiveBranch();
          showToast("Sessione ripristinata");
        } catch (err) {
          showToast(err.message);
        }
      });
    });

    $("btn-recovery-dismiss").addEventListener("click", (e) => {
      withBusy(e.currentTarget, null, async () => {
        try {
          await api.recoveryDismiss();
          closeDialog("dlg-recovery");
          showToast("Stato precedente scartato");
        } catch (err) {
          showToast(err.message);
        }
      });
    });
  }

  function bindKeyboard() {
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && state.eadOpened > 0) {
        e.preventDefault();
        closeEAD(false);
        return;
      }
      if (e.target.closest("input, textarea, select, dialog[open]")) return;
      if (state.view === "archive" && state.archiveActive && state.archiveMode === "ribbon") {
        if (e.key === "ArrowLeft") setArchiveRibbonIndex(state.archiveFocusIdx - 1);
        else if (e.key === "ArrowRight") setArchiveRibbonIndex(state.archiveFocusIdx + 1);
      } else if (state.view === "drafts" && state.activeDraft && state.draftMode === "sequence") {
        if (e.key === "ArrowLeft") setDraftSeqIndex(state.draftFocusIdx - 1);
        else if (e.key === "ArrowRight") setDraftSeqIndex(state.draftFocusIdx + 1);
      }
    });
  }

  init();
})();
