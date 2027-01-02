package httpapi

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"

	"github.com/f-loren/Archivista/internal/core"
)

// Config configures the shared HTTP server handler used by cmd/server and future cmd/desktop.
type Config struct {
	Store           *core.Store
	PhotoRootDir    string
	PreviewCacheDir string
	FrontendDir     string
	MediaWorkers    int
}

// Server wraps the Archivista HTTP API, media serving, SSE broker, and session recovery manager.
type Server struct {
	store       *core.Store
	media       *MediaStore
	session     *SessionManager
	events      *EventBroker
	frontendDir string
	mux         *http.ServeMux
	nowFn       func() int64
}

// NewServer builds and wires all Archivista HTTP routes.
func NewServer(cfg Config) (*Server, error) {
	if cfg.Store == nil {
		return nil, errors.New("store is required")
	}
	if cfg.PreviewCacheDir == "" {
		return nil, errors.New("preview cache dir is required")
	}
	nowFn := func() int64 { return time.Now().UnixNano() }

	media, err := NewMediaStore(cfg.Store, cfg.PhotoRootDir, cfg.PreviewCacheDir, cfg.MediaWorkers)
	if err != nil {
		return nil, err
	}
	sess, err := NewSessionManager(cfg.Store, nowFn())
	if err != nil {
		return nil, err
	}

	s := &Server{
		store:       cfg.Store,
		media:       media,
		session:     sess,
		events:      NewEventBroker(),
		frontendDir: cfg.FrontendDir,
		mux:         http.NewServeMux(),
		nowFn:       nowFn,
	}
	s.registerRoutes()
	return s, nil
}

// Handler returns the root http.Handler suitable for net/http or Wails v3 asset embedding.
func (s *Server) Handler() http.Handler {
	return s.mux
}

// Media returns the underlying MediaStore (used for preview prewarming and offline simulation tests).
func (s *Server) Media() *MediaStore {
	return s.media
}

// Session returns the underlying SessionManager (used for shutdown/crash simulation tests).
func (s *Server) Session() *SessionManager {
	return s.session
}

// Events returns the live SSE broker.
func (s *Server) Events() *EventBroker {
	return s.events
}

// CloseEvents closes active SSE streams so http.Server.Shutdown can exit promptly.
func (s *Server) CloseEvents() {
	s.events.Close()
}

// PrewarmPreviews creates local JPEG previews for offline-capable exploration (D265).
func (s *Server) PrewarmPreviews(ctx context.Context) error {
	return s.media.PrewarmPreviews(ctx)
}

