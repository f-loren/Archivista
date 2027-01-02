package httpapi

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"image"
	"image/color"
	_ "image/jpeg"
	_ "image/png"
	"io"
	"log"
	"math"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"sync"

	"github.com/f-loren/Archivista/internal/core"
	"github.com/f-loren/Archivista/internal/media"
)

var sha256HexRe = regexp.MustCompile(`^[0-9a-f]{64}$`)

// VisualFeature captures a compact, neutral visual signature for associative compass placement.
type VisualFeature struct {
	Luma       float64 `json:"luma"`       // 0..1
	Contrast   float64 `json:"contrast"`   // 0..1
	Warmth     float64 `json:"warmth"`     // -1..1 (R-B)
	Saturation float64 `json:"saturation"` // 0..1
	Aspect     float64 `json:"aspect"`     // w/h
}

// MediaStore serves originals and cached previews safely via os.Root (D265) backed by internal/media.
type MediaStore struct {
	store           *core.Store
	photoRootDir    string
	previewCacheDir string
	proc            *media.Processor

	mu            sync.RWMutex
	forcedOffline bool
	features      map[string]VisualFeature
}

// NewMediaStore initializes a MediaStore using previewCacheDir for offline-ready previews.
func NewMediaStore(store *core.Store, photoRootDir, previewCacheDir string, maxWorkers int) (*MediaStore, error) {
	if err := os.MkdirAll(previewCacheDir, 0o755); err != nil {
		return nil, err
	}
	m := &MediaStore{
		store:           store,
		photoRootDir:    photoRootDir,
		previewCacheDir: previewCacheDir,
		proc:            media.NewProcessor(media.Options{MaxWorkers: maxWorkers}),
		features:        make(map[string]VisualFeature),
	}
	if err := m.loadFeatures(); err != nil {
		return nil, err
	}
	return m, nil
}

// Capabilities returns the detected external/internal media backends.
func (m *MediaStore) Capabilities() media.Capabilities {
	return m.proc.Capabilities()
}

// EnrichMetadata populates EXIF fields for formats outside pure-Go JPEG/TIFF parsing (e.g. HEIC, CR3).
func (m *MediaStore) EnrichMetadata(ctx context.Context, rep *core.InventoryReport) {
	if !m.IsDiskOnline() || !m.proc.Capabilities().ExifTool || rep == nil {
		return
	}
	for i := range rep.Files {
		r := &rep.Files[i]
		if !media.NeedsExternalMetadata(r.Ext) {
			continue
		}
		if r.Exif.DateOriginal != "" && r.Exif.Width > 0 && r.Exif.Height > 0 {
			continue
		}
		fullPath, err := m.safePhotoFullPath(r.RelPath)
		if err != nil {
			continue
		}
		meta, ok, err := m.proc.ExtractMetadata(ctx, fullPath)
		if err != nil || !ok {
			continue
		}
		if r.Exif.Make == "" {
			r.Exif.Make = meta.Make
		}
		if r.Exif.Model == "" {
			r.Exif.Model = meta.Model
		}
		if r.Exif.DateOriginal == "" {
			r.Exif.DateOriginal = meta.DateOriginal
		}
		if r.Exif.ImageUniqueID == "" {
			r.Exif.ImageUniqueID = meta.ImageUniqueID
		}
		if r.Exif.Width == 0 {
			r.Exif.Width = meta.Width
		}
		if r.Exif.Height == 0 {
			r.Exif.Height = meta.Height
		}
		if r.Exif.Orientation == 1 && meta.Orientation >= 1 && meta.Orientation <= 8 {
			r.Exif.Orientation = meta.Orientation
		}
	}
}

func (m *MediaStore) safePhotoFullPath(relPath string) (string, error) {
	if relPath == "" {
		return "", os.ErrNotExist
	}
	cleanRel := filepath.FromSlash(relPath)
	root, err := os.OpenRoot(m.photoRootDir)
	if err != nil {
		return "", err
	}
	f, err := root.Open(cleanRel)
	if err != nil {
		return "", errors.Join(err, root.Close())
	}
	if cerr := errors.Join(f.Close(), root.Close()); cerr != nil {
		return "", cerr
	}
	return filepath.Join(m.photoRootDir, cleanRel), nil
}

// SetForcedOffline simulates a disconnected photo disk for testing and offline UI checks (D265).
func (m *MediaStore) SetForcedOffline(offline bool) {
	m.mu.Lock()
	m.forcedOffline = offline
	m.mu.Unlock()
}

