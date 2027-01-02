package media

import (
	"bytes"
	"context"
	"encoding/binary"
	"image"
	"image/color"
	"image/jpeg"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/f-loren/Archivista/internal/core"
)

func makeJPEGBytes(t *testing.T, w, h int, c color.RGBA) []byte {
	t.Helper()
	img := image.NewRGBA(image.Rect(0, 0, w, h))
	for y := 0; y < h; y++ {
		for x := 0; x < w; x++ {
			img.SetRGBA(x, y, c)
		}
	}
	var buf bytes.Buffer
	if err := jpeg.Encode(&buf, img, &jpeg.Options{Quality: 90}); err != nil {
		t.Fatalf("encode jpeg: %v", err)
	}
	return buf.Bytes()
}

func injectOrientationEXIF(t *testing.T, rawJPEG []byte, ori uint16) []byte {
	t.Helper()
	// Minimal APP1 Exif header with IFD0 containing Orientation (0x0112).
	var tiff bytes.Buffer
	tiff.WriteString("II")
	_ = binary.Write(&tiff, binary.LittleEndian, uint16(42))
	_ = binary.Write(&tiff, binary.LittleEndian, uint32(8))
	_ = binary.Write(&tiff, binary.LittleEndian, uint16(1)) // 1 entry
	_ = binary.Write(&tiff, binary.LittleEndian, uint16(0x0112))
	_ = binary.Write(&tiff, binary.LittleEndian, uint16(3)) // SHORT
	_ = binary.Write(&tiff, binary.LittleEndian, uint32(1))
	_ = binary.Write(&tiff, binary.LittleEndian, ori)
	_ = binary.Write(&tiff, binary.LittleEndian, uint16(0))
	_ = binary.Write(&tiff, binary.LittleEndian, uint32(0)) // next IFD

	payload := append([]byte("Exif\x00\x00"), tiff.Bytes()...)
	var app1 bytes.Buffer
	app1.Write([]byte{0xFF, 0xE1})
	_ = binary.Write(&app1, binary.BigEndian, uint16(len(payload)+2))
	app1.Write(payload)

	var out bytes.Buffer
	out.Write(rawJPEG[:2]) // SOI
	out.Write(app1.Bytes())
	out.Write(rawJPEG[2:])
	return out.Bytes()
}

func decodeJPEGConfig(t *testing.T, path string) image.Config {
	t.Helper()
	f, err := os.Open(path)
	if err != nil {
		t.Fatalf("open preview %s: %v", path, err)
	}
	defer func() {
		if cerr := f.Close(); cerr != nil {
			t.Errorf("close %s: %v", path, cerr)
		}
	}()
	cfg, _, err := image.DecodeConfig(f)
	if err != nil {
		t.Fatalf("decode preview config %s: %v", path, err)
	}
	return cfg
}

func TestOrientationGoFallbackAndExternal(t *testing.T) {
	tmp := t.TempDir()
	src := filepath.Join(tmp, "rot6.jpg")
	if err := os.WriteFile(src, injectOrientationEXIF(t, makeJPEGBytes(t, 300, 150, color.RGBA{40, 120, 200, 255}), 6), 0o444); err != nil {
		t.Fatalf("write src: %v", err)
	}
	shaBefore, _, err := core.SHA256File(src)
	if err != nil {
		t.Fatalf("hash before: %v", err)
	}

	// Pure Go fallback with EXIF Orientation 6 -> 150x300 (vertical).
	goProc := NewProcessor(Options{DisableExternal: true})
	dstGo := filepath.Join(tmp, "out_go.jpg")
	backend, err := goProc.GeneratePreview(context.Background(), src, dstGo, 720, 6)
	if err != nil || backend != "go" {
		t.Fatalf("go fallback failed: backend=%q err=%v", backend, err)
	}
	cfgGo := decodeJPEGConfig(t, dstGo)
	if cfgGo.Height <= cfgGo.Width {
		t.Fatalf("expected vertical rotated preview from Go fallback, got %dx%d", cfgGo.Width, cfgGo.Height)
	}

	// External backend (vipsthumbnail when available).
	extProc := NewProcessor(Options{})
	if extProc.Capabilities().VipsThumbnail {
		dstVips := filepath.Join(tmp, "out_vips.jpg")
		b, err := extProc.GeneratePreview(context.Background(), src, dstVips, 200, 6)
		if err != nil || b != "vips" {
			t.Fatalf("vips preview failed: backend=%q err=%v", b, err)
		}
		cfgV := decodeJPEGConfig(t, dstVips)
		if cfgV.Height <= cfgV.Width || cfgV.Height > 200 {
			t.Fatalf("unexpected vips rotated preview size: %dx%d", cfgV.Width, cfgV.Height)
		}
	}

	shaAfter, _, err := core.SHA256File(src)
	if err != nil || shaAfter != shaBefore {
		t.Fatalf("source modified! before=%s after=%s err=%v", shaBefore, shaAfter, err)
	}
}

