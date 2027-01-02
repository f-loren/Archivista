package media

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"image"
	"image/jpeg"
	_ "image/png"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"time"

	"github.com/f-loren/Archivista/internal/core"
)

// Capabilities reports which external read-only media tools are available in PATH.
type Capabilities struct {
	VipsThumbnail bool `json:"vips_thumbnail"`
	ExifTool      bool `json:"exiftool"`
	LibRaw        bool `json:"libraw"`
	HeifConvert   bool `json:"heif_convert"`
	GoStdlib      bool `json:"go_stdlib"`
}

// Options configures concurrency and per-file timeout for media subprocesses.
type Options struct {
	MaxWorkers  int
	FileTimeout time.Duration
	// DisableExternal forces pure-Go fallback (useful in tests and minimal environments).
	DisableExternal bool
}

// Processor generates local JPEG previews and extracts metadata from RAW/HEIC/TIFF/JPEG
// without ever modifying source files (D99, D134, D158, D276).
type Processor struct {
	caps        Capabilities
	maxWorkers  int
	fileTimeout time.Duration
	vipsProfArg string
	sem         chan struct{}
}

var rawExtSet = map[string]struct{}{
	".dng": {}, ".nef": {}, ".nrw": {}, ".cr2": {}, ".cr3": {},
	".arw": {}, ".raf": {}, ".orf": {}, ".rw2": {}, ".pef": {},
	".srw": {}, ".3fr": {}, ".iiq": {},
}

var exiftoolMetaExtSet = map[string]struct{}{
	".heic": {}, ".heif": {}, ".cr3": {}, ".raf": {}, ".orf": {}, ".rw2": {}, ".srw": {}, ".3fr": {}, ".iiq": {},
}

// NewProcessor detects available media backends and initializes a bounded worker semaphore.
func NewProcessor(opts Options) *Processor {
	workers := opts.MaxWorkers
	if workers <= 0 {
		workers = min(4, max(1, runtime.NumCPU()))
	}
	timeout := opts.FileTimeout
	if timeout <= 0 {
		timeout = 20 * time.Second
	}
	caps := Capabilities{GoStdlib: true}
	if !opts.DisableExternal {
		caps.VipsThumbnail = hasTool("vipsthumbnail")
		caps.ExifTool = hasTool("exiftool")
		caps.LibRaw = hasTool("dcraw_emu")
		caps.HeifConvert = hasTool("heif-convert")
	}
	vipsProfArg := ""
	if caps.VipsThumbnail {
		vipsProfArg = detectVipsProfileFlag()
	}
	return &Processor{
		caps:        caps,
		maxWorkers:  workers,
		fileTimeout: timeout,
		vipsProfArg: vipsProfArg,
		sem:         make(chan struct{}, workers),
	}
}

func detectVipsProfileFlag() string {
	out, err := exec.Command("vipsthumbnail", "--help").CombinedOutput()
	if err != nil {
		return ""
	}
	text := string(out)
	if strings.Contains(text, "--output-profile") {
		return "--output-profile"
	}
	if strings.Contains(text, "--eprofile") {
		return "--eprofile"
	}
	return ""
}

func hasTool(name string) bool {
	_, err := exec.LookPath(name)
	return err == nil
}

// Capabilities returns the detected media backends.
func (p *Processor) Capabilities() Capabilities {
	return p.caps
}

// MaxWorkers returns the configured concurrency bound.
func (p *Processor) MaxWorkers() int {
	return p.maxWorkers
}

// NeedsExternalMetadata reports whether ext benefits from exiftool metadata extraction (D158).
func NeedsExternalMetadata(ext string) bool {
	_, ok := exiftoolMetaExtSet[strings.ToLower(ext)]
	return ok
}