func (s *Server) registerRoutes() {
	s.mux.HandleFunc("GET /api/health", s.handleHealth)
	s.mux.HandleFunc("GET /api/inventory", s.handleInventoryGet)
	s.mux.HandleFunc("POST /api/inventory/scan", s.handleInventoryScan)

	s.mux.HandleFunc("GET /api/explore/plane", s.handleExplorePlane)
	s.mux.HandleFunc("GET /api/explore/layer", s.handleExploreLayer)

	s.mux.HandleFunc("GET /api/archive/groups", s.handleArchiveGroups)
	s.mux.HandleFunc("GET /api/archive/group", s.handleArchiveGroup)
	s.mux.HandleFunc("GET /api/shots/{id}/versions", s.handleShotVersions)
	s.mux.HandleFunc("GET /api/shots/{id}/biography", s.handleShotBiography)
	s.mux.HandleFunc("POST /api/shots/{id}/notes", s.handleShotNotesAdd)

	s.mux.HandleFunc("POST /api/search/translate", s.handleSearchTranslate)
	s.mux.HandleFunc("POST /api/search", s.handleSearch)

	s.mux.HandleFunc("GET /api/cart", s.handleCartGet)
	s.mux.HandleFunc("POST /api/cart/items", s.handleCartAddItem)
	s.mux.HandleFunc("DELETE /api/cart/items/{shot_id}", s.handleCartRemoveItem)
	s.mux.HandleFunc("PATCH /api/cart/items/{shot_id}/layout", s.handleCartItemLayout)
	s.mux.HandleFunc("POST /api/cart/clear", s.handleCartClear)
	s.mux.HandleFunc("POST /api/cart/new-tour", s.handleNewTour)
	s.mux.HandleFunc("POST /api/cart/save", s.handleCartSave)
	s.mux.HandleFunc("PUT /api/cart/state", s.handleCartState)

	s.mux.HandleFunc("POST /api/cart/flags", s.handleFlagAdd)
	s.mux.HandleFunc("PATCH /api/cart/flags/{shot_id}/visit", s.handleFlagVisit)
	s.mux.HandleFunc("DELETE /api/cart/flags/{shot_id}", s.handleFlagRemove)

	s.mux.HandleFunc("GET /api/collections", s.handleCollectionsList)
	s.mux.HandleFunc("POST /api/collections", s.handleCollectionsCreate)
	s.mux.HandleFunc("GET /api/collections/{id}", s.handleCollectionGet)
	s.mux.HandleFunc("POST /api/collections/{id}/items", s.handleCollectionAddItem)
	s.mux.HandleFunc("POST /api/collections/{id}/replace-version", s.handleCollectionReplaceVersion)
	s.mux.HandleFunc("PATCH /api/collections/{id}/items/{shot_id}/layout", s.handleCollectionItemLayout)
	s.mux.HandleFunc("PATCH /api/collections/{id}/reorder", s.handleCollectionReorder)
	s.mux.HandleFunc("DELETE /api/collections/{id}/items/{shot_id}", s.handleCollectionRemoveItem)

	s.mux.HandleFunc("GET /api/drafts", s.handleDraftsList)
	s.mux.HandleFunc("POST /api/drafts", s.handleDraftsCreate)
	s.mux.HandleFunc("GET /api/drafts/{id}", s.handleDraftGet)
	s.mux.HandleFunc("PATCH /api/drafts/{id}/items/{shot_id}/layout", s.handleDraftItemLayout)

	s.mux.HandleFunc("GET /api/recovery", s.handleRecoveryGet)
	s.mux.HandleFunc("POST /api/recovery/restore", s.handleRecoveryRestore)
	s.mux.HandleFunc("POST /api/recovery/dismiss", s.handleRecoveryDismiss)

	s.mux.HandleFunc("GET /api/events", s.events.handleStream)
	s.mux.HandleFunc("GET /api/preview/{sha256}", s.media.handlePreview)
	s.mux.HandleFunc("GET /api/media/{sha256}", s.media.handleMedia)

	if s.frontendDir != "" {
		s.mux.Handle("GET /", s.frontendHandler())
	}
}

func (s *Server) frontendHandler() http.Handler {
	fsHandler := http.FileServer(http.Dir(s.frontendDir))
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if strings.HasPrefix(r.URL.Path, "/api/") {
			writeJSONError(w, http.StatusNotFound, "not_found", "Endpoint non trovato")
			return
		}
		clean := filepath.Clean(r.URL.Path)
		if clean == "/" || clean == "." {
			w.Header().Set("Content-Type", "text/html; charset=utf-8")
			http.ServeFile(w, r, filepath.Join(s.frontendDir, "index.html"))
			return
		}
		full := filepath.Join(s.frontendDir, strings.TrimPrefix(clean, "/"))
		if info, err := os.Stat(full); err == nil && !info.IsDir() {
			fsHandler.ServeHTTP(w, r)
			return
		}
		w.Header().Set("Content-Type", "text/html; charset=utf-8")
		http.ServeFile(w, r, filepath.Join(s.frontendDir, "index.html"))
	})
}

func writeJSON(w http.ResponseWriter, status int, payload any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.Header().Set("X-Content-Type-Options", "nosniff")
	w.WriteHeader(status)
	if err := json.NewEncoder(w).Encode(payload); err != nil {
		return
	}
}

func writeJSONError(w http.ResponseWriter, status int, code, msg string) {
	writeJSON(w, status, map[string]string{
		"error":   code,
		"message": msg,
	})
}

