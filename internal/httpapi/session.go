package httpapi

import (
	"encoding/json"
	"fmt"
	"sync"

	"github.com/f-loren/Archivista/internal/core"
)

// EncounterInfo records where a photo was encountered inside a tour (D194).
type EncounterInfo struct {
	BranchID        string  `json:"branch_id"`
	PanX            float64 `json:"pan_x"`
	PanY            float64 `json:"pan_y"`
	Zoom            float64 `json:"zoom"`
	NeighborShotIDs []int64 `json:"neighbor_shot_ids"`
}

// CartItem is a single photograph collected during the open exploration tour (D194, D239).
type CartItem struct {
	ShotID        int64         `json:"shot_id"`
	VersionID     int64         `json:"version_id"`
	VersionNum    int           `json:"version_num"`
	ContentSHA256 string        `json:"content_sha256"`
	Encounter     EncounterInfo `json:"encounter"`
	PosX          float64       `json:"pos_x"`
	PosY          float64       `json:"pos_y"`
	Scale         float64       `json:"scale"`
	AddedAtNS     int64         `json:"added_at_ns"`
}

// FlagItem is a temporary exploration bookmark (D214, D245).
type FlagItem struct {
	ShotID        int64  `json:"shot_id"`
	ContentSHA256 string `json:"content_sha256"`
	Visited       bool   `json:"visited"`
	CreatedAtNS   int64  `json:"created_at_ns"`
}

// BranchState preserves an exploration branch so returning remains possible even without collecting (D240).
type BranchState struct {
	ID             string        `json:"id"`
	Kind           string        `json:"kind"` // "random" | "associative"
	Label          string        `json:"label"`
	AnchorShotID   int64         `json:"anchor_shot_id,omitempty"`
	Compass        CompassConfig `json:"compass"`
	PanX           float64       `json:"pan_x"`
	PanY           float64       `json:"pan_y"`
	Zoom           float64       `json:"zoom"`
	ParentBranchID string        `json:"parent_branch_id,omitempty"`
	CreatedAtNS    int64         `json:"created_at_ns"`
}

// ExploreSnapshot saves the exact Explore viewpoint when hopping to Archive (D192).
type ExploreSnapshot struct {
	BranchID string  `json:"branch_id"`
	PanX     float64 `json:"pan_x"`
	PanY     float64 `json:"pan_y"`
	Zoom     float64 `json:"zoom"`
}

// ArchiveSnapshot saves the exact Archive viewpoint when hopping to Explore (D210).
type ArchiveSnapshot struct {
	OriginKind  string `json:"origin_kind"`
	OriginLabel string `json:"origin_label"`
	ShotID      int64  `json:"shot_id"`
	ScrollTop   int    `json:"scroll_top"`
}

// PendingSaveIntent tracks an interrupted save operation for crash recovery (D267).
type PendingSaveIntent struct {
	CollectionID int64   `json:"collection_id"`
	ShotIDs      []int64 `json:"shot_ids"`
	StartedAtNS  int64   `json:"started_at_ns"`
}

// SessionState holds the in-memory working state mirrored to recovery_journal (D214, D215, D267, D280).
type SessionState struct {
	TourID         string             `json:"tour_id"`
	Seed           uint64             `json:"seed"`
	ActiveView     string             `json:"active_view"`
	ActiveLayerID  string             `json:"active_layer_id"`
	DefaultCompass CompassConfig      `json:"default_compass"`
	Branches       []BranchState      `json:"branches"`
	Cart           []CartItem         `json:"cart"`
	Flags          []FlagItem         `json:"flags"`
	ArchiveReturn  *ExploreSnapshot   `json:"archive_return,omitempty"`
	ExploreReturn  *ArchiveSnapshot   `json:"explore_return,omitempty"`
	PendingSave    *PendingSaveIntent `json:"pending_save,omitempty"`
}

// RecoveryInfo reports whether an unexpected interruption left recoverable state (D267).
type RecoveryInfo struct {
	HasRecovery bool               `json:"has_recovery"`
	Session     *SessionState      `json:"session,omitempty"`
	PendingSave *PendingSaveIntent `json:"pending_save,omitempty"`
}

// SessionManager synchronizes access to SessionState and persists snapshots into SQLite.
type SessionManager struct {
	store *core.Store

	mu             sync.RWMutex
	state          SessionState
	saveFailpoint  bool
	pendingRecover RecoveryInfo
}