// GeneratePreview creates a rotated, sRGB-friendly JPEG preview (maxSide px) atomically at dstJPEGPath.
// The source file is strictly read-only; all temporary files live outside the source directory.
func (p *Processor) GeneratePreview(ctx context.Context, srcPath, dstJPEGPath string, maxSide int, exifOrientation int) (backend string, err error) {
	if maxSide <= 0 {
		maxSide = 720
	}
	if exifOrientation < 1 || exifOrientation > 8 {
		exifOrientation = 1
	}

	// Ensure absolute paths so leading '-' filenames are never treated as CLI flags.
	absSrc, err := filepath.Abs(srcPath)
	if err != nil {
		return "", err
	}
	absDst, err := filepath.Abs(dstJPEGPath)
	if err != nil {
		return "", err
	}

	select {
	case p.sem <- struct{}{}:
		defer func() { <-p.sem }()
	case <-ctx.Done():
		return "", ctx.Err()
	}

	runCtx, cancel := context.WithTimeout(ctx, p.fileTimeout)
	defer cancel()

	if err := os.MkdirAll(filepath.Dir(absDst), 0o755); err != nil {
		return "", err
	}

	workDir, err := os.MkdirTemp("", "archivista-media-*")
	if err != nil {
		return "", err
	}
	defer func() {
		if rerr := os.RemoveAll(workDir); rerr != nil && err == nil {
			err = rerr
		}
	}()

	tmpDst := absDst + ".tmp.jpg"
	cleanupTmp := true
	defer func() {
		if cleanupTmp {
			if rerr := os.Remove(tmpDst); rerr != nil && !os.IsNotExist(rerr) && err == nil {
				err = rerr
			}
		}
	}()

	ext := strings.ToLower(filepath.Ext(absSrc))
	_, isRaw := rawExtSet[ext]

	switch {
	case isRaw:
		backend, err = p.renderRAW(runCtx, absSrc, workDir, tmpDst, maxSide, exifOrientation)
	case ext == ".heic" || ext == ".heif":
		backend, err = p.renderHEIC(runCtx, absSrc, workDir, tmpDst, maxSide, exifOrientation)
	case ext == ".tif" || ext == ".tiff":
		backend, err = p.renderTIFF(runCtx, absSrc, tmpDst, maxSide, exifOrientation)
	default:
		backend, err = p.renderRaster(runCtx, absSrc, tmpDst, maxSide, exifOrientation)
	}
	if err != nil {
		return "", err
	}

	if err := verifyAndSyncFile(tmpDst); err != nil {
		return "", err
	}
	if err := os.Rename(tmpDst, absDst); err != nil {
		return "", err
	}
	cleanupTmp = false
	return backend, nil
}

func (p *Processor) renderRAW(ctx context.Context, src, workDir, tmpDst string, maxSide, orientation int) (string, error) {
	// Fast path: extract embedded JPEG preview via exiftool without demosaicing.
	if p.caps.ExifTool {
		for _, tag := range []string{"-PreviewImage", "-JpgFromRaw", "-ThumbnailImage"} {
			extracted := filepath.Join(workDir, "embedded.jpg")
			cmd := exec.CommandContext(ctx, "exiftool", "-b", tag, src)
			var out bytes.Buffer
			cmd.Stdout = &out
			if err := cmd.Run(); err != nil {
				continue
			}
			data := out.Bytes()
			if len(data) < 4 || data[0] != 0xFF || data[1] != 0xD8 {
				continue
			}
			if err := os.WriteFile(extracted, data, 0o600); err != nil {
				return "", err
			}
			sub, err := p.renderRaster(ctx, extracted, tmpDst, maxSide, orientation)
			if err == nil {
				return "exiftool+" + sub, nil
			}
		}
	}

	// Fallback: full demosaic with LibRaw dcraw_emu into workDir (never next to source).
	if p.caps.LibRaw {
		rawTIFF := filepath.Join(workDir, "demosaic.tiff")
		cmd := exec.CommandContext(ctx, "dcraw_emu", "-w", "-o", "1", "-T", "-Z", rawTIFF, src)
		if out, err := cmd.CombinedOutput(); err != nil {
			return "", fmt.Errorf("dcraw_emu failed: %w: %s", err, strings.TrimSpace(string(out)))
		}
		if info, err := os.Stat(rawTIFF); err == nil && info.Size() > 0 {
			sub, rerr := p.renderTIFF(ctx, rawTIFF, tmpDst, maxSide, 1)
			if rerr != nil {
				return "", rerr
			}
			return "libraw+" + sub, nil
		}
	}

	return "", errors.New("no RAW preview backend available for this file")
}

func (p *Processor) renderHEIC(ctx context.Context, src, workDir, tmpDst string, maxSide, orientation int) (string, error) {
	if p.caps.VipsThumbnail {
		if err := p.runVipsThumbnail(ctx, src, tmpDst, maxSide); err == nil {
			return "vips", nil
		}
	}
	if p.caps.HeifConvert {
		convJPG := filepath.Join(workDir, "heif.jpg")
		cmd := exec.CommandContext(ctx, "heif-convert", "-q", "88", src, convJPG)
		if out, err := cmd.CombinedOutput(); err != nil {
			return "", fmt.Errorf("heif-convert failed: %w: %s", err, strings.TrimSpace(string(out)))
		}
		sub, err := p.renderRaster(ctx, convJPG, tmpDst, maxSide, orientation)
		if err != nil {
			return "", err
		}
		return "libheif+" + sub, nil
	}
	return "", errors.New("no HEIC decoder available (need vipsthumbnail with HEIF or heif-convert)")
}