func decodeJSON(w http.ResponseWriter, r *http.Request, dst any) bool {
	r.Body = http.MaxBytesReader(w, r.Body, 4<<20)
	dec := json.NewDecoder(r.Body)
	if err := dec.Decode(dst); err != nil && !errors.Is(err, io.EOF) {
		writeJSONError(w, http.StatusBadRequest, "bad_json", fmt.Sprintf("JSON non valido: %v", err))
		return false
	}
	return true
}

func parsePathID(w http.ResponseWriter, r *http.Request, name string) (int64, bool) {
	raw := r.PathValue(name)
	id, err := strconv.ParseInt(raw, 10, 64)
	if err != nil || id <= 0 {
		writeJSONError(w, http.StatusBadRequest, "invalid_id", "Identificativo non valido")
		return 0, false
	}
	return id, true
}

func (s *Server) handleHealth(w http.ResponseWriter, _ *http.Request) {
	photos, err := s.store.ListExplorePhotos()
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{
		"status":             "ok",
		"disk_online":        s.media.IsDiskOnline(),
		"explore_count":      len(photos),
		"has_recovery":       s.session.Recovery().HasRecovery,
		"media_capabilities": s.media.Capabilities(),
		"offline_reason": func() string {
			if s.media.IsDiskOnline() {
				return ""
			}
			return "disk_offline"
		}(),
	})
}

func (s *Server) handleInventoryGet(w http.ResponseWriter, _ *http.Request) {
	photos, err := s.store.ListExplorePhotos()
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	groups, err := s.store.ListArchiveGroups()
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	proposed, err := s.store.LineageLinksByStatus("proposed")
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	if proposed == nil {
		proposed = []core.LineageLinkRow{}
	}
	writeJSON(w, http.StatusOK, map[string]any{
		"disk_online":     s.media.IsDiskOnline(),
		"explore_count":   len(photos),
		"group_count":     len(groups),
		"proposed_links":  proposed,
		"groups":          groups,
	})
}

func (s *Server) handleInventoryScan(w http.ResponseWriter, r *http.Request) {
	if !s.media.IsDiskOnline() {
		writeJSONError(w, http.StatusServiceUnavailable, "disk_offline", "Disco originali non raggiungibile")
		return
	}
	rep, err := core.ScanInventory(s.media.photoRootDir)
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "scan_error", err.Error())
		return
	}
	s.media.EnrichMetadata(r.Context(), rep)
	sum, err := core.SyncInventoryToCatalog(s.store, rep, s.nowFn())
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "sync_error", err.Error())
		return
	}
	if err := s.media.PrewarmPreviews(r.Context()); err != nil {
		writeJSONError(w, http.StatusInternalServerError, "preview_error", err.Error())
		return
	}
	s.events.Publish("inventory_scanned", map[string]any{
		"presences":      rep.TotalPresences,
		"distinct":       rep.DistinctContents,
		"shots_created":  sum.ShotsCreated,
		"proposed_links": sum.ProposedLinks,
	})
	writeJSON(w, http.StatusOK, map[string]any{
		"presences":      rep.TotalPresences,
		"distinct":       rep.DistinctContents,
		"shots_created":  sum.ShotsCreated,
		"proposed_links": sum.ProposedLinks,
	})
}

func (s *Server) handleExplorePlane(w http.ResponseWriter, r *http.Request) {
	seed := s.session.Snapshot().Seed
	if raw := r.URL.Query().Get("seed"); raw != "" {
		parsed, err := strconv.ParseUint(raw, 10, 64)
		if err != nil {
			writeJSONError(w, http.StatusBadRequest, "invalid_seed", "Seed non valido")
			return
		}
		seed = parsed
	}
	photos, err := s.store.ListExplorePhotos()
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, BuildRandomPlane(photos, seed))
}