// NewSessionManager inspects pending crash recovery before marking the new session active.
func NewSessionManager(store *core.Store, nowNS int64) (*SessionManager, error) {
	sm := &SessionManager{
		store: store,
		state: freshSessionState(uint64(nowNS), nowNS),
	}

	sessJSON, pendingJSON, hasRec, err := store.PendingCrashRecovery()
	if err != nil {
		return nil, err
	}
	if hasRec {
		var recState SessionState
		if err := json.Unmarshal([]byte(sessJSON), &recState); err == nil {
			var pending *PendingSaveIntent
			if pendingJSON != "" {
				var p PendingSaveIntent
				if perr := json.Unmarshal([]byte(pendingJSON), &p); perr == nil {
					pending = &p
				}
			}
			sm.pendingRecover = RecoveryInfo{
				HasRecovery: true,
				Session:     &recState,
				PendingSave: pending,
			}
		}
	}

	if err := store.MarkSessionActive(nowNS); err != nil {
		return nil, err
	}
	return sm, nil
}

func freshSessionState(seed uint64, nowNS int64) SessionState {
	if seed == 0 {
		seed = 1
	}
	return SessionState{
		TourID:         fmt.Sprintf("tour-%d", nowNS),
		Seed:           seed,
		ActiveView:     "explore",
		ActiveLayerID:  "root",
		DefaultCompass: DefaultCompass(),
		Branches: []BranchState{
			{
				ID:          "root",
				Kind:        "random",
				Label:       "Piano libero",
				Compass:     DefaultCompass(),
				PanX:        0,
				PanY:        0,
				Zoom:        1,
				CreatedAtNS: nowNS,
			},
		},
		Cart:  []CartItem{},
		Flags: []FlagItem{},
	}
}

func (sm *SessionManager) persistLocked(nowNS int64) error {
	return sm.store.WriteRecoveryRecord("session_state", sm.state, nowNS)
}

func (sm *SessionManager) cloneLocked() SessionState {
	out := sm.state
	out.Branches = append([]BranchState{}, sm.state.Branches...)
	out.Cart = append([]CartItem{}, sm.state.Cart...)
	out.Flags = append([]FlagItem{}, sm.state.Flags...)
	return out
}

// Snapshot returns a copy of the current SessionState.
func (sm *SessionManager) Snapshot() SessionState {
	sm.mu.RLock()
	defer sm.mu.RUnlock()
	return sm.cloneLocked()
}

// Recovery returns pending crash recovery information without altering active state.
func (sm *SessionManager) Recovery() RecoveryInfo {
	sm.mu.RLock()
	defer sm.mu.RUnlock()
	return sm.pendingRecover
}

// RestoreRecovery loads the crashed session snapshot into active state (D267).
func (sm *SessionManager) RestoreRecovery(nowNS int64) (SessionState, error) {
	sm.mu.Lock()
	defer sm.mu.Unlock()
	if !sm.pendingRecover.HasRecovery || sm.pendingRecover.Session == nil {
		return sm.cloneLocked(), nil
	}
	sm.state = *sm.pendingRecover.Session
	if sm.state.Cart == nil {
		sm.state.Cart = []CartItem{}
	}
	if sm.state.Flags == nil {
		sm.state.Flags = []FlagItem{}
	}
	if sm.state.Branches == nil || len(sm.state.Branches) == 0 {
		sm.state.Branches = freshSessionState(sm.state.Seed, nowNS).Branches
	}
	sm.pendingRecover = RecoveryInfo{}
	if err := sm.store.DeleteRecoveryRecord("pending_save"); err != nil {
		return sm.cloneLocked(), err
	}
	if err := sm.persistLocked(nowNS); err != nil {
		return sm.cloneLocked(), err
	}
	return sm.cloneLocked(), nil
}

// DismissRecovery discards any pending crash recovery state.
func (sm *SessionManager) DismissRecovery(nowNS int64) error {
	sm.mu.Lock()
	defer sm.mu.Unlock()
	sm.pendingRecover = RecoveryInfo{}
	if err := sm.store.DeleteRecoveryRecord("pending_save"); err != nil {
		return err
	}
	return sm.persistLocked(nowNS)
}

// SetSaveFailpoint enables a simulated crash before SQLite commit (used only in Prova 4.12 tests).
func (sm *SessionManager) SetSaveFailpoint(enabled bool) {
	sm.mu.Lock()
	sm.saveFailpoint = enabled
	sm.mu.Unlock()
}

// AddToCart enforces D239: each shot can be collected at most once per tour.
func (sm *SessionManager) AddToCart(item CartItem, nowNS int64) (status string, state SessionState, err error) {
	sm.mu.Lock()
	defer sm.mu.Unlock()
	for _, existing := range sm.state.Cart {
		if existing.ShotID == item.ShotID {
			return "already_in_cart", sm.cloneLocked(), nil
		}
	}
	if item.Scale <= 0 {
		item.Scale = 1
	}
	item.AddedAtNS = nowNS
	sm.state.Cart = append(sm.state.Cart, item)
	if err := sm.persistLocked(nowNS); err != nil {
		return "", sm.cloneLocked(), err
	}
	return "added", sm.cloneLocked(), nil
}

