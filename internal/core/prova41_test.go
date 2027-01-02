package core

import (
	"bytes"
	"encoding/binary"
	"image"
	"image/color"
	"image/jpeg"
	"io/fs"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"
)

type fileSnap struct {
	sha256  string
	size    int64
	mtimeNS int64
}

func makeSynthJPEG(t *testing.T, c color.RGBA, exif MakeModelDateOri) []byte {
	t.Helper()
	img := image.NewRGBA(image.Rect(0, 0, 16, 12))
	for y := 0; y < 12; y++ {
		for x := 0; x < 16; x++ {
			img.SetRGBA(x, y, c)
		}
	}
	var raw bytes.Buffer
	if err := jpeg.Encode(&raw, img, &jpeg.Options{Quality: 90}); err != nil {
		t.Fatalf("encode jpeg: %v", err)
	}
	jb := raw.Bytes()
	app1 := buildEXIFAPP1(exif)
	var out bytes.Buffer
	out.Write(jb[:2]) // SOI
	out.Write(app1)
	out.Write(jb[2:])
	return out.Bytes()
}

type MakeModelDateOri struct {
	makeStr string
	model   string
	date    string
	ori     uint16
}

func buildTIFFMinimal(meta MakeModelDateOri) []byte {
	var buf bytes.Buffer
	// Little-endian TIFF header pointing to IFD0 at offset 8.
	buf.Write([]byte{'I', 'I'})
	_ = binary.Write(&buf, binary.LittleEndian, uint16(42))
	_ = binary.Write(&buf, binary.LittleEndian, uint32(8))

	type entry struct {
		tag  uint16
		typ  uint16
		cnt  uint32
		data []byte
	}
	var ifd0 []entry
	if meta.makeStr != "" {
		ifd0 = append(ifd0, entry{tag: 0x010F, typ: 2, cnt: uint32(len(meta.makeStr) + 1), data: append([]byte(meta.makeStr), 0)})
	}
	if meta.model != "" {
		ifd0 = append(ifd0, entry{tag: 0x0110, typ: 2, cnt: uint32(len(meta.model) + 1), data: append([]byte(meta.model), 0)})
	}
	if meta.ori >= 1 && meta.ori <= 8 {
		var o [4]byte
		binary.LittleEndian.PutUint16(o[0:2], meta.ori)
		ifd0 = append(ifd0, entry{tag: 0x0112, typ: 3, cnt: 1, data: o[:]})
	}
	if meta.date != "" {
		ifd0 = append(ifd0, entry{tag: 0x8769, typ: 4, cnt: 1})
	}

	ifd0Size := 2 + len(ifd0)*12 + 4
	dataOff := uint32(8 + ifd0Size)
	var extra bytes.Buffer

	_ = binary.Write(&buf, binary.LittleEndian, uint16(len(ifd0)))
	for _, e := range ifd0 {
		_ = binary.Write(&buf, binary.LittleEndian, e.tag)
		_ = binary.Write(&buf, binary.LittleEndian, e.typ)
		_ = binary.Write(&buf, binary.LittleEndian, e.cnt)
		if e.tag == 0x8769 {
			// Reserve ExifIFD after extra data written so far; we place ExifIFD after all IFD0 strings.
			exifOff := dataOff + uint32(extra.Len())
			_ = binary.Write(&buf, binary.LittleEndian, exifOff)
			exifBytes := buildExifIFD(meta.date, exifOff)
			extra.Write(exifBytes)
			continue
		}
		if e.typ == 3 || len(e.data) <= 4 {
			var inline [4]byte
			copy(inline[:], e.data)
			buf.Write(inline[:])
		} else {
			_ = binary.Write(&buf, binary.LittleEndian, dataOff+uint32(extra.Len()))
			extra.Write(e.data)
		}
	}
	_ = binary.Write(&buf, binary.LittleEndian, uint32(0)) // next IFD
	buf.Write(extra.Bytes())
	return buf.Bytes()
}

