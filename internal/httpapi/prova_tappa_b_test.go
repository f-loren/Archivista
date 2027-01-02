package httpapi

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"image"
	"image/color"
	"image/jpeg"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/f-loren/Archivista/internal/core"
)

type testEnv struct {
	root   string
	photos string
	dbPath string
	cache  string
	store  *core.Store
	srv    *Server
	ts     *httptest.Server
	colAID int64
	shot18 int64
	v1ID   int64
	v2ID   int64
	v1SHA  string
	v2SHA  string
}

func writeSynthJPEG(t *testing.T, path string, w, h int, c color.RGBA) {
	t.Helper()
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatalf("mkdir %s: %v", path, err)
	}
	img := image.NewRGBA(image.Rect(0, 0, w, h))
	for y := 0; y < h; y++ {
		for x := 0; x < w; x++ {
			img.SetRGBA(x, y, color.RGBA{
				R: uint8((int(c.R) + x/4) % 256),
				G: uint8((int(c.G) + y/4) % 256),
				B: c.B,
				A: 255,
			})
		}
	}
	f, err := os.OpenFile(path, os.O_CREATE|os.O_WRONLY|os.O_TRUNC, 0o644)
	if err != nil {
		t.Fatalf("open %s: %v", path, err)
	}
	if err := jpeg.Encode(f, img, &jpeg.Options{Quality: 85}); err != nil {
		t.Fatalf("encode %s: %v", path, err)
	}
	if err := f.Close(); err != nil {
		t.Fatalf("close %s: %v", path, err)
	}
}

func writeSynthXMP(t *testing.T, photoPath string, tags ...string) {
	t.Helper()
	var items strings.Builder
	for _, tg := range tags {
		fmt.Fprintf(&items, "<rdf:li>%s</rdf:li>", tg)
	}
	xmp := fmt.Sprintf(`<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
  <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
    <rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:dc="http://purl.org/dc/elements/1.1/">
      <xmp:CreatorTool>Archivista</xmp:CreatorTool>
      <dc:subject><rdf:Bag>%s</rdf:Bag></dc:subject>
    </rdf:Description>
  </rdf:RDF>
</x:xmpmeta>`, items.String())
	if err := os.WriteFile(photoPath+".xmp", []byte(xmp), 0o644); err != nil {
		t.Fatalf("write xmp: %v", err)
	}
}

