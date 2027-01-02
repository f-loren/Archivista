package httpapi

import (
	"hash/fnv"
	"math"
	"math/rand/v2"
	"sort"
	"strings"

	"github.com/f-loren/Archivista/internal/core"
)

const collageGap = 3.0 // D186: 2-4 px gap

// CompassConfig stores axis labels for associative layers (D189).
type CompassConfig struct {
	North string `json:"north"`
	South string `json:"south"`
	West  string `json:"west"`
	East  string `json:"east"`
}

// DefaultCompass returns the canonical D189 compass axes.
func DefaultCompass() CompassConfig {
	return CompassConfig{
		North: "Affinità visiva",
		South: "Contrasto visivo",
		West:  "Affinità concettuale",
		East:  "Contrasto concettuale",
	}
}

func normalizeCompass(c CompassConfig) CompassConfig {
	def := DefaultCompass()
	if strings.TrimSpace(c.North) == "" {
		c.North = def.North
	}
	if strings.TrimSpace(c.South) == "" {
		c.South = def.South
	}
	if strings.TrimSpace(c.West) == "" {
		c.West = def.West
	}
	if strings.TrimSpace(c.East) == "" {
		c.East = def.East
	}
	return c
}

// ExploreTile represents a single photo tile placed on the plane or associative layer.
type ExploreTile struct {
	ShotID          int64        `json:"shot_id"`
	VersionID       int64        `json:"version_id"`
	VersionNum      int          `json:"version_num"`
	ContentSHA256   string       `json:"content_sha256"`
	FileName        string       `json:"file_name"`
	OriginKind      string       `json:"origin_kind"`
	OriginLabel     string       `json:"origin_label"`
	CaptureDateExif string       `json:"capture_date_exif"`
	CameraModel     string       `json:"camera_model"`
	FolderYears     []int        `json:"folder_years"`
	XmpSubjects     []string     `json:"xmp_subjects"`
	VersionCount    int          `json:"version_count"`
	HasOriginal     bool         `json:"has_original"`
	X               float64      `json:"x"` // center X
	Y               float64      `json:"y"` // center Y
	W               float64      `json:"w"`
	H               float64      `json:"h"`
	Aspect          float64      `json:"aspect"`
	IsAnchor        bool         `json:"is_anchor,omitempty"`
	Distance        float64      `json:"distance"`
	VisualScore     float64      `json:"visual_score,omitempty"`
	ConceptScore    float64      `json:"concept_score,omitempty"`
	Notes           []core.NoteRow `json:"notes"`
}

// PlaneResponse describes the toroidal continuous random collage (D185, D186).
type PlaneResponse struct {
	Kind        string        `json:"kind"` // "random"
	Seed        uint64        `json:"seed"`
	WorldWidth  float64       `json:"world_width"`
	WorldHeight float64       `json:"world_height"`
	Gap         float64       `json:"gap"`
	Total       int           `json:"total"`
	Tiles       []ExploreTile `json:"tiles"`
}

// LayerResponse describes an associative layer centered on anchor_shot_id (D187-D190, D242).
type LayerResponse struct {
	Kind         string        `json:"kind"` // "associative"
	AnchorShotID int64         `json:"anchor_shot_id"`
	Compass      CompassConfig `json:"compass"`
	Gap          float64       `json:"gap"`
	Total        int           `json:"total"`
	Tiles        []ExploreTile `json:"tiles"`
}

func safeAspect(w, h int) float64 {
	if w <= 0 || h <= 0 {
		return 1.5
	}
	a := float64(w) / float64(h)
	return max(0.5, min(2.4, a))
}