func (p *Processor) renderTIFF(ctx context.Context, src, tmpDst string, maxSide, orientation int) (string, error) {
	if p.caps.VipsThumbnail {
		if err := p.runVipsThumbnail(ctx, src, tmpDst, maxSide); err == nil {
			return "vips", nil
		}
	}
	return p.renderRasterGo(src, tmpDst, maxSide, orientation)
}

func (p *Processor) renderRaster(ctx context.Context, src, tmpDst string, maxSide, orientation int) (string, error) {
	if p.caps.VipsThumbnail {
		if err := p.runVipsThumbnail(ctx, src, tmpDst, maxSide); err == nil {
			return "vips", nil
		}
	}
	return p.renderRasterGo(src, tmpDst, maxSide, orientation)
}

func (p *Processor) runVipsThumbnail(ctx context.Context, src, tmpDst string, maxSide int) error {
	sizeArg := fmt.Sprintf("%dx%d", maxSide, maxSide)
	outSpec := tmpDst + "[Q=84,strip]"
	if p.vipsProfArg != "" {
		args := []string{"--size", sizeArg, p.vipsProfArg, "srgb", "-o", outSpec, "--", src}
		if err := exec.CommandContext(ctx, "vipsthumbnail", args...).Run(); err == nil {
			return nil
		}
	}
	cmd := exec.CommandContext(ctx, "vipsthumbnail", "--size", sizeArg, "-o", outSpec, "--", src)
	if out, err := cmd.CombinedOutput(); err != nil {
		return fmt.Errorf("vipsthumbnail: %w: %s", err, strings.TrimSpace(string(out)))
	}
	return nil
}

func (p *Processor) renderRasterGo(src, tmpDst string, maxSide, orientation int) (string, error) {
	f, err := os.Open(src)
	if err != nil {
		return "", err
	}
	img, _, err := image.Decode(f)
	if cerr := f.Close(); err != nil || cerr != nil {
		return "", errors.Join(err, cerr)
	}
	oriented := ApplyEXIFOrientation(img, orientation)
	resized := resizeBilinearMaxSide(oriented, maxSide)

	out, err := os.OpenFile(tmpDst, os.O_CREATE|os.O_WRONLY|os.O_TRUNC, 0o644)
	if err != nil {
		return "", err
	}
	if err := jpeg.Encode(out, resized, &jpeg.Options{Quality: 84}); err != nil {
		return "", errors.Join(err, out.Close())
	}
	if err := out.Sync(); err != nil {
		return "", errors.Join(err, out.Close())
	}
	if err := out.Close(); err != nil {
		return "", err
	}
	return "go", nil
}

func verifyAndSyncFile(path string) error {
	f, err := os.OpenFile(path, os.O_RDWR, 0)
	if err != nil {
		return err
	}
	info, err := f.Stat()
	if err != nil {
		return errors.Join(err, f.Close())
	}
	if info.Size() == 0 {
		return errors.Join(errors.New("generated preview is empty"), f.Close())
	}
	if err := f.Sync(); err != nil {
		return errors.Join(err, f.Close())
	}
	return f.Close()
}

// ExtractMetadata extracts read-only EXIF fields via exiftool for formats not covered by
// the pure-Go JPEG/TIFF parsers (HEIC/HEIF/CR3/RAF/ORF/RW2, D158).
func (p *Processor) ExtractMetadata(ctx context.Context, srcPath string) (core.ExifMeta, bool, error) {
	if !p.caps.ExifTool {
		return core.ExifMeta{Orientation: 1}, false, nil
	}
	absSrc, err := filepath.Abs(srcPath)
	if err != nil {
		return core.ExifMeta{Orientation: 1}, false, err
	}
	runCtx, cancel := context.WithTimeout(ctx, min(p.fileTimeout, 8*time.Second))
	defer cancel()

	cmd := exec.CommandContext(
		runCtx,
		"exiftool", "-j", "-n",
		"-Make", "-Model", "-DateTimeOriginal", "-CreateDate",
		"-Orientation", "-ImageWidth", "-ImageHeight", "-ImageUniqueID",
		absSrc,
	)
	out, err := cmd.Output()
	if err != nil {
		return core.ExifMeta{Orientation: 1}, false, fmt.Errorf("exiftool metadata: %w", err)
	}
	var rows []struct {
		Make             string `json:"Make"`
		Model            string `json:"Model"`
		DateTimeOriginal string `json:"DateTimeOriginal"`
		CreateDate       string `json:"CreateDate"`
		Orientation      any    `json:"Orientation"`
		ImageWidth       int    `json:"ImageWidth"`
		ImageHeight      int    `json:"ImageHeight"`
		ImageUniqueID    string `json:"ImageUniqueID"`
	}
	if err := json.Unmarshal(out, &rows); err != nil {
		return core.ExifMeta{Orientation: 1}, false, err
	}
	if len(rows) == 0 {
		return core.ExifMeta{Orientation: 1}, false, nil
	}
	r := rows[0]
	dateOrig := strings.TrimSpace(r.DateTimeOriginal)
	if dateOrig == "" {
		dateOrig = strings.TrimSpace(r.CreateDate)
	}
	ori := 1
	switch v := r.Orientation.(type) {
	case float64:
		if int(v) >= 1 && int(v) <= 8 {
			ori = int(v)
		}
	case string:
		if n, perr := strconv.Atoi(strings.TrimSpace(v)); perr == nil && n >= 1 && n <= 8 {
			ori = n
		}
	}
	return core.ExifMeta{
		Make:          strings.TrimSpace(r.Make),
		Model:         strings.TrimSpace(r.Model),
		DateOriginal:  dateOrig,
		ImageUniqueID: strings.TrimSpace(r.ImageUniqueID),
		Orientation:   ori,
		Width:         r.ImageWidth,
		Height:        r.ImageHeight,
	}, true, nil
}