// IsDiskOnline reports whether the original photo root directory is currently accessible.
func (m *MediaStore) IsDiskOnline() bool {
	m.mu.RLock()
	forced := m.forcedOffline
	m.mu.RUnlock()
	if forced || m.photoRootDir == "" {
		return false
	}
	info, err := os.Stat(m.photoRootDir)
	return err == nil && info.IsDir()
}

// Feature returns the cached visual signature for sha256 if available.
func (m *MediaStore) Feature(sha string) (VisualFeature, bool) {
	m.mu.RLock()
	f, ok := m.features[sha]
	m.mu.RUnlock()
	return f, ok
}

func (m *MediaStore) featuresPath() string {
	return filepath.Join(m.previewCacheDir, "features.json")
}

func (m *MediaStore) loadFeatures() error {
	raw, err := os.ReadFile(m.featuresPath())
	if err != nil {
		if os.IsNotExist(err) {
			return nil
		}
		return err
	}
	var loaded map[string]VisualFeature
	if err := json.Unmarshal(raw, &loaded); err != nil {
		return err
	}
	if loaded != nil {
		m.features = loaded
	}
	return nil
}

func (m *MediaStore) saveFeatures() error {
	m.mu.RLock()
	raw, err := json.Marshal(m.features)
	m.mu.RUnlock()
	if err != nil {
		return err
	}
	tmp := m.featuresPath() + ".tmp"
	f, err := os.OpenFile(tmp, os.O_CREATE|os.O_WRONLY|os.O_TRUNC, 0o644)
	if err != nil {
		return err
	}
	if _, err := f.Write(raw); err != nil {
		return errors.Join(err, f.Close(), os.Remove(tmp))
	}
	if err := f.Sync(); err != nil {
		return errors.Join(err, f.Close(), os.Remove(tmp))
	}
	if err := f.Close(); err != nil {
		return errors.Join(err, os.Remove(tmp))
	}
	return os.Rename(tmp, m.featuresPath())
}

// PrewarmPreviews generates local JPEG previews (max 720px) and visual signatures in parallel.
func (m *MediaStore) PrewarmPreviews(ctx context.Context) error {
	if !m.IsDiskOnline() {
		return nil
	}
	photos, err := m.store.ListExplorePhotos()
	if err != nil {
		return err
	}
	workers := max(1, m.proc.MaxWorkers())
	jobs := make(chan core.ExplorePhotoRow, len(photos))
	for _, p := range photos {
		if p.RelPath != "" {
			jobs <- p
		}
	}
	close(jobs)

	var (
		wg      sync.WaitGroup
		mu      sync.Mutex
		updated bool
	)
	for i := 0; i < workers; i++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for p := range jobs {
				if ctx.Err() != nil {
					return
				}
				if _, err := m.EnsurePreview(p.ContentSHA256); err != nil {
					continue
				}
				mu.Lock()
				updated = true
				mu.Unlock()
			}
		}()
	}
	wg.Wait()
	if updated {
		return m.saveFeatures()
	}
	return ctx.Err()
}

// EnsurePreview ensures a cached JPEG preview exists under previewCacheDir/<sha256>.jpg.
func (m *MediaStore) EnsurePreview(sha string) (string, error) {
	if !sha256HexRe.MatchString(sha) {
		return "", errors.New("invalid sha256")
	}
	cacheName := sha + ".jpg"
	cacheRoot, err := os.OpenRoot(m.previewCacheDir)
	if err != nil {
		return "", err
	}
	if info, statErr := cacheRoot.Stat(cacheName); statErr == nil && info.Size() > 0 {
		if cerr := cacheRoot.Close(); cerr != nil {
			return "", cerr
		}
		return cacheName, nil
	}
	if cerr := cacheRoot.Close(); cerr != nil {
		return "", cerr
	}

	if !m.IsDiskOnline() {
		return "", errors.New("disk offline and preview missing")
	}
	relPath, _, _, found, err := m.store.ContentRelPath(sha)
	if err != nil {
		return "", err
	}
	if !found || relPath == "" {
		return "", os.ErrNotExist
	}
	fullSrc, err := m.safePhotoFullPath(relPath)
	if err != nil {
		return "", err
	}
	ori, err := m.store.ContentOrientation(sha)
	if err != nil {
		ori = 1
	}

	dstPath := filepath.Join(m.previewCacheDir, cacheName)
	if _, err := m.proc.GeneratePreview(context.Background(), fullSrc, dstPath, 720, ori); err != nil {
		return "", err
	}

	// Compute visual signature from the generated sRGB preview (works for RAW/HEIC/TIFF too).
	if feat, ferr := computeFeatureFromFile(dstPath); ferr == nil {
		m.mu.Lock()
		m.features[sha] = feat
		m.mu.Unlock()
		if serr := m.saveFeatures(); serr != nil {
			return "", serr
		}
	}
	return cacheName, nil
}

