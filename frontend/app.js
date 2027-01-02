/* Archivista — Interfaccia navigabile Tappa B (D270–D280) */
(() => {
  const api = window.ArchivistaAPI;
  const $ = (id) => document.getElementById(id);
  const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;

  const state = {
    view: "explore",
    diskOnline: true,
    session: null,
    planeCache: new Map(), // branchId -> PlaneResponse | LayerResponse
    activeLayer: null,     // { id, kind, anchor_shot_id, compass, world_width, world_height, tiles }
    tileEls: [],           // active DOM tile entries for EAD
    panX: 0,
    panY: 0,
    zoom: 1,
    dragging: false,
    dragMoved: false,
    dragStartX: 0,
    dragStartY: 0,
    panStartX: 0,
    panStartY: 0,
    // EAD state (D274: hero MUST remain 0° frontal always)
    eadFocus: null,        // tile data
    eadOpened: 0,
    eadWant: 0,
    eadRaf: 0,
    ctxTile: null,
    // Archive state
    archiveGroups: [],
    archiveActive: null,   // { kind, label, shots }
    // Search state
    searchCriteria: [],
    searchProposal: null,
    searchResults: null,
    // Collections & Drafts
    collections: [],
    activeCollection: null,
    collectionsMode: "grid", // "grid" | "prep"
    drafts: [],
    activeDraft: null,
    cartPrepMode: false,
    pendingConflict: null,
    draftSource: null, // { type: "collection" | "cart", id?: number }
  };

  const F_PERSPECTIVE = 1570;
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const lerp = (a, b, t) => a + (b - a) * t;
  const smooth = (t) => {
    const c = clamp(t, 0, 1);
    return c * c * (3 - 2 * c);
  };

  let toastTimer = 0;
  function showToast(msg) {
    const el = $("toast");
    el.textContent = msg;
    el.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      el.hidden = true;
    }, 3200);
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
    if (!dlg) return;
    if (!dlg.open) dlg.showModal();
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

  // --- Bootstrap ---
  async function init() {
    setupDialogs();
    bindTopNav();
    bindExploreInteractions();
    bindCartDock();
    bindContextMenu();
    bindSearch();
    bindForms();
    bindKeyboard();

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

      if (rec && rec.has_recovery) {
        showRecoveryDialog(rec);
      }

      await loadActiveBranch();
      subscribeSSE();
      window.__archivistaReady = true;
    } catch (err) {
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
    const banner = $("offline-banner");
    banner.hidden = state.diskOnline;
    const pill = $("status-pill");
    pill.classList.toggle("is-offline", !state.diskOnline);
    const rescan = $("btn-rescan");
    if (rescan) rescan.disabled = !state.diskOnline;
  }

  function updateStatusPill(count) {
    const pill = $("status-pill");
    if (!state.diskOnline) {
      pill.textContent = "Offline · anteprime";
      return;
    }
    if (state.eadOpened > 0.5 && state.eadFocus) {
      pill.textContent = state.eadFocus.file_name || `Scatto ${state.eadFocus.shot_id}`;
      return;
    }
    const n = count !== undefined ? count : state.activeLayer ? state.activeLayer.tiles.length : 0;
    pill.textContent = `${n} fotografie`;
  }

  // --- Navigation ---
  function bindTopNav() {
    document.querySelectorAll(".nav-tab").forEach((btn) => {
      btn.addEventListener("click", () => switchView(btn.getAttribute("data-view")));
    });

    $("btn-new-tour").addEventListener("click", () => {
      if (state.session && (state.session.cart.length > 0 || state.session.flags.length > 0 || state.session.branches.length > 1)) {
        openDialog("dlg-new-tour");
      } else {
        confirmNewTour();
      }
    });

    $("btn-confirm-new-tour").addEventListener("click", async () => {
      closeDialog("dlg-new-tour");
      await confirmNewTour();
    });

    $("btn-back-origin").addEventListener("click", returnToOrigin);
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
      const scroll = $("view-archive").querySelector(".view-scroll");
      if (scroll && snap.scroll_top) scroll.scrollTop = snap.scroll_top;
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
    updateBackOriginButton();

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
      if (br.kind === "associative" && br.anchor_shot_id) {
        data = await api.exploreLayer(br.anchor_shot_id, br.compass || {});
      } else {
        data = await api.explorePlane(state.session.seed);
      }
      state.planeCache.set(br.id, data);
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
      const chip = el("button", {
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
      });
      bar.append(chip);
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
    if (!isAssoc) {
      $("explore-stage").classList.remove("show-compass");
    }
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
      const scroll = $("view-archive").querySelector(".view-scroll");
      state.session.explore_return = {
        origin_kind: state.archiveActive ? state.archiveActive.kind : "",
        origin_label: state.archiveActive ? state.archiveActive.label : "",
        shot_id: tile.shot_id,
        scroll_top: scroll ? scroll.scrollTop : 0,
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
        const wx = tile.x + ox;
        const wy = tile.y + oy;
        const sx = cx + (wx + state.panX) * z;
        const sy = cy + (wy + state.panY) * z;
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

    // D279: hover/focus quick-collect + flag buttons on the top-right corner.
    const collectBtn = el(
      "button",
      {
        type: "button",
        class: `tile-act-btn${collected ? " is-active" : ""}`,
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
      entry.node.classList.toggle("is-collected", col);
      entry.node.classList.toggle("is-flagged", flg);
      entry.collectBtn.classList.toggle("is-active", col);
      entry.flagBtn.classList.toggle("is-active", flg);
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

  // --- Animazione EAD (460ms open / 320ms close, foto attiva SEMPRE 0° D274) ---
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
      // Background tiles ONLY tilt gently in perspective (D274).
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

      // D274 INVARIANT: NEVER rotate or skew #hero (always 0 deg frontal).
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

    // Keep contextmenu anchored on #explore-stage too so right-click works even on nested elements.
    stage.addEventListener("contextmenu", (e) => {
      const tileNode = e.target.closest(".tile[data-shot-id]");
      if (!tileNode || !state.activeLayer) return;
      e.preventDefault();
      const shotId = Number(tileNode.getAttribute("data-shot-id"));
      const tile = state.activeLayer.tiles.find((t) => t.shot_id === shotId);
      if (tile) openContextMenu(e.clientX, e.clientY, tile);
    });

    // Pan by dragging empty space or photos (threshold distinguishes click from drag).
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
      // Compass edge reveal (D190): only on associative layers, never on random root plane.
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

    window.addEventListener("resize", () => {
      if (state.view === "explore") renderExploreWall();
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
    const clampedX = clamp(x, 8, window.innerWidth - 236);
    const clampedY = clamp(y, 8, window.innerHeight - 256);
    menu.style.left = `${clampedX}px`;
    menu.style.top = `${clampedY}px`;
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

  // --- Archivio (D191, D206, D207, D210) ---
  async function loadArchiveGroups() {
    const content = $("archive-content");
    content.innerHTML = "";
    $("btn-archive-back-groups").hidden = true;
    state.archiveActive = null;
    try {
      const res = await api.archiveGroups();
      state.archiveGroups = res.groups || [];
      if (!state.archiveGroups.length) {
        content.append(
          el("div", { class: "empty-state" }, [
            el("p", { text: "Nessun Rullino o Raccolta di origine nel catalogo." }),
          ])
        );
        return;
      }
      const grid = el("div", { class: "group-grid" });
      for (const g of state.archiveGroups) {
        const kindLabel = g.origin_kind === "roll" ? "Rullino" : g.origin_kind === "origin_collection" ? "Origine digitale" : "Origine da definire";
        grid.append(
          el("article", { class: "card" }, [
            el("div", { class: "card-media" }, [
              g.cover_sha256
                ? el("img", { src: api.previewUrl(g.cover_sha256), alt: g.origin_label || kindLabel, loading: "lazy" })
                : null,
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
          ])
        );
      }
      content.append(grid);
    } catch (err) {
      content.append(el("div", { class: "empty-state" }, [el("p", { text: err.message })]));
    }
  }

  async function openArchiveGroup(kind, label) {
    const content = $("archive-content");
    content.innerHTML = "";
    $("btn-archive-back-groups").hidden = false;
    try {
      const res = await api.archiveGroup(kind, label);
      state.archiveActive = { kind, label, shots: res.shots || [] };
      const grid = el("div", { class: "photo-grid" });
      for (const s of state.archiveActive.shots) {
        const latestDev = s.versions.find((v) => v.role === "developed" && v.is_latest);
        const noteText = s.notes.map((n) => `${n.field}: ${n.value}${n.certainty === "uncertain" ? " (?)" : ""}`).join(" · ");
        grid.append(
          el("article", { class: "card" }, [
            el("div", { class: "card-media" }, [
              el("img", { src: api.previewUrl(s.preview_sha256), alt: `Scatto ${s.shot_id}`, loading: "lazy" }),
            ]),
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
                      onclick: () =>
                        openAssociativeLayer(
                          {
                            shot_id: s.shot_id,
                            version_id: latestDev.id,
                            version_num: latestDev.version_num,
                            content_sha256: latestDev.content_sha256,
                            file_name: `Scatto ${s.shot_id}`,
                          },
                          true
                        ),
                    })
                  : null,
                el("button", {
                  type: "button",
                  class: "btn",
                  text: "Versioni",
                  onclick: () => showVersionsDialog(s.shot_id),
                }),
                el("button", {
                  type: "button",
                  class: "btn",
                  text: "Appunto",
                  onclick: () => showAddNoteDialog(s.shot_id),
                }),
              ]),
            ]),
          ])
        );
      }
      content.append(grid);
    } catch (err) {
      content.append(el("div", { class: "empty-state" }, [el("p", { text: err.message })]));
    }
  }

  $("btn-archive-back-groups").addEventListener("click", loadArchiveGroups);
  $("btn-rescan").addEventListener("click", async () => {
    try {
      const rep = await api.scan();
      showToast(`Scansione completata: ${rep.presences} file, ${rep.shots_created} nuovi scatti`);
    } catch (err) {
      showToast(err.message);
    }
  });

  // --- Ricerca (D211-D213, D235, D244) ---
  function bindSearch() {
    $("search-form").addEventListener("submit", async (e) => {
      e.preventDefault();
      const phrase = $("search-input").value.trim();
      if (!phrase) return;
      try {
        const tr = await api.searchTranslate(phrase);
        state.searchProposal = tr;
        renderSearchProposal();
      } catch (err) {
        showToast(err.message);
      }
    });
    $("btn-search-run").addEventListener("click", runSearch);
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
      chips.append(el("span", { class: "badge", text: `${c.field}: ${c.value} (Vincolo)` }));
    }
    card.append(chips);
    if (tr.unmatched_terms && tr.unmatched_terms.length) {
      for (const u of tr.unmatched_terms) {
        const row = el("div", { class: "card-meta" }, [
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
        ]);
        card.append(row);
      }
    }
    card.append(
      el("div", { class: "card-actions" }, [
        el("button", {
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
        }),
        el("button", {
          type: "button",
          class: "btn",
          text: "Annulla",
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
    host.innerHTML = "";
    try {
      const res = await api.search(state.searchCriteria);
      state.searchResults = res;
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
      for (const r of res.results) {
        grid.append(
          el("article", { class: "card" }, [
            el("div", { class: "card-media" }, [
              el("img", { src: api.previewUrl(r.content_sha256), alt: `Scatto ${r.shot_id}`, loading: "lazy" }),
            ]),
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
                  onclick: () =>
                    openAssociativeLayer({ shot_id: r.shot_id, version_id: r.version_id, content_sha256: r.content_sha256 }),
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
      }
      host.append(grid);
    } catch (err) {
      host.append(el("div", { class: "empty-state" }, [el("p", { text: err.message })]));
    }
  }

  // --- Carrello dock + Flag (D194, D195, D214, D223, D245) ---
  function bindCartDock() {
    $("btn-cart-toggle").addEventListener("click", () => {
      const body = $("cart-dock-body");
      const open = body.hidden;
      body.hidden = !open;
      $("btn-cart-toggle").setAttribute("aria-expanded", String(open));
    });
    $("btn-cart-clear").addEventListener("click", async () => {
      state.session = await api.cartClear();
      renderCartDock();
      syncExploreTileBadges();
      showToast("Carrello svuotato");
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
    $("cart-count").textContent = String(cart.length);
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

  // --- Raccolte & Preparazione (D196, D205, D225, D257, D277) ---
  async function loadCollectionsView() {
    if (state.cartPrepMode) {
      renderCollectionsView();
      return;
    }
    try {
      state.collections = (await api.collections()).collections || [];
      if (state.activeCollection) {
        state.activeCollection = await api.collection(state.activeCollection.id);
      }
      renderCollectionsView();
    } catch (err) {
      showToast(err.message);
    }
  }

  function renderCollectionsView() {
    const host = $("collections-content");
    const acts = $("collections-actions");
    host.innerHTML = "";
    acts.innerHTML = "";

    if (state.cartPrepMode) {
      $("collections-title").textContent = "Preparazione — Carrello";
      $("collections-subtitle").textContent = "Sposta e ridimensiona le fotografie liberamente; lo zoom del piano è indipendente.";
      acts.append(
        el("button", {
          type: "button",
          class: "btn",
          text: "Torna alle Raccolte",
          onclick: () => {
            state.cartPrepMode = false;
            loadCollectionsView();
          },
        }),
        el("button", {
          type: "button",
          class: "btn btn-primary",
          text: "Salva dal Carrello",
          onclick: openSaveCartDialog,
        }),
        el("button", {
          type: "button",
          class: "btn",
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
          onclick: async () => {
            const name = prompt("Nome della nuova Raccolta:");
            if (!name) return;
            try {
              await api.createCollection(name);
              await loadCollectionsView();
            } catch (err) {
              showToast(err.message);
            }
          },
        })
      );
      if (!state.collections.length) {
        host.append(el("div", { class: "empty-state" }, [el("p", { text: "Ancora nessuna Raccolta salvata." })]));
        return;
      }
      const grid = el("div", { class: "group-grid" });
      for (const c of state.collections) {
        grid.append(
          el("article", { class: "card" }, [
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
      }
      host.append(grid);
      return;
    }

    const col = state.activeCollection;
    $("collections-title").textContent = col.name;
    $("collections-subtitle").textContent = `${col.item_count} foto · modifiche isolate dalle altre Raccolte e dalle Bozze.`;
    acts.append(
      el("button", {
        type: "button",
        class: "btn",
        text: "Tutte le Raccolte",
        onclick: () => {
          state.activeCollection = null;
          loadCollectionsView();
        },
      }),
      el("button", {
        type: "button",
        class: `btn${state.collectionsMode === "grid" ? " btn-primary" : ""}`,
        text: "Griglia",
        onclick: () => {
          state.collectionsMode = "grid";
          renderCollectionsView();
        },
      }),
      el("button", {
        type: "button",
        class: `btn${state.collectionsMode === "prep" ? " btn-primary" : ""}`,
        text: "Preparazione",
        onclick: () => {
          state.collectionsMode = "prep";
          renderCollectionsView();
        },
      }),
      el("button", {
        type: "button",
        class: "btn",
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
    for (const it of col.items || []) {
      grid.append(
        el("article", { class: "card" }, [
          el("div", { class: "card-media" }, [
            el("img", { src: api.previewUrl(it.content_sha256), alt: `Scatto ${it.shot_id}` }),
          ]),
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
    }
    host.append(grid);
  }

  // --- Preparazione (D196, D225, D257): zoom del piano indipendente dalle singole foto ---
  function buildPreparationBoard(items, onSaveLayout) {
    let boardZoom = 1;
    const shell = el("div", { class: "prep-shell" });
    const toolbar = el("div", { class: "prep-toolbar" });
    const zoomLabel = el("span", { class: "badge", text: "Piano 100%" });
    const wrap = el("div", { class: "prep-canvas-wrap" });
    const canvas = el("div", { class: "prep-canvas" });

    const setBoardZoom = (z) => {
      boardZoom = clamp(z, 0.4, 2.2);
      canvas.style.transform = `scale(${boardZoom.toFixed(2)})`;
      zoomLabel.textContent = `Piano ${Math.round(boardZoom * 100)}%`;
    };
    toolbar.append(
      el("button", { type: "button", class: "btn", text: "Zoom -", onclick: () => setBoardZoom(boardZoom * 0.85) }),
      zoomLabel,
      el("button", { type: "button", class: "btn", text: "Zoom +", onclick: () => setBoardZoom(boardZoom * 1.18) }),
      el("button", { type: "button", class: "btn", text: "Reset piano", onclick: () => setBoardZoom(1) })
    );

    items.forEach((it, idx) => {
      let px = it.pos_x;
      let py = it.pos_y;
      let sc = it.scale || 1;
      if (px === 0 && py === 0) {
        const col = idx % 4;
        const row = Math.floor(idx / 4);
        px = (col - 1.5) * 240;
        py = (row - 0.5) * 180;
      } else if (it.isStaging) {
        px = -360 + (idx % 3) * 40;
        py = -200 + (idx % 3) * 28;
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

    wrap.append(canvas);
    shell.append(toolbar, wrap);
    return shell;
  }

  // --- Bozze indipendenti (D197, D226, D260) ---
  async function loadDraftsView() {
    state.drafts = (await api.drafts()).drafts || [];
    if (state.activeDraft) {
      state.activeDraft = await api.draft(state.activeDraft.id);
    }
    renderDraftsView();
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
      for (const d of state.drafts) {
        grid.append(
          el("article", { class: "card" }, [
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
                    renderDraftsView();
                  },
                }),
              ]),
            ]),
          ])
        );
      }
      host.append(grid);
      return;
    }

    const d = state.activeDraft;
    $("drafts-title").textContent = d.name;
    acts.append(
      el("button", {
        type: "button",
        class: "btn",
        text: "Tutte le Bozze",
        onclick: () => {
          state.activeDraft = null;
          loadDraftsView();
        },
      })
    );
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
  }

  // --- Dialoghi informativi, conflitti D277 e recovery D267 ---
  async function showVersionsDialog(shotId) {
    const res = await api.shotVersions(shotId);
    $("dlg-info-title").textContent = `Versioni — Scatto #${shotId}`;
    const body = $("dlg-info-body");
    body.innerHTML = "";
    const list = el("div", { class: "list-stack" });
    for (const v of res.versions || []) {
      const role = v.role === "original_raw" ? "RAW originale" : v.role === "original_scan" ? "Scansione originale" : `Sviluppo v.${v.version_num}${v.is_latest ? " (ultima)" : ""}`;
      list.append(
        el("div", { class: "list-row" }, [
          el("span", { text: role }),
          el("span", { class: "card-meta", text: v.rel_path || v.content_sha256.slice(0, 12) }),
        ])
      );
    }
    body.append(list);
    openDialog("dlg-info");
  }

  async function showBiographyDialog(shotId) {
    const bio = await api.shotBiography(shotId);
    $("dlg-info-title").textContent = `Biografia — Scatto #${shotId}`;
    const body = $("dlg-info-body");
    body.innerHTML = "";
    body.append(
      el("div", { class: "card-meta", text: `Origine: ${bio.shot.origin_label || bio.shot.origin_kind} · Versioni: ${bio.versions.length}` })
    );
    const list = el("div", { class: "list-stack" });
    for (const c of bio.collections || []) {
      list.append(
        el("div", { class: "list-row" }, [
          el("span", { text: `Raccolta: ${c.collection_name}` }),
          el("span", { class: `badge${c.has_newer_version ? " is-warn" : ""}`, text: `v.${c.version_num}${c.has_newer_version ? " · nuova disponibile" : ""}` }),
        ])
      );
    }
    for (const d of bio.drafts || []) {
      list.append(el("div", { class: "list-row" }, [el("span", { text: `Bozza: ${d.draft_name}` })]));
    }
    for (const n of bio.notes || []) {
      list.append(
        el("div", { class: "list-row" }, [
          el("span", { text: `${n.field}: ${n.value}` }),
          el("span", { class: "badge", text: n.certainty === "user_override" ? "Correzione" : "Incerto" }),
        ])
      );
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
      el("p", {
        class: "panel-subtitle",
        text: "La sessione precedente è terminata in modo imprevisto. Vuoi recuperare l'intero stato di lavoro?",
      }),
      el("div", { class: "list-row" }, [el("span", { text: "Carrello" }), el("span", { class: "badge", text: `${cartCount} foto` })]),
      el("div", { class: "list-row" }, [el("span", { text: "Flag" }), el("span", { class: "badge", text: `${flagCount}` })]),
      el("div", { class: "list-row" }, [el("span", { text: "Rami aperti" }), el("span", { class: "badge", text: `${brCount}` })])
    );
    if (rec.pending_save) {
      body.append(
        el("div", { class: "badge is-warn", text: "Salvataggio interrotto prima della conferma: verifica la Raccolta." })
      );
    }
    openDialog("dlg-recovery");
  }

  function bindForms() {
    $("form-save-cart").addEventListener("submit", async (e) => {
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

    $("form-conflict").addEventListener("submit", async (e) => {
      e.preventDefault();
      if (!state.pendingConflict) return;
      const resolutions = {};
      for (const c of state.pendingConflict.conflicts) {
        const chosen = document.querySelector(`input[name="res-${c.shot_id}"]:checked`);
        resolutions[c.shot_id] = chosen ? chosen.value : "keep";
      }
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
      if ($("cmp-global").checked) {
        state.session.default_compass = { ...compass };
      }
      state.planeCache.delete(br.id);
      closeDialog("dlg-compass");
      await loadActiveBranch();
      scheduleNavPersist();
    });

    $("form-draft").addEventListener("submit", async (e) => {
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
      try {
        const draft = await api.createDraft(payload);
        state.activeDraft = draft;
        closeDialog("dlg-draft");
        await switchView("drafts");
        showToast("Bozza indipendente creata");
      } catch (err) {
        showToast(err.message);
      }
    });

    $("btn-recovery-restore").addEventListener("click", async () => {
      const res = await api.recoveryRestore();
      state.session = res.state;
      state.planeCache.clear();
      closeDialog("dlg-recovery");
      renderCartDock();
      await loadActiveBranch();
      showToast("Sessione ripristinata");
    });

    $("btn-recovery-dismiss").addEventListener("click", async () => {
      await api.recoveryDismiss();
      closeDialog("dlg-recovery");
      showToast("Stato precedente scartato");
    });
  }

  function bindKeyboard() {
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && state.eadOpened > 0) {
        e.preventDefault();
        closeEAD(false);
      }
    });
  }

  init();
})();