func setupStageBEnv(t *testing.T, withV2 bool) *testEnv {
	t.Helper()
	tmp := t.TempDir()
	photos := filepath.Join(tmp, "photos")
	dbPath := filepath.Join(tmp, "catalog", "archivista.db")
	cache := filepath.Join(tmp, "previews")

	// 12 distinct photos across two rolls + digital origin + one scan-only shot.
	p18v1 := filepath.Join(photos, "R01_2024_Mare", "sviluppate", "IMG_0018.jpg")
	writeSynthJPEG(t, p18v1, 900, 600, color.RGBA{120, 120, 120, 255})
	writeSynthXMP(t, p18v1, "mare", "nebbia")

	if withV2 {
		p18v2 := filepath.Join(photos, "R01_2024_Mare", "sviluppate", "IMG_0018_v2.jpg")
		writeSynthJPEG(t, p18v2, 900, 600, color.RGBA{20, 120, 210, 255})
		writeSynthXMP(t, p18v2, "mare", "colore")
	}

	for i := 1; i <= 10; i++ {
		dir := "R01_2024_Mare/sviluppate"
		tags := []string{"mare", "orizzonte"}
		w, h := 900, 600
		if i > 5 {
			dir = "D01_2025_Citta/sviluppate"
			tags = []string{"strada", "notte"}
			w, h = 600, 900
		}
		p := filepath.Join(photos, filepath.FromSlash(dir), fmt.Sprintf("P_%02d.jpg", i))
		writeSynthJPEG(t, p, w, h, color.RGBA{uint8(i * 20), uint8(80 + i*10), uint8(200 - i*12), 255})
		writeSynthXMP(t, p, tags...)
	}

	// Scan-only original in R02 (no developed JPG).
	scanPath := filepath.Join(photos, "R02_2023_Analogico", "scansione", "NEG_01.tif")
	if err := os.MkdirAll(filepath.Dir(scanPath), 0o755); err != nil {
		t.Fatalf("mkdir scan: %v", err)
	}
	minTIFF := []byte{'I', 'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x00, 0x01, 4, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0}
	if err := os.WriteFile(scanPath, minTIFF, 0o644); err != nil {
		t.Fatalf("write tiff: %v", err)
	}

	store, err := core.OpenStore(dbPath)
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
	}
	rep, err := core.ScanInventory(photos)
	if err != nil {
		t.Fatalf("ScanInventory: %v", err)
	}
	const t0 int64 = 1_735_800_000_000_000_000
	if _, err := core.SyncInventoryToCatalog(store, rep, t0); err != nil {
		t.Fatalf("SyncInventoryToCatalog: %v", err)
	}

	var v1SHA, v2SHA string
	for _, f := range rep.Files {
		if f.Name == "IMG_0018.jpg" {
			v1SHA = f.SHA256
		}
		if f.Name == "IMG_0018_v2.jpg" {
			v2SHA = f.SHA256
		}
	}
	v1Row, ok, err := store.VersionByContentSHA(v1SHA)
	if err != nil || !ok {
		t.Fatalf("v1 version lookup failed: %v", err)
	}
	colA, err := store.CreateCollection("Raccolta A", t0+1)
	if err != nil {
		t.Fatalf("CreateCollection: %v", err)
	}
	if _, err := store.AddToCollection(colA, v1Row.ShotID, v1Row.ID); err != nil {
		t.Fatalf("AddToCollection v1: %v", err)
	}
	if _, err := store.SaveUncertainNote("shot", fmt.Sprintf("%d", v1Row.ShotID), "year", "2023 o 2024", "note", t0+2); err != nil {
		t.Fatalf("SaveUncertainNote: %v", err)
	}

	var v2ID int64
	if withV2 && v2SHA != "" {
		links, err := store.LineageLinksByStatus("proposed")
		if err != nil {
			t.Fatalf("LineageLinksByStatus: %v", err)
		}
		for _, l := range links {
			if l.ParentSHA256 == v1SHA && l.ChildSHA256 == v2SHA {
				if _, err := core.ConfirmLineage(store, l.ID, t0+3); err != nil {
					t.Fatalf("ConfirmLineage v2: %v", err)
				}
			}
		}
		v2Row, ok, err := store.VersionByContentSHA(v2SHA)
		if err != nil || !ok {
			t.Fatalf("v2 lookup failed")
		}
		v2ID = v2Row.ID
	}

	srv, err := NewServer(Config{
		Store:           store,
		PhotoRootDir:    photos,
		PreviewCacheDir: cache,
	})
	if err != nil {
		t.Fatalf("NewServer: %v", err)
	}
	if err := srv.PrewarmPreviews(context.Background()); err != nil {
		t.Fatalf("PrewarmPreviews: %v", err)
	}
	ts := httptest.NewServer(srv.Handler())

	env := &testEnv{
		root:   tmp,
		photos: photos,
		dbPath: dbPath,
		cache:  cache,
		store:  store,
		srv:    srv,
		ts:     ts,
		colAID: colA,
		shot18: v1Row.ShotID,
		v1ID:   v1Row.ID,
		v2ID:   v2ID,
		v1SHA:  v1SHA,
		v2SHA:  v2SHA,
	}
	t.Cleanup(func() {
		srv.CloseEvents()
		ts.Close()
		if cerr := store.Close(); cerr != nil {
			t.Errorf("close store: %v", cerr)
		}
	})
	return env
}

func doJSON(t *testing.T, method, url string, body any, dst any) int {
	t.Helper()
	var buf bytes.Buffer
	if body != nil {
		if err := json.NewEncoder(&buf).Encode(body); err != nil {
			t.Fatalf("encode %s: %v", url, err)
		}
	}
	req, err := http.NewRequest(method, url, &buf)
	if err != nil {
		t.Fatalf("new req: %v", err)
	}
	if body != nil {
		req.Header.Set("Content-Type", "application/json")
	}
	res, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatalf("http %s %s: %v", method, url, err)
	}
	defer func() {
		if cerr := res.Body.Close(); cerr != nil {
			t.Errorf("close body: %v", cerr)
		}
	}()
	if dst != nil {
		if err := json.NewDecoder(res.Body).Decode(dst); err != nil {
			t.Fatalf("decode %s %s (status=%d): %v", method, url, res.StatusCode, err)
		}
	}
	return res.StatusCode
}