func (s *Server) handleExploreLayer(w http.ResponseWriter, r *http.Request) {
	rawAnchor := r.URL.Query().Get("anchor")
	anchorID, err := strconv.ParseInt(rawAnchor, 10, 64)
	if err != nil || anchorID <= 0 {
		writeJSONError(w, http.StatusBadRequest, "invalid_anchor", "Parametro anchor non valido")
		return
	}
	def := s.session.Snapshot().DefaultCompass
	comp := CompassConfig{
		North: r.URL.Query().Get("north"),
		South: r.URL.Query().Get("south"),
		West:  r.URL.Query().Get("west"),
		East:  r.URL.Query().Get("east"),
	}
	if comp.North == "" {
		comp.North = def.North
	}
	if comp.South == "" {
		comp.South = def.South
	}
	if comp.West == "" {
		comp.West = def.West
	}
	if comp.East == "" {
		comp.East = def.East
	}
	photos, err := s.store.ListExplorePhotos()
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, BuildAssociativeLayer(photos, s.media, anchorID, comp))
}

func (s *Server) handleArchiveGroups(w http.ResponseWriter, _ *http.Request) {
	groups, err := s.store.ListArchiveGroups()
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"groups": groups})
}

func (s *Server) handleArchiveGroup(w http.ResponseWriter, r *http.Request) {
	kind := r.URL.Query().Get("kind")
	label := r.URL.Query().Get("label")
	if kind == "" {
		writeJSONError(w, http.StatusBadRequest, "missing_kind", "Parametro kind obbligatorio")
		return
	}
	shots, err := s.store.ArchiveGroupShots(kind, label)
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{
		"origin_kind":  kind,
		"origin_label": label,
		"shots":        shots,
	})
}

func (s *Server) handleShotVersions(w http.ResponseWriter, r *http.Request) {
	shotID, ok := parsePathID(w, r, "id")
	if !ok {
		return
	}
	vers, err := s.store.ShotVersions(shotID)
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"shot_id": shotID, "versions": vers})
}

func (s *Server) handleShotBiography(w http.ResponseWriter, r *http.Request) {
	shotID, ok := parsePathID(w, r, "id")
	if !ok {
		return
	}
	bio, err := s.store.ShotBiography(shotID)
	if err != nil {
		writeJSONError(w, http.StatusNotFound, "shot_not_found", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, bio)
}

func (s *Server) handleShotNotesAdd(w http.ResponseWriter, r *http.Request) {
	shotID, ok := parsePathID(w, r, "id")
	if !ok {
		return
	}
	var req struct {
		Field     string `json:"field"`
		Value     string `json:"value"`
		Certainty string `json:"certainty"` // "uncertain" | "user_override"
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	if strings.TrimSpace(req.Field) == "" || strings.TrimSpace(req.Value) == "" {
		writeJSONError(w, http.StatusBadRequest, "invalid_note", "Campo e valore obbligatori")
		return
	}
	target := strconv.FormatInt(shotID, 10)
	var id int64
	var err error
	if req.Certainty == "user_override" {
		id, err = s.store.SaveUserCorrection("shot", target, req.Field, req.Value, s.nowFn())
	} else {
		id, err = s.store.SaveUncertainNote("shot", target, req.Field, req.Value, "note", s.nowFn())
	}
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	writeJSON(w, http.StatusCreated, map[string]any{"id": id})
}

func (s *Server) handleSearchTranslate(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Phrase string `json:"phrase"`
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	tr, err := core.TranslateNaturalQuery(s.store, req.Phrase)
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "search_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, tr)
}

func (s *Server) handleSearch(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Criteria []core.SearchCriterion `json:"criteria"`
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	res, err := core.SearchCatalog(s.store, req.Criteria)
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "search_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, res)
}

func (s *Server) handleCartGet(w http.ResponseWriter, _ *http.Request) {
	writeJSON(w, http.StatusOK, s.session.Snapshot())
}

func (s *Server) handleCartAddItem(w http.ResponseWriter, r *http.Request) {
	var item CartItem
	if !decodeJSON(w, r, &item) {
		return
	}
	if item.ShotID <= 0 || item.VersionID <= 0 {
		writeJSONError(w, http.StatusBadRequest, "invalid_item", "shot_id e version_id obbligatori")
		return
	}
	status, state, err := s.session.AddToCart(item, s.nowFn())
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "session_error", err.Error())
		return
	}
	s.events.Publish("cart_updated", map[string]any{"count": len(state.Cart), "status": status})
	code := http.StatusCreated
	if status == "already_in_cart" {
		code = http.StatusOK
	}
	writeJSON(w, code, map[string]any{"status": status, "state": state})
}