func tileFromRow(p core.ExplorePhotoRow) ExploreTile {
	return ExploreTile{
		ShotID:          p.ShotID,
		VersionID:       p.VersionID,
		VersionNum:      p.VersionNum,
		ContentSHA256:   p.ContentSHA256,
		FileName:        p.FileName,
		OriginKind:      p.OriginKind,
		OriginLabel:     p.OriginLabel,
		CaptureDateExif: p.CaptureDateExif,
		CameraModel:     p.CameraModel,
		FolderYears:     p.FolderYears,
		XmpSubjects:     p.XmpSubjects,
		VersionCount:    p.VersionCount,
		HasOriginal:     p.HasOriginal,
		Aspect:          safeAspect(p.Width, p.Height),
		Notes:           p.Notes,
	}
}

// BuildRandomPlane packs every latest developed photo exactly once into a dense toroidal collage (D185, D186).
func BuildRandomPlane(photos []core.ExplorePhotoRow, seed uint64) PlaneResponse {
	if len(photos) == 0 {
		return PlaneResponse{Kind: "random", Seed: seed, WorldWidth: 1200, WorldHeight: 720, Gap: collageGap, Tiles: []ExploreTile{}}
	}
	rng := rand.New(rand.NewPCG(seed, seed^0x9e3779b97f4a7c15))
	ordered := make([]core.ExplorePhotoRow, len(photos))
	copy(ordered, photos)
	rng.Shuffle(len(ordered), func(i, j int) {
		ordered[i], ordered[j] = ordered[j], ordered[i]
	})

	// Choose column count close to a 16:10 toroidal canvas without imposing uniform grids.
	cols := max(3, int(math.Round(math.Sqrt(float64(len(ordered))*1.55))))
	if len(ordered) < 6 {
		cols = max(2, len(ordered))
	}

	colWidths := make([]float64, cols)
	colHeights := make([]float64, cols)
	xCursor := 0.0
	colLefts := make([]float64, cols)
	for c := 0; c < cols; c++ {
		// Moderate size variation independent of any rating (D186).
		colWidths[c] = math.Round(250.0 + rng.Float64()*86.0)
		colLefts[c] = xCursor
		xCursor += colWidths[c] + collageGap
	}
	worldW := xCursor

	tiles := make([]ExploreTile, 0, len(ordered))
	for _, p := range ordered {
		// Always place into the shortest column for dense contact-sheet rhythm.
		bestCol := 0
		for c := 1; c < cols; c++ {
			if colHeights[c] < colHeights[bestCol] {
				bestCol = c
			}
		}
		aspect := safeAspect(p.Width, p.Height)
		w := colWidths[bestCol]
		h := math.Round(w / aspect)
		h = max(130.0, min(420.0, h))
		if math.Abs(w/h-aspect) > 0.01 {
			w = math.Round(h * aspect)
			w = min(colWidths[bestCol], max(130.0, w))
		}
		cx := colLefts[bestCol] + colWidths[bestCol]/2.0
		cy := colHeights[bestCol] + h/2.0
		colHeights[bestCol] += h + collageGap

		t := tileFromRow(p)
		t.X = cx
		t.Y = cy
		t.W = w
		t.H = h
		tiles = append(tiles, t)
	}

	worldH := 0.0
	for _, ch := range colHeights {
		if ch > worldH {
			worldH = ch
		}
	}
	if worldH < 480 {
		worldH = 480
	}

	// Center vertical offset per column softly so toroidal wrap has balanced density.
	for i := range tiles {
		tiles[i].X -= worldW / 2.0
		tiles[i].Y -= worldH / 2.0
	}

	return PlaneResponse{
		Kind:        "random",
		Seed:        seed,
		WorldWidth:  worldW,
		WorldHeight: worldH,
		Gap:         collageGap,
		Total:       len(tiles),
		Tiles:       tiles,
	}
}

