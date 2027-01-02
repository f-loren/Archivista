/* Archivista HTTP & SSE Bridge — condiviso fra cmd/server e futuro cmd/desktop (D276) */
(() => {
  async function request(path, options = {}) {
    const init = {
      headers: { "Content-Type": "application/json", ...(options.headers || {}) },
      ...options,
    };
    const res = await fetch(path, init);
    const contentType = res.headers.get("content-type") || "";
    const isJson = contentType.includes("application/json");
    const body = isJson ? await res.json() : await res.text();
    if (!res.ok) {
      const err = new Error((body && body.message) || (body && body.error) || `HTTP ${res.status}`);
      err.status = res.status;
      err.code = body && body.error;
      err.body = body;
      throw err;
    }
    return body;
  }

  window.ArchivistaAPI = {
    previewUrl: (sha) => `/api/preview/${sha}`,
    mediaUrl: (sha) => `/api/media/${sha}`,

    health: () => request("/api/health"),
    inventory: () => request("/api/inventory"),
    scan: () => request("/api/inventory/scan", { method: "POST" }),

    explorePlane: (seed) =>
      request(seed ? `/api/explore/plane?seed=${encodeURIComponent(seed)}` : "/api/explore/plane"),
    exploreLayer: (anchor, compass = {}) => {
      const params = new URLSearchParams({ anchor: String(anchor) });
      if (compass.north) params.set("north", compass.north);
      if (compass.south) params.set("south", compass.south);
      if (compass.west) params.set("west", compass.west);
      if (compass.east) params.set("east", compass.east);
      return request(`/api/explore/layer?${params.toString()}`);
    },

    archiveGroups: () => request("/api/archive/groups"),
    archiveGroup: (kind, label) => {
      const params = new URLSearchParams({ kind, label: label || "" });
      return request(`/api/archive/group?${params.toString()}`);
    },
    shotVersions: (id) => request(`/api/shots/${id}/versions`),
    shotBiography: (id) => request(`/api/shots/${id}/biography`),
    addShotNote: (id, payload) =>
      request(`/api/shots/${id}/notes`, { method: "POST", body: JSON.stringify(payload) }),

    searchTranslate: (phrase) =>
      request("/api/search/translate", { method: "POST", body: JSON.stringify({ phrase }) }),
    search: (criteria) =>
      request("/api/search", { method: "POST", body: JSON.stringify({ criteria }) }),

    cart: () => request("/api/cart"),
    cartAdd: (item) =>
      request("/api/cart/items", { method: "POST", body: JSON.stringify(item) }),
    cartRemove: (shotId) =>
      request(`/api/cart/items/${shotId}`, { method: "DELETE" }),
    cartItemLayout: (shotId, layout) =>
      request(`/api/cart/items/${shotId}/layout`, { method: "PATCH", body: JSON.stringify(layout) }),
    cartClear: () => request("/api/cart/clear", { method: "POST" }),
    newTour: (seed = 0) =>
      request("/api/cart/new-tour", { method: "POST", body: JSON.stringify({ seed }) }),
    cartSave: (payload) =>
      request("/api/cart/save", { method: "POST", body: JSON.stringify(payload) }),
    saveNavState: (patch) =>
      request("/api/cart/state", { method: "PUT", body: JSON.stringify(patch) }),

    flagAdd: (shotId, sha) =>
      request("/api/cart/flags", { method: "POST", body: JSON.stringify({ shot_id: shotId, content_sha256: sha }) }),
    flagVisit: (shotId) =>
      request(`/api/cart/flags/${shotId}/visit`, { method: "PATCH" }),
    flagRemove: (shotId) =>
      request(`/api/cart/flags/${shotId}`, { method: "DELETE" }),

    collections: () => request("/api/collections"),
    collection: (id) => request(`/api/collections/${id}`),
    createCollection: (name) =>
      request("/api/collections", { method: "POST", body: JSON.stringify({ name }) }),
    replaceCollectionVersion: (colId, shotId, newVersionId) =>
      request(`/api/collections/${colId}/replace-version`, {
        method: "POST",
        body: JSON.stringify({ shot_id: shotId, new_version_id: newVersionId }),
      }),
    updateCollectionLayout: (colId, shotId, layout) =>
      request(`/api/collections/${colId}/items/${shotId}/layout`, {
        method: "PATCH",
        body: JSON.stringify(layout),
      }),
    removeCollectionItem: (colId, shotId) =>
      request(`/api/collections/${colId}/items/${shotId}`, { method: "DELETE" }),

    drafts: () => request("/api/drafts"),
    draft: (id) => request(`/api/drafts/${id}`),
    createDraft: (payload) =>
      request("/api/drafts", { method: "POST", body: JSON.stringify(payload) }),
    updateDraftLayout: (draftId, shotId, layout) =>
      request(`/api/drafts/${draftId}/items/${shotId}/layout`, {
        method: "PATCH",
        body: JSON.stringify(layout),
      }),

    recovery: () => request("/api/recovery"),
    recoveryRestore: () => request("/api/recovery/restore", { method: "POST" }),
    recoveryDismiss: () => request("/api/recovery/dismiss", { method: "POST" }),

    subscribeEvents: (handlers) => {
      if (typeof EventSource === "undefined") return null;
      const es = new EventSource("/api/events");
      Object.entries(handlers || {}).forEach(([name, fn]) => {
        es.addEventListener(name, (ev) => {
          try {
            fn(JSON.parse(ev.data));
          } catch {
            fn(ev.data);
          }
        });
      });
      return es;
    },
  };
})();