func buildExifIFD(date string, baseOff uint32) []byte {
	var b bytes.Buffer
	_ = binary.Write(&b, binary.LittleEndian, uint16(1))
	dbytes := append([]byte(date), 0)
	_ = binary.Write(&b, binary.LittleEndian, uint16(0x9003))
	_ = binary.Write(&b, binary.LittleEndian, uint16(2))
	_ = binary.Write(&b, binary.LittleEndian, uint32(len(dbytes)))
	_ = binary.Write(&b, binary.LittleEndian, baseOff+2+12+4)
	_ = binary.Write(&b, binary.LittleEndian, uint32(0))
	b.Write(dbytes)
	return b.Bytes()
}

func buildEXIFAPP1(meta MakeModelDateOri) []byte {
	tiff := buildTIFFMinimal(meta)
	var out bytes.Buffer
	out.Write([]byte{0xFF, 0xE1})
	segLen := uint16(2 + 6 + len(tiff))
	_ = binary.Write(&out, binary.BigEndian, segLen)
	out.Write([]byte("Exif\x00\x00"))
	out.Write(tiff)
	return out.Bytes()
}

func padJPEGToSize(t *testing.T, jpg []byte, target int) []byte {
	t.Helper()
	if len(jpg) > target {
		t.Fatalf("jpeg len %d exceeds target %d", len(jpg), target)
	}
	if len(jpg) == target {
		return jpg
	}
	// Insert a JPEG COM segment (0xFFFE) before EOI? Safer: right after SOI (before scan data).
	diff := target - len(jpg)
	if diff < 4 {
		t.Fatalf("padding diff %d too small for COM segment", diff)
	}
	var out bytes.Buffer
	out.Write(jpg[:2])
	out.Write([]byte{0xFF, 0xFE})
	_ = binary.Write(&out, binary.BigEndian, uint16(diff-2))
	out.Write(bytes.Repeat([]byte("A"), diff-4))
	out.Write(jpg[2:])
	if out.Len() != target {
		t.Fatalf("padded len %d != %d", out.Len(), target)
	}
	return out.Bytes()
}

const synthForeignXMP = `<?xml version="1.0" encoding="UTF-8"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
  <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
    <rdf:Description rdf:about=""
      xmlns:xmp="http://ns.adobe.com/xap/1.0/"
      xmlns:dc="http://purl.org/dc/elements/1.1/"
      xmlns:lr="http://ns.adobe.com/lightroom/1.0/"
      xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
      xmlns:darktable="http://darktable.sf.net/"
      xmp:CreatorTool="Adobe Photoshop Lightroom Classic 14.0"
      xmp:Rating="4"
      xmp:Label="Red"
      crs:Exposure2012="+0.75"
      darktable:history_end="3">
      <dc:subject>
        <rdf:Bag>
          <rdf:li>architecture</rdf:li>
          <rdf:li>synthetic</rdf:li>
        </rdf:Bag>
      </dc:subject>
      <lr:hierarchicalSubject>
        <rdf:Bag>
          <rdf:li>Luogo|Architettura</rdf:li>
        </rdf:Bag>
      </lr:hierarchicalSubject>
    </rdf:Description>
  </rdf:RDF>
</x:xmpmeta>`

func writeFile(t *testing.T, path string, data []byte) {
	t.Helper()
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatalf("mkdir %s: %v", path, err)
	}
	if err := os.WriteFile(path, data, 0o644); err != nil {
		t.Fatalf("write %s: %v", path, err)
	}
}

func makeReadOnlyAndCleanup(t *testing.T, root string) {
	t.Helper()
	if err := filepath.WalkDir(root, func(p string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() {
			return nil
		}
		return os.Chmod(p, 0o444)
	}); err != nil {
		t.Fatalf("chmod read-only: %v", err)
	}
	t.Cleanup(func() {
		if err := filepath.WalkDir(root, func(p string, d fs.DirEntry, err error) error {
			if err != nil {
				return err
			}
			if d.IsDir() {
				return os.Chmod(p, 0o755)
			}
			return os.Chmod(p, 0o644)
		}); err != nil {
			t.Errorf("cleanup chmod: %v", err)
		}
	})
}