func TestProva44_EsploraPianoLayerBussolaRamiArchivio(t *testing.T) {
	env := setupStageBEnv(t, true)

	// Random toroidal plane: every latest developed photo appears exactly once (D185, D186, D204).
	var plane PlaneResponse
	code := doJSON(t, "GET", env.ts.URL+"/api/explore/plane?seed=42", nil, &plane)
	if code != 200 || plane.Total != 11 || plane.Gap != 3 {
		t.Fatalf("unexpected plane: code=%d total=%d gap=%v", code, plane.Total, plane.Gap)
	}
	seen := make(map[int64]bool)
	for _, tl := range plane.Tiles {
		if seen[tl.ShotID] {
			t.Fatalf("duplicate shot %d on random plane", tl.ShotID)
		}
		seen[tl.ShotID] = true
		if tl.ShotID == env.shot18 && tl.VersionNum != 2 {
			t.Fatalf("D204 violated: shot 18 must show v.2 on Explore, got v.%d", tl.VersionNum)
		}
	}

	// Associative layer centered at shot18 with default D189 compass and custom override.
	var layer LayerResponse
	code = doJSON(t, "GET", fmt.Sprintf("%s/api/explore/layer?anchor=%d", env.ts.URL, env.shot18), nil, &layer)
	if code != 200 || layer.AnchorShotID != env.shot18 || layer.Compass.North != "Affinità visiva" || layer.Compass.East != "Contrasto concettuale" {
		t.Fatalf("unexpected layer: code=%d layer=%+v", code, layer)
	}
	if layer.Tiles[0].X != 0 || layer.Tiles[0].Y != 0 || !layer.Tiles[0].IsAnchor {
		t.Fatalf("anchor must sit at (0,0): %+v", layer.Tiles[0])
	}

	// Archive groups include scan-only roll R02 (D206).
	var groups struct {
		Groups []core.ArchiveGroupRow `json:"groups"`
	}
	code = doJSON(t, "GET", env.ts.URL+"/api/archive/groups", nil, &groups)
	if code != 200 || len(groups.Groups) < 3 {
		t.Fatalf("expected >= 3 archive groups including scan-only R02: %+v", groups)
	}
	foundR02 := false
	for _, g := range groups.Groups {
		if strings.Contains(g.OriginLabel, "R02_2023_Analogico") && g.UndevelopedCount == 1 {
			foundR02 = true
		}
	}
	if !foundR02 {
		t.Fatalf("R02 scan-only group missing or wrong undeveloped count: %+v", groups.Groups)
	}

	// Shot biography returns pinned v.1 in Raccolta A while newer v.2 exists (D209).
	var bio core.ShotBiographyRow
	code = doJSON(t, "GET", fmt.Sprintf("%s/api/shots/%d/biography", env.ts.URL, env.shot18), nil, &bio)
	if code != 200 || len(bio.Collections) != 1 || bio.Collections[0].VersionNum != 1 || !bio.Collections[0].HasNewerVersion {
		t.Fatalf("unexpected biography: code=%d bio=%+v", code, bio)
	}
}