// ApplyEXIFOrientation applies EXIF orientations 1..8 in pure Go.
func ApplyEXIFOrientation(src image.Image, orientation int) image.Image {
	if orientation <= 1 || orientation > 8 {
		return src
	}
	b := src.Bounds()
	w, h := b.Dx(), b.Dy()
	var dst *image.RGBA
	switch orientation {
	case 2: // flip horizontal
		dst = image.NewRGBA(image.Rect(0, 0, w, h))
		for y := 0; y < h; y++ {
			for x := 0; x < w; x++ {
				dst.Set(w-1-x, y, src.At(b.Min.X+x, b.Min.Y+y))
			}
		}
	case 3: // rotate 180
		dst = image.NewRGBA(image.Rect(0, 0, w, h))
		for y := 0; y < h; y++ {
			for x := 0; x < w; x++ {
				dst.Set(w-1-x, h-1-y, src.At(b.Min.X+x, b.Min.Y+y))
			}
		}
	case 4: // flip vertical
		dst = image.NewRGBA(image.Rect(0, 0, w, h))
		for y := 0; y < h; y++ {
			for x := 0; x < w; x++ {
				dst.Set(x, h-1-y, src.At(b.Min.X+x, b.Min.Y+y))
			}
		}
	case 5: // transpose
		dst = image.NewRGBA(image.Rect(0, 0, h, w))
		for y := 0; y < h; y++ {
			for x := 0; x < w; x++ {
				dst.Set(y, x, src.At(b.Min.X+x, b.Min.Y+y))
			}
		}
	case 6: // rotate 90 CW
		dst = image.NewRGBA(image.Rect(0, 0, h, w))
		for y := 0; y < h; y++ {
			for x := 0; x < w; x++ {
				dst.Set(h-1-y, x, src.At(b.Min.X+x, b.Min.Y+y))
			}
		}
	case 7: // transverse
		dst = image.NewRGBA(image.Rect(0, 0, h, w))
		for y := 0; y < h; y++ {
			for x := 0; x < w; x++ {
				dst.Set(h-1-y, w-1-x, src.At(b.Min.X+x, b.Min.Y+y))
			}
		}
	case 8: // rotate 90 CCW
		dst = image.NewRGBA(image.Rect(0, 0, h, w))
		for y := 0; y < h; y++ {
			for x := 0; x < w; x++ {
				dst.Set(y, w-1-x, src.At(b.Min.X+x, b.Min.Y+y))
			}
		}
	}
	return dst
}

func resizeBilinearMaxSide(src image.Image, maxSide int) image.Image {
	b := src.Bounds()
	sw, sh := b.Dx(), b.Dy()
	if sw <= 0 || sh <= 0 {
		return image.NewRGBA(image.Rect(0, 0, 1, 1))
	}
	if sw <= maxSide && sh <= maxSide {
		return src
	}
	var dw, dh int
	if sw >= sh {
		dw = maxSide
		dh = max(1, int(math.Round(float64(sh)*float64(maxSide)/float64(sw))))
	} else {
		dh = maxSide
		dw = max(1, int(math.Round(float64(sw)*float64(maxSide)/float64(sh))))
	}
	dst := image.NewRGBA(image.Rect(0, 0, dw, dh))
	for y := 0; y < dh; y++ {
		sy := b.Min.Y + y*sh/dh
		for x := 0; x < dw; x++ {
			sx := b.Min.X + x*sw/dw
			dst.Set(x, y, src.At(sx, sy))
		}
	}
	return dst
}