func (s *Server) handleCartRemoveItem(w http.ResponseWriter, r *http.Request) {
	shotID, ok := parsePathID(w, r, "shot_id")
	if !ok {
		return
	}
	state, err := s.session.RemoveFromCart(shotID, s.nowFn())
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "session_error", err.Error())
		return
	}
	s.events.Publish("cart_updated", map[string]any{"count": len(state.Cart)})
	writeJSON(w, http.StatusOK, state)
}

func (s *Server) handleCartItemLayout(w http.ResponseWriter, r *http.Request) {
	shotID, ok := parsePathID(w, r, "shot_id")
	if !ok {
		return
	}
	var req struct {
		PosX  float64 `json:"pos_x"`
		PosY  float64 `json:"pos_y"`
		Scale float64 `json:"scale"`
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	state, err := s.session.UpdateCartItemLayout(shotID, req.PosX, req.PosY, req.Scale, s.nowFn())
	if err != nil {
		writeJSONError(w, http.StatusNotFound, "not_in_cart", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, state)
}

func (s *Server) handleCartClear(w http.ResponseWriter, _ *http.Request) {
	state, err := s.session.ClearCart(s.nowFn())
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "session_error", err.Error())
		return
	}
	s.events.Publish("cart_updated", map[string]any{"count": 0})
	writeJSON(w, http.StatusOK, state)
}

func (s *Server) handleNewTour(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Seed uint64 `json:"seed"`
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	state, err := s.session.StartNewTour(req.Seed, s.nowFn())
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "session_error", err.Error())
		return
	}
	s.events.Publish("tour_reset", map[string]any{"tour_id": state.TourID, "seed": state.Seed})
	writeJSON(w, http.StatusOK, state)
}

func (s *Server) handleCartSave(w http.ResponseWriter, r *http.Request) {
	var req struct {
		CollectionID      int64            `json:"collection_id"`
		NewCollectionName string           `json:"new_collection_name"`
		SelectedShotIDs   []int64          `json:"selected_shot_ids"`
		Resolutions       map[int64]string `json:"resolutions"`
		PreserveLayout    bool             `json:"preserve_layout"`
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	colID, rep, state, err := s.session.SaveCartToCollection(
		req.CollectionID,
		req.NewCollectionName,
		req.SelectedShotIDs,
		req.Resolutions,
		req.PreserveLayout,
		s.nowFn(),
	)
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "save_failed", err.Error())
		return
	}
	if len(rep.Conflicts) > 0 {
		writeJSON(w, http.StatusConflict, map[string]any{
			"error":         "version_conflict",
			"collection_id": colID,
			"conflicts":     rep.Conflicts,
			"state":         state,
		})
		return
	}
	s.events.Publish("collection_saved", map[string]any{"collection_id": colID, "report": rep})
	writeJSON(w, http.StatusOK, map[string]any{
		"collection_id": colID,
		"report":        rep,
		"state":         state,
	})
}

func (s *Server) handleCartState(w http.ResponseWriter, r *http.Request) {
	var patch SessionState
	if !decodeJSON(w, r, &patch) {
		return
	}
	state, err := s.session.UpdateNavigationState(patch, s.nowFn())
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "session_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, state)
}

func (s *Server) handleFlagAdd(w http.ResponseWriter, r *http.Request) {
	var req struct {
		ShotID        int64  `json:"shot_id"`
		ContentSHA256 string `json:"content_sha256"`
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	if req.ShotID <= 0 {
		writeJSONError(w, http.StatusBadRequest, "invalid_shot", "shot_id obbligatorio")
		return
	}
	state, err := s.session.AddFlag(req.ShotID, req.ContentSHA256, s.nowFn())
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "session_error", err.Error())
		return
	}
	writeJSON(w, http.StatusCreated, state)
}