func TestProva45_RicercaVincoliIndiziZeroRisultati(t *testing.T) {
	env := setupStageBEnv(t, true)

	// Natural language translation keeps unmatched terms without mutating dictionary (D211, D212).
	var tr core.QueryTranslation
	code := doJSON(t, "POST", env.ts.URL+"/api/search/translate", map[string]string{
		"phrase": "mare 2024 astronave",
	}, &tr)
	if code != 200 || len(tr.ProposedCriteria) < 2 || len(tr.UnmatchedTerms) != 1 || tr.UnmatchedTerms[0].Term != "astronave" {
		t.Fatalf("unexpected translation: code=%d tr=%+v", code, tr)
	}

	// Uncertain note 2023 on shot18 still matches strict year search with matched_uncertain=true (D235).
	var uncRes core.SearchResponse
	code = doJSON(t, "POST", env.ts.URL+"/api/search", map[string]any{
		"criteria": []core.SearchCriterion{
			{ID: "c1", Field: "tag", Value: "mare", Mode: "strict"},
			{ID: "c2", Field: "year", Value: "2023", Mode: "strict"},
		},
	}, &uncRes)
	if code != 200 || len(uncRes.Results) == 0 || !uncRes.Results[0].MatchedUncertain {
		t.Fatalf("D235 uncertain year search failed: code=%d res=%+v", code, uncRes)
	}

	// Zero results must explain blocking criteria (D244).
	var zeroRes core.SearchResponse
	code = doJSON(t, "POST", env.ts.URL+"/api/search", map[string]any{
		"criteria": []core.SearchCriterion{
			{ID: "c1", Field: "tag", Value: "mare", Mode: "strict"},
			{ID: "c2", Field: "tag", Value: "notte", Mode: "strict"},
		},
	}, &zeroRes)
	if code != 200 || len(zeroRes.Results) != 0 || len(zeroRes.BlockingCriteria) != 2 {
		t.Fatalf("D244 zero-results explanation failed: code=%d res=%+v", code, zeroRes)
	}

	// Relaxing "notte" to hint yields results again (D213).
	var relaxed core.SearchResponse
	code = doJSON(t, "POST", env.ts.URL+"/api/search", map[string]any{
		"criteria": []core.SearchCriterion{
			{ID: "c1", Field: "tag", Value: "mare", Mode: "strict"},
			{ID: "c2", Field: "tag", Value: "notte", Mode: "hint"},
		},
	}, &relaxed)
	if code != 200 || len(relaxed.Results) == 0 {
		t.Fatalf("D213 relaxing criterion to hint should yield results: %+v", relaxed)
	}
}