// RemoveFromCart removes one shot from the working Cart.
func (sm *SessionManager) RemoveFromCart(shotID int64, nowNS int64) (SessionState, error) {
	sm.mu.Lock()
	defer sm.mu.Unlock()
	next := make([]CartItem, 0, len(sm.state.Cart))
	for _, it := range sm.state.Cart {
		if it.ShotID != shotID {
			next = append(next, it)
		}
	}
	sm.state.Cart = next
	if err := sm.persistLocked(nowNS); err != nil {
		return sm.cloneLocked(), err
	}
	return sm.cloneLocked(), nil
}

// UpdateCartItemLayout stores Preparation position and scale inside the Cart (D196, D225).
func (sm *SessionManager) UpdateCartItemLayout(shotID int64, posX, posY, scale float64, nowNS int64) (SessionState, error) {
	sm.mu.Lock()
	defer sm.mu.Unlock()
	found := false
	for i := range sm.state.Cart {
		if sm.state.Cart[i].ShotID == shotID {
			sm.state.Cart[i].PosX = posX
			sm.state.Cart[i].PosY = posY
			if scale > 0 {
				sm.state.Cart[i].Scale = scale
			}
			found = true
			break
		}
	}
	if !found {
		return sm.cloneLocked(), fmt.Errorf("shot %d not in cart", shotID)
	}
	if err := sm.persistLocked(nowNS); err != nil {
		return sm.cloneLocked(), err
	}
	return sm.cloneLocked(), nil
}

// ClearCart empties the Cart explicitly (D195).
func (sm *SessionManager) ClearCart(nowNS int64) (SessionState, error) {
	sm.mu.Lock()
	defer sm.mu.Unlock()
	sm.state.Cart = []CartItem{}
	if err := sm.persistLocked(nowNS); err != nil {
		return sm.cloneLocked(), err
	}
	return sm.cloneLocked(), nil
}

// StartNewTour replaces the random tour and clears Cart, Flags, and Branches (D238, D280).
func (sm *SessionManager) StartNewTour(seed uint64, nowNS int64) (SessionState, error) {
	sm.mu.Lock()
	defer sm.mu.Unlock()
	if seed == 0 {
		seed = uint64(nowNS)
	}
	prevCompass := sm.state.DefaultCompass
	sm.state = freshSessionState(seed, nowNS)
	sm.state.DefaultCompass = normalizeCompass(prevCompass)
	sm.state.Branches[0].Compass = sm.state.DefaultCompass
	if err := sm.persistLocked(nowNS); err != nil {
		return sm.cloneLocked(), err
	}
	return sm.cloneLocked(), nil
}

// UpdateNavigationState updates active view, layer, branches, return points, and default compass.
func (sm *SessionManager) UpdateNavigationState(patch SessionState, nowNS int64) (SessionState, error) {
	sm.mu.Lock()
	defer sm.mu.Unlock()
	if patch.ActiveView != "" {
		sm.state.ActiveView = patch.ActiveView
	}
	if patch.ActiveLayerID != "" {
		sm.state.ActiveLayerID = patch.ActiveLayerID
	}
	if patch.DefaultCompass.North != "" || patch.DefaultCompass.South != "" || patch.DefaultCompass.West != "" || patch.DefaultCompass.East != "" {
		sm.state.DefaultCompass = normalizeCompass(patch.DefaultCompass)
	}
	if patch.Branches != nil && len(patch.Branches) > 0 {
		sm.state.Branches = patch.Branches
	}
	sm.state.ArchiveReturn = patch.ArchiveReturn
	sm.state.ExploreReturn = patch.ExploreReturn
	if err := sm.persistLocked(nowNS); err != nil {
		return sm.cloneLocked(), err
	}
	return sm.cloneLocked(), nil
}

// AddFlag adds a temporary exploration bookmark (D214).
func (sm *SessionManager) AddFlag(shotID int64, sha string, nowNS int64) (SessionState, error) {
	sm.mu.Lock()
	defer sm.mu.Unlock()
	for _, f := range sm.state.Flags {
		if f.ShotID == shotID {
			return sm.cloneLocked(), nil
		}
	}
	sm.state.Flags = append(sm.state.Flags, FlagItem{
		ShotID:        shotID,
		ContentSHA256: sha,
		Visited:       false,
		CreatedAtNS:   nowNS,
	})
	if err := sm.persistLocked(nowNS); err != nil {
		return sm.cloneLocked(), err
	}
	return sm.cloneLocked(), nil
}