func computeFeatureFromFile(path string) (VisualFeature, error) {
	f, err := os.Open(path)
	if err != nil {
		return VisualFeature{}, err
	}
	img, _, err := image.Decode(f)
	if cerr := f.Close(); err != nil || cerr != nil {
		return VisualFeature{}, errors.Join(err, cerr)
	}
	return computeVisualFeature(img), nil
}

func (m *MediaStore) hasPreviewFile(sha string) bool {
	if !sha256HexRe.MatchString(sha) {
		return false
	}
	root, err := os.OpenRoot(m.previewCacheDir)
	if err != nil {
		return false
	}
	defer func() {
		if cerr := root.Close(); cerr != nil {
			log.Printf("media: close preview cache root: %v", cerr)
		}
	}()
	info, err := root.Stat(sha + ".jpg")
	return err == nil && info.Size() > 0
}

func (m *MediaStore) handlePreview(w http.ResponseWriter, r *http.Request) {
	sha := r.PathValue("sha256")
	if !sha256HexRe.MatchString(sha) {
		writeJSONError(w, http.StatusBadRequest, "invalid_sha256", "Digest SHA-256 non valido")
		return
	}
	etag := `"` + sha + `"`
	if matchETag(r.Header.Get("If-None-Match"), etag) {
		w.Header().Set("ETag", etag)
		w.Header().Set("Cache-Control", "public, max-age=31536000, immutable")
		w.WriteHeader(http.StatusNotModified)
		return
	}

	cacheName := sha + ".jpg"
	cacheRoot, err := os.OpenRoot(m.previewCacheDir)
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "cache_root_error", err.Error())
		return
	}
	f, openErr := cacheRoot.Open(cacheName)
	if openErr != nil {
		if cerr := cacheRoot.Close(); cerr != nil {
			writeJSONError(w, http.StatusInternalServerError, "cache_close_error", cerr.Error())
			return
		}
		if _, eerr := m.EnsurePreview(sha); eerr != nil {
			writeSVGPlaceholder(w, etag, sha)
			return
		}
		cacheRoot, err = os.OpenRoot(m.previewCacheDir)
		if err != nil {
			writeJSONError(w, http.StatusInternalServerError, "cache_root_error", err.Error())
			return
		}
		f, openErr = cacheRoot.Open(cacheName)
		if openErr != nil {
			if cerr := cacheRoot.Close(); cerr != nil {
				writeJSONError(w, http.StatusInternalServerError, "cache_close_error", cerr.Error())
				return
			}
			writeSVGPlaceholder(w, etag, sha)
			return
		}
	}
	defer func() {
		if cerr := errors.Join(f.Close(), cacheRoot.Close()); cerr != nil {
			log.Printf("media: close preview handles: %v", cerr)
		}
	}()

	w.Header().Set("Content-Type", "image/jpeg")
	w.Header().Set("ETag", etag)
	w.Header().Set("Cache-Control", "public, max-age=31536000, immutable")
	w.Header().Set("X-Content-Type-Options", "nosniff")
	if _, err := io.Copy(w, f); err != nil {
		return
	}
}