func featureOrFallback(media *MediaStore, p core.ExplorePhotoRow) VisualFeature {
	if media != nil {
		if f, ok := media.Feature(p.ContentSHA256); ok {
			return f
		}
	}
	h := fnv.New64a()
	if _, err := h.Write([]byte(p.ContentSHA256)); err != nil {
		return VisualFeature{Luma: 0.5, Contrast: 0.4, Aspect: safeAspect(p.Width, p.Height)}
	}
	sum := h.Sum64()
	return VisualFeature{
		Luma:       float64(sum&0xff) / 255.0,
		Contrast:   float64((sum>>8)&0xff) / 255.0,
		Warmth:     (float64((sum>>16)&0xff)/255.0)*2 - 1,
		Saturation: float64((sum>>24)&0xff) / 255.0,
		Aspect:     safeAspect(p.Width, p.Height),
	}
}

func visualAffinity(a, b VisualFeature) float64 {
	dl := math.Abs(a.Luma - b.Luma)
	dc := math.Abs(a.Contrast - b.Contrast)
	dw := math.Abs(a.Warmth-b.Warmth) / 2.0
	ds := math.Abs(a.Saturation - b.Saturation)
	da := math.Min(1, math.Abs(math.Log(max(0.2, a.Aspect)/max(0.2, b.Aspect))))
	dist := 0.28*dl + 0.18*dc + 0.22*dw + 0.18*ds + 0.14*da
	// Map to [-1, +1]: +1 strong affinity, -1 strong visual contrast.
	return max(-1, min(1, 1.0-2.1*dist))
}

func conceptTokens(p core.ExplorePhotoRow) map[string]struct{} {
	set := make(map[string]struct{})
	add := func(s string) {
		f := strings.ToLower(strings.TrimSpace(s))
		if len(f) >= 2 {
			set[f] = struct{}{}
		}
	}
	add(p.OriginLabel)
	add(p.CameraModel)
	if len(p.CaptureDateExif) >= 4 {
		add(p.CaptureDateExif[:4])
	}
	for _, t := range p.XmpSubjects {
		add(t)
	}
	for _, t := range p.FolderTokens {
		add(t)
	}
	for _, n := range p.Notes {
		for _, w := range strings.Fields(n.Value) {
			add(w)
		}
	}
	return set
}

func conceptAffinity(a, b map[string]struct{}) float64 {
	if len(a) == 0 && len(b) == 0 {
		return 0
	}
	inter := 0
	union := len(a)
	for k := range b {
		if _, ok := a[k]; ok {
			inter++
		} else {
			union++
		}
	}
	if union == 0 {
		return 0
	}
	jacc := float64(inter) / float64(union)
	// Map to [-1, +1]: +1 conceptual affinity, -1 conceptual contrast.
	return max(-1, min(1, 2.2*jacc-0.65))
}