func TestProva46_CarrelloUnicitaFlagParzialeNuovoGiroPreparazioneBozza(t *testing.T) {
	env := setupStageBEnv(t, true)
	var plane PlaneResponse
	doJSON(t, "GET", env.ts.URL+"/api/explore/plane?seed=7", nil, &plane)
	if len(plane.Tiles) < 4 {
		t.Fatalf("need at least 4 tiles")
	}

	// Add first tile twice -> second must report already_in_cart (D239).
	t0, t1, t2 := plane.Tiles[0], plane.Tiles[1], plane.Tiles[2]
	var add1, addDup struct {
		Status string       `json:"status"`
		State  SessionState `json:"state"`
	}
	if code := doJSON(t, "POST", env.ts.URL+"/api/cart/items", CartItem{ShotID: t0.ShotID, VersionID: t0.VersionID, VersionNum: t0.VersionNum, ContentSHA256: t0.ContentSHA256}, &add1); code != 201 || add1.Status != "added" {
		t.Fatalf("first add failed: %d %+v", code, add1)
	}
	if code := doJSON(t, "POST", env.ts.URL+"/api/cart/items", CartItem{ShotID: t0.ShotID, VersionID: t0.VersionID, VersionNum: t0.VersionNum, ContentSHA256: t0.ContentSHA256}, &addDup); code != 200 || addDup.Status != "already_in_cart" {
		t.Fatalf("D239 duplicate add failed: %d %+v", code, addDup)
	}
	doJSON(t, "POST", env.ts.URL+"/api/cart/items", CartItem{ShotID: t1.ShotID, VersionID: t1.VersionID, VersionNum: t1.VersionNum, ContentSHA256: t1.ContentSHA256}, nil)
	doJSON(t, "POST", env.ts.URL+"/api/cart/items", CartItem{ShotID: t2.ShotID, VersionID: t2.VersionID, VersionNum: t2.VersionNum, ContentSHA256: t2.ContentSHA256}, nil)

	// Flag and visit -> stays visible with Visited=true (D245).
	doJSON(t, "POST", env.ts.URL+"/api/cart/flags", map[string]any{"shot_id": t1.ShotID, "content_sha256": t1.ContentSHA256}, nil)
	var visited SessionState
	doJSON(t, "PATCH", fmt.Sprintf("%s/api/cart/flags/%d/visit", env.ts.URL, t1.ShotID), nil, &visited)
	if len(visited.Flags) != 1 || !visited.Flags[0].Visited {
		t.Fatalf("D245 flag visited failed: %+v", visited.Flags)
	}

	// Update Preparation layout for t0, then partial save of 2 out of 3 into new Collection (D223, D258).
	doJSON(t, "PATCH", fmt.Sprintf("%s/api/cart/items/%d/layout", env.ts.URL, t0.ShotID), map[string]any{"pos_x": 140, "pos_y": -60, "scale": 1.25}, nil)
	var saveResp struct {
		CollectionID int64        `json:"collection_id"`
		State        SessionState `json:"state"`
	}
	code := doJSON(t, "POST", env.ts.URL+"/api/cart/save", map[string]any{
		"new_collection_name": "Nuova Selezione",
		"selected_shot_ids":   []int64{t0.ShotID, t1.ShotID},
		"preserve_layout":     true,
	}, &saveResp)
	if code != 200 || len(saveResp.State.Cart) != 0 {
		t.Fatalf("D223 partial save must empty entire cart: code=%d cart=%d", code, len(saveResp.State.Cart))
	}

	// Verify saved Collection has 2 items and preserved t0 layout (D258).
	var col core.CollectionSummary
	doJSON(t, "GET", fmt.Sprintf("%s/api/collections/%d", env.ts.URL, saveResp.CollectionID), nil, &col)
	if col.ItemCount != 2 || col.Items[0].PosX != 140 || col.Items[0].Scale != 1.25 {
		t.Fatalf("D258 layout preservation failed: %+v", col)
	}

	// Create independent Draft from Collection, then remove item from Collection -> Draft untouched (D260).
	var draft core.DraftSummary
	doJSON(t, "POST", env.ts.URL+"/api/drafts", map[string]any{
		"name":                 "Bozza Indipendente",
		"source_collection_id": col.ID,
		"keep_layout":          true,
	}, &draft)
	doJSON(t, "DELETE", fmt.Sprintf("%s/api/collections/%d/items/%d", env.ts.URL, col.ID, t0.ShotID), nil, nil)
	var draftAfter core.DraftSummary
	doJSON(t, "GET", fmt.Sprintf("%s/api/drafts/%d", env.ts.URL, draft.ID), nil, &draftAfter)
	if draftAfter.ItemCount != 2 {
		t.Fatalf("D260 draft must remain independent after Collection edit: %+v", draftAfter)
	}

	// New random tour clears Cart and Flags (D280).
	doJSON(t, "POST", env.ts.URL+"/api/cart/items", CartItem{ShotID: t2.ShotID, VersionID: t2.VersionID, ContentSHA256: t2.ContentSHA256}, nil)
	var resetState SessionState
	doJSON(t, "POST", env.ts.URL+"/api/cart/new-tour", map[string]any{"seed": 999}, &resetState)
	if len(resetState.Cart) != 0 || len(resetState.Flags) != 0 || resetState.Seed != 999 {
		t.Fatalf("D280 new tour must clear Cart and Flags: %+v", resetState)
	}
}