func (m *MediaStore) handleMedia(w http.ResponseWriter, r *http.Request) {
	sha := r.PathValue("sha256")
	if !sha256HexRe.MatchString(sha) {
		writeJSONError(w, http.StatusBadRequest, "invalid_sha256", "Digest SHA-256 non valido")
		return
	}
	if !m.IsDiskOnline() {
		writeJSON(w, http.StatusServiceUnavailable, map[string]any{
			"error":             "disk_offline",
			"message":           "Disco originali scollegato",
			"preview_available": m.hasPreviewFile(sha),
		})
		return
	}

	etag := `"` + sha + `"`
	if matchETag(r.Header.Get("If-None-Match"), etag) {
		w.Header().Set("ETag", etag)
		w.Header().Set("Cache-Control", "public, max-age=31536000, immutable")
		w.WriteHeader(http.StatusNotModified)
		return
	}

	relPath, ext, _, found, err := m.store.ContentRelPath(sha)
	if err != nil {
		writeJSONError(w, http.StatusInternalServerError, "db_error", err.Error())
		return
	}
	if !found || relPath == "" {
		writeJSONError(w, http.StatusNotFound, "not_found", "File originale non trovato")
		return
	}

	photoRoot, err := os.OpenRoot(m.photoRootDir)
	if err != nil {
		writeJSONError(w, http.StatusServiceUnavailable, "disk_offline", "Radice foto non accessibile")
		return
	}
	f, err := photoRoot.Open(filepath.FromSlash(relPath))
	if err != nil {
		if cerr := photoRoot.Close(); cerr != nil {
			writeJSONError(w, http.StatusInternalServerError, "root_close_error", cerr.Error())
			return
		}
		writeJSONError(w, http.StatusNotFound, "file_missing", "File non raggiungibile su disco")
		return
	}
	defer func() {
		if cerr := errors.Join(f.Close(), photoRoot.Close()); cerr != nil {
			log.Printf("media: close original handles: %v", cerr)
		}
	}()

	contentType := "application/octet-stream"
	switch strings.ToLower(ext) {
	case ".jpg", ".jpeg":
		contentType = "image/jpeg"
	case ".png":
		contentType = "image/png"
	case ".tif", ".tiff":
		contentType = "image/tiff"
	case ".heic":
		contentType = "image/heic"
	case ".heif":
		contentType = "image/heif"
	}

	w.Header().Set("Content-Type", contentType)
	w.Header().Set("ETag", etag)
	w.Header().Set("Cache-Control", "public, max-age=31536000, immutable")
	w.Header().Set("X-Content-Type-Options", "nosniff")
	if _, err := io.Copy(w, f); err != nil {
		return
	}
}

func writeSVGPlaceholder(w http.ResponseWriter, etag, sha string) {
	label := sha
	if len(label) > 8 {
		label = label[:8]
	}
	svg := fmt.Sprintf(`<svg xmlns="http://www.w3.org/2000/svg" width="480" height="320" viewBox="0 0 480 320"><rect width="480" height="320" fill="#121216"/><rect x="16" y="16" width="448" height="288" fill="none" stroke="#3f3f46" stroke-width="1"/><text x="240" y="156" fill="#a1a1aa" font-family="sans-serif" font-size="14" text-anchor="middle">Anteprima originale</text><text x="240" y="180" fill="#71717a" font-family="monospace" font-size="12" text-anchor="middle">%s</text></svg>`, label)
	w.Header().Set("Content-Type", "image/svg+xml; charset=utf-8")
	w.Header().Set("ETag", etag)
	w.Header().Set("Cache-Control", "public, max-age=3600")
	w.Header().Set("X-Preview-Placeholder", "1")
	w.Header().Set("X-Content-Type-Options", "nosniff")
	if _, err := io.WriteString(w, svg); err != nil {
		return
	}
}

func matchETag(header, etag string) bool {
	if header == "" {
		return false
	}
	for _, part := range strings.Split(header, ",") {
		p := strings.TrimSpace(part)
		if p == etag || p == "*" {
			return true
		}
	}
	return false
}

func computeVisualFeature(img image.Image) VisualFeature {
	b := img.Bounds()
	sw, sh := b.Dx(), b.Dy()
	if sw <= 0 || sh <= 0 {
		return VisualFeature{Aspect: 1.5}
	}
	stepX := max(1, sw/24)
	stepY := max(1, sh/24)
	var sumL, sumL2, sumW, sumS float64
	count := 0.0
	for y := b.Min.Y; y < b.Max.Y; y += stepY {
		for x := b.Min.X; x < b.Max.X; x += stepX {
			c := color.RGBAModel.Convert(img.At(x, y)).(color.RGBA)
			r := float64(c.R) / 255.0
			g := float64(c.G) / 255.0
			bl := float64(c.B) / 255.0
			l := 0.2126*r + 0.7152*g + 0.0722*bl
			mx := max(r, max(g, bl))
			mn := min(r, min(g, bl))
			sat := 0.0
			if mx > 0 {
				sat = (mx - mn) / mx
			}
			sumL += l
			sumL2 += l * l
			sumW += r - bl
			sumS += sat
			count++
		}
	}
	if count == 0 {
		return VisualFeature{Aspect: float64(sw) / float64(sh)}
	}
	meanL := sumL / count
	variance := max(0, sumL2/count-meanL*meanL)
	return VisualFeature{
		Luma:       meanL,
		Contrast:   min(1, math.Sqrt(variance)*2.5),
		Warmth:     sumW / count,
		Saturation: sumS / count,
		Aspect:     float64(sw) / float64(sh),
	}
}