func TestLeadingDashFilenameAndCorruptCleanup(t *testing.T) {
	tmp := t.TempDir()
	dashSrc := filepath.Join(tmp, "-weird.jpg")
	if err := os.WriteFile(dashSrc, makeJPEGBytes(t, 240, 180, color.RGBA{180, 90, 60, 255}), 0o444); err != nil {
		t.Fatalf("write dash file: %v", err)
	}
	proc := NewProcessor(Options{MaxWorkers: 2, FileTimeout: 10 * time.Second})
	dst := filepath.Join(tmp, "cache", "dash.jpg")
	if _, err := proc.GeneratePreview(context.Background(), dashSrc, dst, 200, 1); err != nil {
		t.Fatalf("leading dash filename failed: %v", err)
	}

	// Corrupt file must error cleanly without leaving .tmp behind.
	badSrc := filepath.Join(tmp, "corrupt.jpg")
	if err := os.WriteFile(badSrc, []byte("not-a-jpeg"), 0o444); err != nil {
		t.Fatalf("write bad src: %v", err)
	}
	badDst := filepath.Join(tmp, "cache", "bad.jpg")
	if _, err := proc.GeneratePreview(context.Background(), badSrc, badDst, 200, 1); err == nil {
		t.Fatalf("expected error on corrupt input")
	}
	entries, err := os.ReadDir(filepath.Join(tmp, "cache"))
	if err != nil {
		t.Fatalf("readdir cache: %v", err)
	}
	for _, e := range entries {
		if strings.HasSuffix(e.Name(), ".tmp") {
			t.Fatalf("leftover .tmp file found: %s", e.Name())
		}
	}
}