func (s *Server) handleFlagVisit(w http.ResponseWriter, r *http.Request) {
	shotID, ok := parsePathID(w, r, "shot_id")
	if !ok {
		return
	}
	state, err := s.session.MarkFlagVisited(shotID, s.nowFn())
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "session_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, state)
}

func (s *Server) handleFlagRemove(w http.ResponseWriter, r *http.Request) {
	shotID, ok := parsePathID(w, r, "shot_id")
	if !ok {
		return
	}
	state, err := s.session.RemoveFlag(shotID, s.nowFn())
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "session_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, state)
}

func (s *Server) handleCollectionsList(w http.ResponseWriter, _ *http.Request) {
	cols, err := s.store.ListCollections()
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"collections": cols})
}

func (s *Server) handleCollectionsCreate(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Name string `json:"name"`
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	if strings.TrimSpace(req.Name) == "" {
		writeJSONError(w, http.StatusBadRequest, "invalid_name", "Nome Raccolta obbligatorio")
		return
	}
	id, err := s.store.CreateCollection(strings.TrimSpace(req.Name), s.nowFn())
	if err != nil {
		writeJSONError(w, http.StatusConflict, "create_failed", err.Error())
		return
	}
	col, err := s.store.GetCollection(id)
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	writeJSON(w, http.StatusCreated, col)
}