func snapshotTree(t *testing.T, root string) map[string]fileSnap {
	t.Helper()
	snap := make(map[string]fileSnap)
	if err := filepath.WalkDir(root, func(p string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() {
			return nil
		}
		rel, err := filepath.Rel(root, p)
		if err != nil {
			return err
		}
		info, err := d.Info()
		if err != nil {
			return err
		}
		sum, size, err := SHA256File(p)
		if err != nil {
			return err
		}
		snap[filepath.ToSlash(rel)] = fileSnap{sha256: sum, size: size, mtimeNS: info.ModTime().UnixNano()}
		return nil
	}); err != nil {
		t.Fatalf("snapshot: %v", err)
	}
	return snap
}

func buildProva41Fixture(t *testing.T, orphanDir string) (root string, dbPath string, orphanSHA string) {
	t.Helper()
	root = filepath.Join(t.TempDir(), "library_ro")
	dbPath = filepath.Join(t.TempDir(), "catalog", "archivista.db")

	// 1. RAW without development or preview.
	dng := buildTIFFMinimal(MakeModelDateOri{
		makeStr: "SynthCam",
		model:   "RawLab-1",
		date:    "2025:06:15 10:30:00",
		ori:     1,
	})
	writeFile(t, filepath.Join(root, "raw_only", "IMG_0001.dng"), dng)

	// 2. JPG without EXIF date nor RAW, with foreign XMP sidecar.
	orphanJPG := makeSynthJPEG(t, color.RGBA{R: 40, G: 90, B: 140, A: 255}, MakeModelDateOri{
		makeStr: "SynthCam",
		model:   "Compact-2",
		date:    "",
		ori:     6,
	})
	writeFile(t, filepath.Join(root, orphanDir, "IMG_0002.jpg"), orphanJPG)
	writeFile(t, filepath.Join(root, orphanDir, "IMG_0002.xmp"), []byte(synthForeignXMP))

	// 3. Exact duplicate elsewhere.
	writeFile(t, filepath.Join(root, "duplicate", "IMG_0002_copy.jpg"), orphanJPG)

	// 4. Two homonyms sharing model, date, and exact byte size with distinct content.
	metaCol := MakeModelDateOri{
		makeStr: "SynthCam",
		model:   "Mirror-3",
		date:    "2025:08:20 18:45:00",
		ori:     3,
	}
	colA := makeSynthJPEG(t, color.RGBA{R: 200, G: 50, B: 40, A: 255}, metaCol)
	colB := makeSynthJPEG(t, color.RGBA{R: 30, G: 180, B: 90, A: 255}, metaCol)
	targetSize := max(len(colA), len(colB)) + 64
	colA = padJPEGToSize(t, colA, targetSize)
	colB = padJPEGToSize(t, colB, targetSize)
	writeFile(t, filepath.Join(root, "collision_a", "SAME_0003.jpg"), colA)
	writeFile(t, filepath.Join(root, "collision_b", "SAME_0003.jpg"), colB)

	makeReadOnlyAndCleanup(t, root)
	var err error
	orphanSHA, _, err = SHA256File(filepath.Join(root, orphanDir, "IMG_0002.jpg"))
	if err != nil {
		t.Fatalf("orphan sha256: %v", err)
	}
	return root, dbPath, orphanSHA
}

func recordByRel(t *testing.T, rep *InventoryReport, rel string) PhotoRecord {
	t.Helper()
	for _, r := range rep.Files {
		if r.RelPath == rel {
			return r
		}
	}
	t.Fatalf("record %q not found in report", rel)
	return PhotoRecord{}
}