// MarkFlagVisited marks a flag as visited without removing it (D245).
func (sm *SessionManager) MarkFlagVisited(shotID int64, nowNS int64) (SessionState, error) {
	sm.mu.Lock()
	defer sm.mu.Unlock()
	for i := range sm.state.Flags {
		if sm.state.Flags[i].ShotID == shotID {
			sm.state.Flags[i].Visited = true
			break
		}
	}
	if err := sm.persistLocked(nowNS); err != nil {
		return sm.cloneLocked(), err
	}
	return sm.cloneLocked(), nil
}

// RemoveFlag removes a flag manually (D245).
func (sm *SessionManager) RemoveFlag(shotID int64, nowNS int64) (SessionState, error) {
	sm.mu.Lock()
	defer sm.mu.Unlock()
	next := make([]FlagItem, 0, len(sm.state.Flags))
	for _, f := range sm.state.Flags {
		if f.ShotID != shotID {
			next = append(next, f)
		}
	}
	sm.state.Flags = next
	if err := sm.persistLocked(nowNS); err != nil {
		return sm.cloneLocked(), err
	}
	return sm.cloneLocked(), nil
}

// SaveCartToCollection atomically persists selected Cart items (or all if selectedShotIDs is empty).
// On D277 conflicts it leaves Cart untouched; on success it clears the entire Cart (D223).
func (sm *SessionManager) SaveCartToCollection(
	collectionID int64,
	newCollectionName string,
	selectedShotIDs []int64,
	resolutions map[int64]string,
	preserveLayout bool,
	nowNS int64,
) (resolvedCollectionID int64, report *core.CollectionBatchReport, state SessionState, err error) {
	sm.mu.Lock()
	defer sm.mu.Unlock()

	if collectionID == 0 {
		if newCollectionName == "" {
			return 0, nil, sm.cloneLocked(), fmt.Errorf("collection_id or new_collection_name required")
		}
		collectionID, err = sm.store.CreateCollection(newCollectionName, nowNS)
		if err != nil {
			return 0, nil, sm.cloneLocked(), err
		}
	}

	selectedSet := make(map[int64]struct{}, len(selectedShotIDs))
	for _, sid := range selectedShotIDs {
		selectedSet[sid] = struct{}{}
	}
	var batch []core.CollectionBatchItem
	var shotIDs []int64
	for _, it := range sm.state.Cart {
		if len(selectedSet) > 0 {
			if _, ok := selectedSet[it.ShotID]; !ok {
				continue
			}
		}
		batch = append(batch, core.CollectionBatchItem{
			ShotID:    it.ShotID,
			VersionID: it.VersionID,
			PosX:      it.PosX,
			PosY:      it.PosY,
			Scale:     it.Scale,
		})
		shotIDs = append(shotIDs, it.ShotID)
	}
	if len(batch) == 0 {
		return collectionID, nil, sm.cloneLocked(), fmt.Errorf("no cart items selected")
	}

	intent := &PendingSaveIntent{
		CollectionID: collectionID,
		ShotIDs:      shotIDs,
		StartedAtNS:  nowNS,
	}
	sm.state.PendingSave = intent
	if err := sm.store.WriteRecoveryRecord("pending_save", intent, nowNS); err != nil {
		return collectionID, nil, sm.cloneLocked(), err
	}
	if err := sm.persistLocked(nowNS); err != nil {
		return collectionID, nil, sm.cloneLocked(), err
	}

	rep, saveErr := sm.store.SaveBatchToCollection(collectionID, batch, resolutions, preserveLayout, sm.saveFailpoint)
	if saveErr != nil {
		// Leave pending_save and Cart intact when simulating crash or on error (D267).
		return collectionID, rep, sm.cloneLocked(), saveErr
	}
	if len(rep.Conflicts) > 0 {
		// D277: unresolved conflict leaves Collection and Cart intact.
		sm.state.PendingSave = nil
		if derr := sm.store.DeleteRecoveryRecord("pending_save"); derr != nil {
			return collectionID, rep, sm.cloneLocked(), derr
		}
		if perr := sm.persistLocked(nowNS); perr != nil {
			return collectionID, rep, sm.cloneLocked(), perr
		}
		return collectionID, rep, sm.cloneLocked(), nil
	}

	// D223: successful save (even partial!) empties the entire Cart.
	sm.state.Cart = []CartItem{}
	sm.state.PendingSave = nil
	if err := sm.store.DeleteRecoveryRecord("pending_save"); err != nil {
		return collectionID, rep, sm.cloneLocked(), err
	}
	if err := sm.persistLocked(nowNS); err != nil {
		return collectionID, rep, sm.cloneLocked(), err
	}
	return collectionID, rep, sm.cloneLocked(), nil
}