func TestProva410_MediaOsRootETagSSE(t *testing.T) {
	env := setupStageBEnv(t, false)

	// Path traversal rejected safely.
	for _, bad := range []string{"..%2f..%2fetc%2fpasswd", "not-a-sha", strings.Repeat("Z", 64)} {
		res, err := http.Get(env.ts.URL + "/api/preview/" + bad)
		if err != nil {
			t.Fatalf("get bad sha: %v", err)
		}
		if err := res.Body.Close(); err != nil {
			t.Fatalf("close body: %v", err)
		}
		if res.StatusCode != http.StatusBadRequest {
			t.Fatalf("expected 400 for %q, got %d", bad, res.StatusCode)
		}
	}

	// ETag + 304 Not Modified on /api/preview/{sha256}.
	res, err := http.Get(env.ts.URL + "/api/preview/" + env.v1SHA)
	if err != nil {
		t.Fatalf("get preview: %v", err)
	}
	etag := res.Header.Get("ETag")
	cc := res.Header.Get("Cache-Control")
	if err := res.Body.Close(); err != nil {
		t.Fatalf("close body: %v", err)
	}
	if res.StatusCode != 200 || etag == "" || !strings.Contains(cc, "immutable") {
		t.Fatalf("missing ETag/Cache-Control: status=%d etag=%q cc=%q", res.StatusCode, etag, cc)
	}
	req304, err := http.NewRequest("GET", env.ts.URL+"/api/preview/"+env.v1SHA, nil)
	if err != nil {
		t.Fatalf("new req: %v", err)
	}
	req304.Header.Set("If-None-Match", etag)
	res304, err := http.DefaultClient.Do(req304)
	if err != nil {
		t.Fatalf("do 304: %v", err)
	}
	if err := res304.Body.Close(); err != nil {
		t.Fatalf("close 304: %v", err)
	}
	if res304.StatusCode != http.StatusNotModified {
		t.Fatalf("expected 304, got %d", res304.StatusCode)
	}

	// SSE stream delivers ready and published events.
	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Second)
	defer cancel()
	sseReq, err := http.NewRequestWithContext(ctx, "GET", env.ts.URL+"/api/events", nil)
	if err != nil {
		t.Fatalf("new sse req: %v", err)
	}
	sseRes, err := http.DefaultClient.Do(sseReq)
	if err != nil {
		t.Fatalf("do sse: %v", err)
	}
	defer func() {
		if cerr := sseRes.Body.Close(); cerr != nil {
			t.Errorf("close sse: %v", cerr)
		}
	}()
	scanner := bufio.NewScanner(sseRes.Body)
	if !scanner.Scan() || !strings.Contains(scanner.Text(), "event: ready") {
		t.Fatalf("expected ready SSE event, got %q", scanner.Text())
	}
	env.srv.Events().Publish("version_analyzed", map[string]any{"shot_id": env.shot18})
	sawEvent := false
	for scanner.Scan() {
		if strings.Contains(scanner.Text(), "event: version_analyzed") {
			sawEvent = true
			break
		}
	}
	if !sawEvent {
		t.Fatalf("did not receive published SSE event")
	}
}

func TestProva411_ModalitaOfflineAnteprimeLocali(t *testing.T) {
	env := setupStageBEnv(t, false)
	env.srv.Media().SetForcedOffline(true)

	var health map[string]any
	doJSON(t, "GET", env.ts.URL+"/api/health", nil, &health)
	if health["disk_online"] != false {
		t.Fatalf("expected disk_online=false, got %+v", health)
	}

	// Preview must still return 200 OK from local cache (D265).
	pRes, err := http.Get(env.ts.URL + "/api/preview/" + env.v1SHA)
	if err != nil {
		t.Fatalf("get offline preview: %v", err)
	}
	if err := pRes.Body.Close(); err != nil {
		t.Fatalf("close preview: %v", err)
	}
	if pRes.StatusCode != 200 {
		t.Fatalf("offline preview must succeed, got %d", pRes.StatusCode)
	}

	// Original media must return 503 disk_offline with preview_available=true.
	var mErr map[string]any
	code := doJSON(t, "GET", env.ts.URL+"/api/media/"+env.v1SHA, nil, &mErr)
	if code != http.StatusServiceUnavailable || mErr["error"] != "disk_offline" || mErr["preview_available"] != true {
		t.Fatalf("unexpected offline media response: code=%d body=%+v", code, mErr)
	}
}