func (s *Server) handleCollectionGet(w http.ResponseWriter, r *http.Request) {
	colID, ok := parsePathID(w, r, "id")
	if !ok {
		return
	}
	col, err := s.store.GetCollection(colID)
	if err != nil {
		writeJSONError(w, http.StatusNotFound, "not_found", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, col)
}

func (s *Server) handleCollectionAddItem(w http.ResponseWriter, r *http.Request) {
	colID, ok := parsePathID(w, r, "id")
	if !ok {
		return
	}
	var req struct {
		ShotID    int64 `json:"shot_id"`
		VersionID int64 `json:"version_id"`
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	res, err := s.store.AddToCollection(colID, req.ShotID, req.VersionID)
	if err != nil {
		writeJSONError(w, http.StatusBadRequest, "add_failed", err.Error())
		return
	}
	code := http.StatusOK
	if res.Status == "version_conflict" {
		code = http.StatusConflict
	}
	writeJSON(w, code, res)
}

func (s *Server) handleCollectionReplaceVersion(w http.ResponseWriter, r *http.Request) {
	colID, ok := parsePathID(w, r, "id")
	if !ok {
		return
	}
	var req struct {
		ShotID       int64 `json:"shot_id"`
		NewVersionID int64 `json:"new_version_id"`
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	if err := s.store.ReplaceCollectionVersion(colID, req.ShotID, req.NewVersionID); err != nil {
		writeJSONError(w, http.StatusBadRequest, "replace_failed", err.Error())
		return
	}
	col, err := s.store.GetCollection(colID)
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, col)
}

func (s *Server) handleCollectionItemLayout(w http.ResponseWriter, r *http.Request) {
	colID, ok := parsePathID(w, r, "id")
	if !ok {
		return
	}
	shotID, ok := parsePathID(w, r, "shot_id")
	if !ok {
		return
	}
	var req struct {
		PosX  float64 `json:"pos_x"`
		PosY  float64 `json:"pos_y"`
		Scale float64 `json:"scale"`
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	if req.Scale <= 0 {
		req.Scale = 1
	}
	if err := s.store.UpdateCollectionLayout(colID, shotID, req.PosX, req.PosY, req.Scale); err != nil {
		writeJSONError(w, http.StatusNotFound, "layout_failed", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]bool{"ok": true})
}

func (s *Server) handleCollectionReorder(w http.ResponseWriter, r *http.Request) {
	colID, ok := parsePathID(w, r, "id")
	if !ok {
		return
	}
	var req struct {
		ShotIDs []int64 `json:"shot_ids"`
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	if err := s.store.ReorderCollection(colID, req.ShotIDs); err != nil {
		writeJSONError(w, http.StatusInternalServerError, "reorder_failed", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]bool{"ok": true})
}

func (s *Server) handleCollectionRemoveItem(w http.ResponseWriter, r *http.Request) {
	colID, ok := parsePathID(w, r, "id")
	if !ok {
		return
	}
	shotID, ok := parsePathID(w, r, "shot_id")
	if !ok {
		return
	}
	if err := s.store.RemoveFromCollection(colID, shotID); err != nil {
		writeJSONError(w, http.StatusInternalServerError, "remove_failed", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]bool{"ok": true})
}

func (s *Server) handleDraftsList(w http.ResponseWriter, _ *http.Request) {
	drafts, err := s.store.ListDrafts()
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"drafts": drafts})
}

func (s *Server) handleDraftsCreate(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Name               string                `json:"name"`
		SourceCollectionID *int64                `json:"source_collection_id"`
		KeepLayout         bool                  `json:"keep_layout"`
		Items              []core.DraftItemInput `json:"items"`
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	items := req.Items
	if len(items) == 0 && req.SourceCollectionID != nil {
		colItems, err := s.store.CollectionItems(*req.SourceCollectionID)
		if err != nil {
			writeJSONError(w, http.StatusBadRequest, "source_error", err.Error())
			return
		}
		for _, ci := range colItems {
			items = append(items, core.DraftItemInput{
				ShotID:        ci.ShotID,
				VersionID:     ci.VersionID,
				ContentSHA256: ci.ContentSHA256,
				PosX:          ci.PosX,
				PosY:          ci.PosY,
				Scale:         ci.Scale,
			})
		}
	}
	id, err := s.store.CreateDraft(req.Name, req.SourceCollectionID, items, req.KeepLayout, s.nowFn())
	if err != nil {
		writeJSONError(w, http.StatusBadRequest, "draft_failed", err.Error())
		return
	}
	draft, err := s.store.GetDraft(id)
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	writeJSON(w, http.StatusCreated, draft)
}

func (s *Server) handleDraftGet(w http.ResponseWriter, r *http.Request) {
	draftID, ok := parsePathID(w, r, "id")
	if !ok {
		return
	}
	draft, err := s.store.GetDraft(draftID)
	if err != nil {
		writeJSONError(w, http.StatusNotFound, "not_found", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, draft)
}

func (s *Server) handleDraftItemLayout(w http.ResponseWriter, r *http.Request) {
	draftID, ok := parsePathID(w, r, "id")
	if !ok {
		return
	}
	shotID, ok := parsePathID(w, r, "shot_id")
	if !ok {
		return
	}
	var req struct {
		PosX  float64 `json:"pos_x"`
		PosY  float64 `json:"pos_y"`
		Scale float64 `json:"scale"`
	}
	if !decodeJSON(w, r, &req) {
		return
	}
	if req.Scale <= 0 {
		req.Scale = 1
	}
	if err := s.store.UpdateDraftItemLayout(draftID, shotID, req.PosX, req.PosY, req.Scale); err != nil {
		writeJSONError(w, http.StatusNotFound, "layout_failed", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]bool{"ok": true})
}

func (s *Server) handleRecoveryGet(w http.ResponseWriter, _ *http.Request) {
	writeJSON(w, http.StatusOK, s.session.Recovery())
}

func (s *Server) handleRecoveryRestore(w http.ResponseWriter, _ *http.Request) {
	state, err := s.session.RestoreRecovery(s.nowFn())
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "restore_failed", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"restored": true, "state": state})
}

func (s *Server) handleRecoveryDismiss(w http.ResponseWriter, _ *http.Request) {
	if err := s.session.DismissRecovery(s.nowFn()); err != nil {
		writeJSONError(w, http.StatusInternalServerError, "dismiss_failed", err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"dismissed": true})
}