func TestProva41_InventarioSolaLettura(t *testing.T) {
	root, dbPath, _ := buildProva41Fixture(t, "orphan")
	before := snapshotTree(t, root)

	rep, err := ScanInventory(root)
	if err != nil {
		t.Fatalf("ScanInventory: %v", err)
	}
	if rep.TotalPresences != 5 || rep.DistinctContents != 4 {
		t.Fatalf("unexpected counts: presences=%d distinct=%d", rep.TotalPresences, rep.DistinctContents)
	}
	if len(rep.DuplicateGroups) != 1 || len(rep.CollisionGroups) != 1 || rep.XmpSidecars != 1 {
		t.Fatalf("unexpected groups: dups=%d cols=%d xmp=%d", len(rep.DuplicateGroups), len(rep.CollisionGroups), rep.XmpSidecars)
	}

	rawRec := recordByRel(t, rep, "raw_only/IMG_0001.dng")
	for _, flag := range []string{"raw_no_development", "raw_no_preview"} {
		if !slices.Contains(rawRec.Flags, flag) {
			t.Fatalf("raw missing flag %s: %v", flag, rawRec.Flags)
		}
	}
	if rawRec.Exif.DateOriginal != "2025:06:15 10:30:00" || rawRec.Exif.Model != "RawLab-1" {
		t.Fatalf("unexpected raw exif: %+v", rawRec.Exif)
	}

	orphanRec := recordByRel(t, rep, "orphan/IMG_0002.jpg")
	for _, flag := range []string{"jpg_without_raw", "no_exif_date", "xmp_foreign_preserved", "duplicate_exact"} {
		if !slices.Contains(orphanRec.Flags, flag) {
			t.Fatalf("orphan missing flag %s: %v", flag, orphanRec.Flags)
		}
	}
	if orphanRec.Exif.Orientation != 6 {
		t.Fatalf("expected orientation 6, got %d", orphanRec.Exif.Orientation)
	}
	if orphanRec.XMP == nil || !orphanRec.XMP.IsForeign || orphanRec.XMP.Rating != "4" ||
		!slices.Contains(orphanRec.XMP.ForeignTags, "crs:Exposure2012") ||
		!slices.Contains(orphanRec.XMP.ForeignTags, "darktable:history_end") ||
		!slices.Contains(orphanRec.XMP.Subjects, "architecture") ||
		!slices.Contains(orphanRec.XMP.HierarchicalSubjects, "Luogo|Architettura") {
		t.Fatalf("unexpected XMP parse: %+v", orphanRec.XMP)
	}

	colARec := recordByRel(t, rep, "collision_a/SAME_0003.jpg")
	colBRec := recordByRel(t, rep, "collision_b/SAME_0003.jpg")
	if colARec.SizeBytes != colBRec.SizeBytes || colARec.SHA256 == colBRec.SHA256 {
		t.Fatalf("collision fixture invalid: sizeA=%d sizeB=%d shaEq=%v", colARec.SizeBytes, colBRec.SizeBytes, colARec.SHA256 == colBRec.SHA256)
	}
	for _, rec := range []PhotoRecord{colARec, colBRec} {
		if !slices.Contains(rec.Flags, "collision_same_meta_diff_content") {
			t.Fatalf("%s missing collision flag: %v", rec.RelPath, rec.Flags)
		}
	}

	store, err := OpenStore(dbPath)
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
	}
	defer func() {
		if cerr := store.Close(); cerr != nil {
			t.Errorf("store close: %v", cerr)
		}
	}()
	if err := store.SaveInventory(rep); err != nil {
		t.Fatalf("SaveInventory: %v", err)
	}

	dups, err := store.FindBySHA256(orphanRec.SHA256)
	if err != nil {
		t.Fatalf("FindBySHA256: %v", err)
	}
	if len(dups) != 2 {
		t.Fatalf("expected 2 presences for duplicate sha256, got %d", len(dups))
	}

	planSHA, err := store.ExplainQueryPlan(queryBySHA256SQL, orphanRec.SHA256)
	if err != nil {
		t.Fatalf("ExplainQueryPlan sha256: %v", err)
	}
	if !strings.Contains(strings.Join(planSHA, " | "), "SEARCH") || !strings.Contains(strings.Join(planSHA, " | "), "INDEX") {
		t.Fatalf("FindBySHA256 plan missing index SEARCH: %v", planSHA)
	}
	planYear, err := store.ExplainQueryPlan(queryByUncertainYearSQL, 2018)
	if err != nil {
		t.Fatalf("ExplainQueryPlan year: %v", err)
	}
	if !strings.Contains(strings.Join(planYear, " | "), "SEARCH") || !strings.Contains(strings.Join(planYear, " | "), "INDEX") {
		t.Fatalf("FindByUncertainYear plan missing index SEARCH: %v", planYear)
	}

	after := snapshotTree(t, root)
	if !reflect.DeepEqual(before, after) {
		t.Fatalf("source tree modified during read-only scan")
	}
}