func TestProva412_Foto18ConflittoCrashOfflineRecovery(t *testing.T) {
	// Step 1: Raccolta A has v.1 B&W of shot 18.
	env := setupStageBEnv(t, false)

	// Step 2: While exploring, v.2 color arrives and is linked as latest developed version.
	p18v2 := filepath.Join(env.photos, "R01_2024_Mare", "sviluppate", "IMG_0018_v2.jpg")
	writeSynthJPEG(t, p18v2, 900, 600, color.RGBA{18, 128, 224, 255})
	writeSynthXMP(t, p18v2, "mare", "colore")
	rep2, err := core.ScanInventory(env.photos)
	if err != nil {
		t.Fatalf("rescan: %v", err)
	}
	if _, err := core.SyncInventoryToCatalog(env.store, rep2, 1_735_800_010_000_000_000); err != nil {
		t.Fatalf("resync: %v", err)
	}
	var v2SHA string
	for _, f := range rep2.Files {
		if f.Name == "IMG_0018_v2.jpg" {
			v2SHA = f.SHA256
		}
	}
	links, err := env.store.LineageLinksByStatus("proposed")
	if err != nil {
		t.Fatalf("proposed: %v", err)
	}
	for _, l := range links {
		if l.ParentSHA256 == env.v1SHA && l.ChildSHA256 == v2SHA {
			if _, err := core.ConfirmLineage(env.store, l.ID, 1_735_800_011_000_000_000); err != nil {
				t.Fatalf("ConfirmLineage v2: %v", err)
			}
		}
	}
	v2Row, ok, err := env.store.VersionByContentSHA(v2SHA)
	if err != nil || !ok {
		t.Fatalf("v2 lookup failed")
	}
	if err := env.srv.PrewarmPreviews(context.Background()); err != nil {
		t.Fatalf("prewarm v2: %v", err)
	}

	// Step 3: Collect v.2 + 7 other photos (total 8) with a branch and a flag.
	var plane PlaneResponse
	doJSON(t, "GET", env.ts.URL+"/api/explore/plane?seed=18", nil, &plane)
	var extraShot int64
	addedCount := 0
	for _, tl := range plane.Tiles {
		if tl.ShotID == env.shot18 {
			doJSON(t, "POST", env.ts.URL+"/api/cart/items", CartItem{
				ShotID: env.shot18, VersionID: v2Row.ID, VersionNum: 2, ContentSHA256: v2SHA,
				Encounter: EncounterInfo{BranchID: "layer-a", PanX: 42, PanY: -18, Zoom: 1.3, NeighborShotIDs: []int64{1, 2, 3}},
			}, nil)
			addedCount++
			break
		}
	}
	for _, tl := range plane.Tiles {
		if tl.ShotID == env.shot18 {
			continue
		}
		if extraShot == 0 {
			extraShot = tl.ShotID
		}
		doJSON(t, "POST", env.ts.URL+"/api/cart/items", CartItem{
			ShotID: tl.ShotID, VersionID: tl.VersionID, VersionNum: tl.VersionNum, ContentSHA256: tl.ContentSHA256,
		}, nil)
		addedCount++
		if addedCount == 8 {
			break
		}
	}
	if addedCount != 8 {
		t.Fatalf("expected 8 collected photos, got %d", addedCount)
	}
	doJSON(t, "POST", env.ts.URL+"/api/cart/flags", map[string]any{"shot_id": extraShot, "content_sha256": v2SHA}, nil)

	// Step 4: Save 2 photos including v.2 into Raccolta A -> 409 version_conflict (D277).
	var conflictBody map[string]any
	code := doJSON(t, "POST", env.ts.URL+"/api/cart/save", map[string]any{
		"collection_id":     env.colAID,
		"selected_shot_ids": []int64{env.shot18, extraShot},
	}, &conflictBody)
	if code != http.StatusConflict || conflictBody["error"] != "version_conflict" {
		t.Fatalf("expected 409 version_conflict, got %d %+v", code, conflictBody)
	}

	// Step 5: Simulate unexpected crash during save with resolution="replace" (no clean shutdown!).
	env.srv.Session().SetSaveFailpoint(true)
	code = doJSON(t, "POST", env.ts.URL+"/api/cart/save", map[string]any{
		"collection_id":     env.colAID,
		"selected_shot_ids": []int64{env.shot18, extraShot},
		"resolutions":       map[int64]string{env.shot18: "replace"},
	}, nil)
	if code != http.StatusInternalServerError {
		t.Fatalf("expected 500 simulated crash, got %d", code)
	}

	// Verify v.1 inside Raccolta A is completely intact after rolled-back crash.
	var colAfterCrash core.CollectionSummary
	doJSON(t, "GET", fmt.Sprintf("%s/api/collections/%d", env.ts.URL, env.colAID), nil, &colAfterCrash)
	if colAfterCrash.ItemCount != 1 || colAfterCrash.Items[0].VersionID != env.v1ID {
		t.Fatalf("v.1 corrupted after crash: %+v", colAfterCrash)
	}

	// Step 6: Reopen server with disk disconnected (D265, D267).
	env.srv.CloseEvents()
	env.ts.Close()
	if err := env.store.Close(); err != nil {
		t.Fatalf("close before reopen: %v", err)
	}

	missingDisk := filepath.Join(env.root, "disk_unmounted")
	store2, err := core.OpenStore(env.dbPath)
	if err != nil {
		t.Fatalf("reopen store: %v", err)
	}
	srv2, err := NewServer(Config{Store: store2, PhotoRootDir: missingDisk, PreviewCacheDir: env.cache})
	if err != nil {
		t.Fatalf("reopen server: %v", err)
	}
	ts2 := httptest.NewServer(srv2.Handler())
	defer func() {
		srv2.CloseEvents()
		ts2.Close()
		if cerr := store2.Close(); cerr != nil {
			t.Errorf("close store2: %v", cerr)
		}
	}()

	// Reassign cleanup-safe references for checking recovered state.
	var rec RecoveryInfo
	doJSON(t, "GET", ts2.URL+"/api/recovery", nil, &rec)
	if !rec.HasRecovery || rec.Session == nil || len(rec.Session.Cart) != 8 || len(rec.Session.Flags) != 1 || rec.PendingSave == nil {
		t.Fatalf("D267 recovery missing expected state: %+v", rec)
	}

	// Previews still work offline!
	pRes, err := http.Get(ts2.URL + "/api/preview/" + v2SHA)
	if err != nil {
		t.Fatalf("preview offline after reopen: %v", err)
	}
	if err := pRes.Body.Close(); err != nil {
		t.Fatalf("close preview: %v", err)
	}
	if pRes.StatusCode != 200 {
		t.Fatalf("expected 200 offline preview after crash reopen, got %d", pRes.StatusCode)
	}

	// Restore crashed session, then resolve conflict explicitly (keep v.1) and save 2 photos -> Cart empties completely (D223).
	doJSON(t, "POST", ts2.URL+"/api/recovery/restore", nil, nil)
	var okSave struct {
		State SessionState `json:"state"`
	}
	code = doJSON(t, "POST", ts2.URL+"/api/cart/save", map[string]any{
		"collection_id":     env.colAID,
		"selected_shot_ids": []int64{env.shot18, extraShot},
		"resolutions":       map[int64]string{env.shot18: "keep"},
	}, &okSave)
	if code != 200 || len(okSave.State.Cart) != 0 {
		t.Fatalf("expected resolved partial save to clear Cart: code=%d cart=%d", code, len(okSave.State.Cart))
	}
	var colFinal core.CollectionSummary
	doJSON(t, "GET", fmt.Sprintf("%s/api/collections/%d", ts2.URL, env.colAID), nil, &colFinal)
	if colFinal.ItemCount != 2 {
		t.Fatalf("expected 2 items in Raccolta A (kept v.1 + extra), got %+v", colFinal)
	}
	keptV1 := false
	for _, it := range colFinal.Items {
		if it.ShotID == env.shot18 && it.VersionID == env.v1ID {
			keptV1 = true
		}
	}
	if !keptV1 {
		t.Fatalf("expected v.1 kept in Raccolta A: %+v", colFinal.Items)
	}

	// Counter-check: voluntary clean shutdown must NOT leave pending crash recovery (D215, D267).
	if err := store2.MarkCleanShutdown(time.Now().UnixNano()); err != nil {
		t.Fatalf("MarkCleanShutdown: %v", err)
	}
	_, _, hasRec, err := store2.PendingCrashRecovery()
	if err != nil || hasRec {
		t.Fatalf("expected no recovery after clean shutdown, got hasRec=%v err=%v", hasRec, err)
	}
	// Replace env pointers so t.Cleanup doesn't double-close original closed store.
	env.store, err = core.OpenStore(filepath.Join(env.root, "dummy_cleanup.db"))
	if err != nil {
		t.Fatalf("open dummy cleanup store: %v", err)
	}
}