func TestHEICAndEmbeddedRAWAndTIFF(t *testing.T) {
	proc := NewProcessor(Options{})
	tmp := t.TempDir()

	// TIFF test via vips (if available).
	if proc.Capabilities().VipsThumbnail {
		jpgSeed := filepath.Join(tmp, "seed.jpg")
		tifSrc := filepath.Join(tmp, "sample.tif")
		if err := os.WriteFile(jpgSeed, makeJPEGBytes(t, 400, 260, color.RGBA{20, 150, 130, 255}), 0o644); err != nil {
			t.Fatalf("write seed: %v", err)
		}
		if out, err := exec.Command("vips", "copy", jpgSeed, tifSrc).CombinedOutput(); err != nil {
			t.Fatalf("vips copy tiff: %v %s", err, string(out))
		}
		if err := os.Chmod(tifSrc, 0o444); err != nil {
			t.Fatalf("chmod tiff: %v", err)
		}
		dst := filepath.Join(tmp, "tiff_prev.jpg")
		if _, err := proc.GeneratePreview(context.Background(), tifSrc, dst, 220, 1); err != nil {
			t.Fatalf("TIFF preview failed: %v", err)
		}
		cfg := decodeJPEGConfig(t, dst)
		if cfg.Width > 220 || cfg.Height > 220 || cfg.Width <= cfg.Height {
			t.Fatalf("unexpected TIFF preview dims: %dx%d", cfg.Width, cfg.Height)
		}
	}

	// HEIC test (if heif-enc is available).
	if _, err := exec.LookPath("heif-enc"); err == nil && (proc.Capabilities().VipsThumbnail || proc.Capabilities().HeifConvert) {
		jpgSeed := filepath.Join(tmp, "heic_seed.jpg")
		heicSrc := filepath.Join(tmp, "sample.heic")
		if err := os.WriteFile(jpgSeed, makeJPEGBytes(t, 360, 240, color.RGBA{190, 110, 70, 255}), 0o644); err != nil {
			t.Fatalf("write heic seed: %v", err)
		}
		if proc.Capabilities().ExifTool {
			if out, err := exec.Command("exiftool", "-overwrite_original", "-DateTimeOriginal=2025:06:15 18:30:00", "-Model=SynthHeic-1", jpgSeed).CombinedOutput(); err != nil {
				t.Fatalf("exiftool seed: %v %s", err, string(out))
			}
		}
		if out, err := exec.Command("heif-enc", "-q", "80", jpgSeed, "-o", heicSrc).CombinedOutput(); err != nil {
			t.Fatalf("heif-enc: %v %s", err, string(out))
		}
		if err := os.Chmod(heicSrc, 0o444); err != nil {
			t.Fatalf("chmod heic: %v", err)
		}
		shaBefore, _, err := core.SHA256File(heicSrc)
		if err != nil {
			t.Fatalf("heic hash before: %v", err)
		}
		dst := filepath.Join(tmp, "heic_prev.jpg")
		if _, err := proc.GeneratePreview(context.Background(), heicSrc, dst, 220, 1); err != nil {
			t.Fatalf("HEIC preview failed: %v", err)
		}
		if proc.Capabilities().ExifTool {
			meta, ok, err := proc.ExtractMetadata(context.Background(), heicSrc)
			if err != nil || !ok || meta.Width <= 0 || meta.Height <= 0 {
				t.Fatalf("HEIC metadata failed: meta=%+v ok=%v err=%v", meta, ok, err)
			}
		}
		shaAfter, _, err := core.SHA256File(heicSrc)
		if err != nil || shaAfter != shaBefore {
			t.Fatalf("HEIC source modified! before=%s after=%s err=%v", shaBefore, shaAfter, err)
		}
	}

	// Synthetic DNG with real SubIFD PreviewImage (IFD0 -> SubIFD 0x014A with NewSubfileType=1, Compression=6, 0x0201/0x0202).
	if proc.Capabilities().ExifTool {
		emb := makeJPEGBytes(t, 320, 200, color.RGBA{90, 90, 180, 255})
		dngSrc := filepath.Join(tmp, "sample.dng")
		var dng bytes.Buffer
		// IFD0 at 8 with 1 entry (SubIFD pointer 0x014A -> 26).
		dng.WriteString("II")
		_ = binary.Write(&dng, binary.LittleEndian, uint16(42))
		_ = binary.Write(&dng, binary.LittleEndian, uint32(8))
		_ = binary.Write(&dng, binary.LittleEndian, uint16(1))
		_ = binary.Write(&dng, binary.LittleEndian, uint16(0x014A)) // SubIFDs
		_ = binary.Write(&dng, binary.LittleEndian, uint16(4))      // LONG
		_ = binary.Write(&dng, binary.LittleEndian, uint32(1))
		_ = binary.Write(&dng, binary.LittleEndian, uint32(26))
		_ = binary.Write(&dng, binary.LittleEndian, uint32(0)) // next IFD
		// SubIFD at 26 with 4 entries (NewSubfileType=1, Compression=6, 0x0201, 0x0202).
		jpegOff := uint32(26 + 2 + 4*12 + 4) // 80
		_ = binary.Write(&dng, binary.LittleEndian, uint16(4))
		_ = binary.Write(&dng, binary.LittleEndian, uint16(0x00FE)) // NewSubfileType
		_ = binary.Write(&dng, binary.LittleEndian, uint16(4))      // LONG
		_ = binary.Write(&dng, binary.LittleEndian, uint32(1))
		_ = binary.Write(&dng, binary.LittleEndian, uint32(1))      // reduced-res preview
		_ = binary.Write(&dng, binary.LittleEndian, uint16(0x0103)) // Compression
		_ = binary.Write(&dng, binary.LittleEndian, uint16(3))      // SHORT
		_ = binary.Write(&dng, binary.LittleEndian, uint32(1))
		_ = binary.Write(&dng, binary.LittleEndian, uint32(6))      // JPEG
		_ = binary.Write(&dng, binary.LittleEndian, uint16(0x0201)) // JPEGInterchangeFormat
		_ = binary.Write(&dng, binary.LittleEndian, uint16(4))      // LONG
		_ = binary.Write(&dng, binary.LittleEndian, uint32(1))
		_ = binary.Write(&dng, binary.LittleEndian, jpegOff)
		_ = binary.Write(&dng, binary.LittleEndian, uint16(0x0202)) // JPEGInterchangeFormatLength
		_ = binary.Write(&dng, binary.LittleEndian, uint16(4))      // LONG
		_ = binary.Write(&dng, binary.LittleEndian, uint32(1))
		_ = binary.Write(&dng, binary.LittleEndian, uint32(len(emb)))
		_ = binary.Write(&dng, binary.LittleEndian, uint32(0)) // next IFD
		dng.Write(emb)
		if err := os.WriteFile(dngSrc, dng.Bytes(), 0o444); err != nil {
			t.Fatalf("write dng: %v", err)
		}
		shaBefore, _, err := core.SHA256File(dngSrc)
		if err != nil {
			t.Fatalf("dng hash before: %v", err)
		}
		dst := filepath.Join(tmp, "dng_prev.jpg")
		b, err := proc.GeneratePreview(context.Background(), dngSrc, dst, 220, 1)
		if err != nil || !strings.HasPrefix(b, "exiftool+") {
			t.Fatalf("DNG preview failed: backend=%q err=%v", b, err)
		}
		cfg := decodeJPEGConfig(t, dst)
		if cfg.Width > 220 || cfg.Height > 220 {
			t.Fatalf("unexpected DNG preview dims: %dx%d", cfg.Width, cfg.Height)
		}
		shaAfter, _, err := core.SHA256File(dngSrc)
		if err != nil || shaAfter != shaBefore {
			t.Fatalf("DNG source modified! before=%s after=%s err=%v", shaBefore, shaAfter, err)
		}
	}
}