func TestProva41_ControprovaCartellaDataIncerta(t *testing.T) {
	_, _, baseSHA := buildProva41Fixture(t, "orphan")
	folder := "2018_o_2019_Berlino_forse"
	root, dbPath, newSHA := buildProva41Fixture(t, folder)
	before := snapshotTree(t, root)

	if baseSHA != newSHA {
		t.Fatalf("SHA256 changed when only folder name changed: %s != %s", baseSHA, newSHA)
	}

	rep, err := ScanInventory(root)
	if err != nil {
		t.Fatalf("ScanInventory: %v", err)
	}
	rec := recordByRel(t, rep, folder+"/IMG_0002.jpg")
	if rec.Exif.DateOriginal != "" {
		t.Fatalf("folder clue polluted EXIF date: %q", rec.Exif.DateOriginal)
	}
	if rec.Folder.RawRelDir != folder || !rec.Folder.HasDateClue || !slices.Equal(rec.Folder.Years, []int{2018, 2019}) {
		t.Fatalf("unexpected folder clue: %+v", rec.Folder)
	}
	for _, flag := range []string{"no_exif_date", "has_folder_date_clue", "duplicate_exact"} {
		if !slices.Contains(rec.Flags, flag) {
			t.Fatalf("missing flag %s: %v", flag, rec.Flags)
		}
	}

	store, err := OpenStore(dbPath)
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
	}
	defer func() {
		if cerr := store.Close(); cerr != nil {
			t.Errorf("store close: %v", cerr)
		}
	}()
	if err := store.SaveInventory(rep); err != nil {
		t.Fatalf("SaveInventory: %v", err)
	}
	for _, y := range []int{2018, 2019} {
		hits, err := store.FindByUncertainYear(y)
		if err != nil {
			t.Fatalf("FindByUncertainYear(%d): %v", y, err)
		}
		if len(hits) != 1 || hits[0].RelPath != folder+"/IMG_0002.jpg" {
			t.Fatalf("year %d lookup mismatch: %+v", y, hits)
		}
	}

	after := snapshotTree(t, root)
	if !reflect.DeepEqual(before, after) {
		t.Fatalf("source tree modified during counter-test")
	}
}

func TestJPEGExifBeyond256KB(t *testing.T) {
	base := makeSynthJPEG(t, color.RGBA{R: 12, G: 34, B: 56, A: 255}, MakeModelDateOri{
		makeStr: "DeepCam",
		model:   "Marker-9",
		date:    "2026:01:02 09:10:11",
		ori:     8,
	})
	// Extract APP1 segment (immediately after SOI in makeSynthJPEG).
	app1Len := 2 + int(binary.BigEndian.Uint16(base[4:6]))
	app1 := base[2 : 2+app1Len]
	rest := base[2+app1Len:]

	// Insert five 60 KiB APP2 segments (300 KiB total) before APP1 EXIF.
	var deep bytes.Buffer
	deep.Write(base[:2])
	chunk := bytes.Repeat([]byte{0x42}, 60*1024)
	for i := 0; i < 5; i++ {
		deep.Write([]byte{0xFF, 0xE2})
		_ = binary.Write(&deep, binary.BigEndian, uint16(2+len(chunk)))
		deep.Write(chunk)
	}
	deep.Write(app1)
	deep.Write(rest)

	p := filepath.Join(t.TempDir(), "deep_exif.jpg")
	writeFile(t, p, deep.Bytes())

	meta, err := ReadJPEGExif(p)
	if err != nil {
		t.Fatalf("ReadJPEGExif: %v", err)
	}
	if meta.Make != "DeepCam" || meta.Model != "Marker-9" || meta.DateOriginal != "2026:01:02 09:10:11" || meta.Orientation != 8 {
		t.Fatalf("unexpected EXIF past 256KB: %+v", meta)
	}
	if meta.Width != 16 || meta.Height != 12 {
		t.Fatalf("unexpected SOF dimensions: %dx%d", meta.Width, meta.Height)
	}
}