// BuildAssociativeLayer places anchorShotID at (0,0) and positions every other photo according
// to visual (North/South) and conceptual (West/East) direction and blended diagonals (D188, D189, D242).
func BuildAssociativeLayer(photos []core.ExplorePhotoRow, media *MediaStore, anchorShotID int64, compass CompassConfig) LayerResponse {
	comp := normalizeCompass(compass)
	if len(photos) == 0 {
		return LayerResponse{Kind: "associative", AnchorShotID: anchorShotID, Compass: comp, Gap: collageGap, Tiles: []ExploreTile{}}
	}
	anchorIdx := 0
	for i, p := range photos {
		if p.ShotID == anchorShotID {
			anchorIdx = i
			break
		}
	}
	anchor := photos[anchorIdx]
	anchorFeat := featureOrFallback(media, anchor)
	anchorTokens := conceptTokens(anchor)

	type rect struct{ x1, y1, x2, y2 float64 }
	placed := make([]rect, 0, len(photos))
	overlaps := func(r rect) bool {
		for _, o := range placed {
			if r.x1 < o.x2+collageGap && r.x2+collageGap > o.x1 && r.y1 < o.y2+collageGap && r.y2+collageGap > o.y1 {
				return true
			}
		}
		return false
	}

	// Anchor sits exactly at center (0, 0).
	aAspect := safeAspect(anchor.Width, anchor.Height)
	aW := 360.0
	aH := math.Round(aW / aAspect)
	if aH > 340 {
		aH = 340
		aW = math.Round(aH * aAspect)
	}
	anchorTile := tileFromRow(anchor)
	anchorTile.X = 0
	anchorTile.Y = 0
	anchorTile.W = aW
	anchorTile.H = aH
	anchorTile.IsAnchor = true
	anchorTile.Distance = 0
	anchorTile.VisualScore = 1
	anchorTile.ConceptScore = 1
	placed = append(placed, rect{-aW / 2, -aH / 2, aW / 2, aH / 2})

	type candidate struct {
		row      core.ExplorePhotoRow
		vis      float64
		con      float64
		strength float64
		angle    float64
	}
	cands := make([]candidate, 0, len(photos)-1)
	for i, p := range photos {
		if i == anchorIdx {
			continue
		}
		vis := visualAffinity(anchorFeat, featureOrFallback(media, p))
		con := conceptAffinity(anchorTokens, conceptTokens(p))
		// North (-Y) = visual affinity, South (+Y) = visual contrast,
		// West (-X) = conceptual affinity, East (+X) = conceptual contrast.
		vecX := -con
		vecY := -vis
		if math.Abs(vecX) < 0.05 && math.Abs(vecY) < 0.05 {
			vecX = math.Cos(float64(p.ShotID) * 1.618)
			vecY = math.Sin(float64(p.ShotID) * 1.618)
		}
		angle := math.Atan2(vecY, vecX)
		strength := min(1.0, math.Hypot(vis, con)/math.Sqrt2)
		cands = append(cands, candidate{row: p, vis: vis, con: con, strength: strength, angle: angle})
	}
	// Place strongest relations closest to center first; weaker ones drift outward (D188, D243).
	sort.Slice(cands, func(i, j int) bool {
		if math.Abs(cands[i].strength-cands[j].strength) > 1e-6 {
			return cands[i].strength > cands[j].strength
		}
		return cands[i].row.ShotID < cands[j].row.ShotID
	})

	tiles := make([]ExploreTile, 0, len(photos))
	tiles = append(tiles, anchorTile)
	for _, c := range cands {
		aspect := safeAspect(c.row.Width, c.row.Height)
		w := 260.0 + c.strength*40.0
		h := math.Round(w / aspect)
		if h > 300 {
			h = 300
			w = math.Round(h * aspect)
		}
		targetR := 240.0 + (1.0-c.strength)*420.0
		var bestX, bestY float64
		found := false
		for step := 0; step < 260 && !found; step++ {
			r := targetR + float64(step/6)*28.0
			angOffset := float64((step%6)-3) * 0.14
			a := c.angle + angOffset
			cx := math.Round(math.Cos(a) * r)
			cy := math.Round(math.Sin(a) * r)
			candRect := rect{cx - w/2, cy - h/2, cx + w/2, cy + h/2}
			if !overlaps(candRect) {
				bestX, bestY = cx, cy
				placed = append(placed, candRect)
				found = true
			}
		}
		if !found {
			bestX = math.Round(math.Cos(c.angle) * (targetR + 600))
			bestY = math.Round(math.Sin(c.angle) * (targetR + 600))
			placed = append(placed, rect{bestX - w/2, bestY - h/2, bestX + w/2, bestY + h/2})
		}

		t := tileFromRow(c.row)
		t.X = bestX
		t.Y = bestY
		t.W = w
		t.H = h
		t.Distance = math.Round(math.Hypot(bestX, bestY))
		t.VisualScore = math.Round(c.vis*100) / 100
		t.ConceptScore = math.Round(c.con*100) / 100
		tiles = append(tiles, t)
	}

	return LayerResponse{
		Kind:         "associative",
		AnchorShotID: anchor.ShotID,
		Compass:      comp,
		Gap:          collageGap,
		Total:        len(tiles),
		Tiles:        tiles,
	}
}
