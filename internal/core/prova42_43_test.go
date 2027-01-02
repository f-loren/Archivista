package core

import (
	"bytes"
	"database/sql"
	"errors"
	"fmt"
	"image"
	"image/color"
	"image/png"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"
)

func makeSynthTIFF(t *testing.T, meta MakeModelDateOri, extraTag byte) []byte {
	t.Helper()
	b := buildTIFFMinimal(meta)
	// Append a distinct trailing byte payload so different scans/edits have distinct SHA-256.
	return append(b, extraTag, extraTag^0x5A)
}

func makeSynthPNG(t *testing.T, c color.RGBA) []byte {
	t.Helper()
	img := image.NewRGBA(image.Rect(0, 0, 8, 8))
	for y := 0; y < 8; y++ {
		for x := 0; x < 8; x++ {
			img.SetRGBA(x, y, c)
		}
	}
	var buf bytes.Buffer
	if err := png.Encode(&buf, img); err != nil {
		t.Fatalf("encode png: %v", err)
	}
	return buf.Bytes()
}

func buildProva42Fixture(t *testing.T) string {
	t.Helper()
	root := filepath.Join(t.TempDir(), "archive_42")

	// R01: RAW + v.1 + v.2 developments.
	writeFile(t, filepath.Join(root, "R01", "raw", "IMG_0010.dng"), makeSynthTIFF(t, MakeModelDateOri{
		makeStr: "SynthCam", model: "RawLab-1", date: "2024:05:10 10:00:00", ori: 1,
	}, 0x01))
	v1 := makeSynthJPEG(t, color.RGBA{R: 120, G: 120, B: 120, A: 255}, MakeModelDateOri{
		makeStr: "SynthCam", model: "RawLab-1", date: "2024:05:10 10:00:00", ori: 1,
	})
	v2 := makeSynthJPEG(t, color.RGBA{R: 20, G: 140, B: 220, A: 255}, MakeModelDateOri{
		makeStr: "SynthCam", model: "RawLab-1", date: "2024:05:10 10:00:00", ori: 1,
	})
	writeFile(t, filepath.Join(root, "R01", "sviluppate", "IMG_0010.jpg"), v1)
	writeFile(t, filepath.Join(root, "R01", "sviluppate", "IMG_0010_v2.jpg"), v2)

	// R02: Analog scan TIFF inside scansione/ + converted JPG in conversione/.
	writeFile(t, filepath.Join(root, "R02", "scansione", "SCAN_01.tif"), makeSynthTIFF(t, MakeModelDateOri{
		makeStr: "SynthScan", model: "Film-1", date: "2023:11:02 09:00:00", ori: 1,
	}, 0x02))
	writeFile(t, filepath.Join(root, "R02", "conversione", "SCAN_01.jpg"), makeSynthJPEG(t, color.RGBA{R: 180, G: 170, B: 150, A: 255}, MakeModelDateOri{
		makeStr: "SynthScan", model: "Film-1", date: "2023:11:02 09:00:00", ori: 1,
	}))

	// TIFF outside scansione/ -> must classify as "developed" (D278).
	writeFile(t, filepath.Join(root, "extra", "EDIT_01.tif"), makeSynthTIFF(t, MakeModelDateOri{
		makeStr: "SynthCam", model: "Mirror-2", date: "2025:01:12 15:00:00", ori: 1,
	}, 0x03))

	// Orphan JPG + exact duplicate elsewhere.
	orphan := makeSynthJPEG(t, color.RGBA{R: 90, G: 60, B: 180, A: 255}, MakeModelDateOri{
		makeStr: "SynthCam", model: "Compact-1", date: "2022:07:03 12:00:00", ori: 1,
	})
	writeFile(t, filepath.Join(root, "orfani", "SOLO_01.jpg"), orphan)
	writeFile(t, filepath.Join(root, "copie", "SOLO_01_dup.jpg"), orphan)

	// Homonyms in different rolls with identical metadata and exact byte size but distinct content.
	metaHom := MakeModelDateOri{makeStr: "SynthCam", model: "Body-X", date: "2024:09:01 12:00:00", ori: 1}
	hA := makeSynthJPEG(t, color.RGBA{R: 210, G: 20, B: 20, A: 255}, metaHom)
	hB := makeSynthJPEG(t, color.RGBA{R: 20, G: 210, B: 20, A: 255}, metaHom)
	sz := max(len(hA), len(hB)) + 48
	writeFile(t, filepath.Join(root, "R01", "DSC_0001.jpg"), padJPEGToSize(t, hA, sz))
	writeFile(t, filepath.Join(root, "R03", "DSC_0001.jpg"), padJPEGToSize(t, hB, sz))

	makeReadOnlyAndCleanup(t, root)
	return root
}

func TestProva42_IdentitaVersioniParentele(t *testing.T) {
	root := buildProva42Fixture(t)
	before := snapshotTree(t, root)
	dbPath := filepath.Join(t.TempDir(), "catalog", "archivista.db")

	rep, err := ScanInventory(root)
	if err != nil {
		t.Fatalf("ScanInventory: %v", err)
	}
	if rep.TotalPresences != 10 || rep.DistinctContents != 9 {
		t.Fatalf("unexpected counts: presences=%d distinct=%d", rep.TotalPresences, rep.DistinctContents)
	}

	// D278 classification check: TIFF inside scansione/ is "scan", TIFF outside is "developed".
	scanRec := recordByRel(t, rep, "R02/scansione/SCAN_01.tif")
	editRec := recordByRel(t, rep, "extra/EDIT_01.tif")
	if scanRec.Kind != "scan" || editRec.Kind != "developed" {
		t.Fatalf("D278 kind mismatch: scan=%s edit=%s", scanRec.Kind, editRec.Kind)
	}

	store, err := OpenStore(dbPath)
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
	}
	defer func() {
		if cerr := store.Close(); cerr != nil {
			t.Errorf("close store: %v", cerr)
		}
	}()

	const t0 int64 = 1_700_000_000_000_000_000
	sum, err := SyncInventoryToCatalog(store, rep, t0)
	if err != nil {
		t.Fatalf("SyncInventoryToCatalog: %v", err)
	}
	if sum.ShotsCreated != 9 {
		t.Fatalf("expected 9 autonomous shots before confirmations, got %d", sum.ShotsCreated)
	}

	proposed, err := store.LineageLinksByStatus("proposed")
	if err != nil {
		t.Fatalf("LineageLinksByStatus: %v", err)
	}

	rawRec := recordByRel(t, rep, "R01/raw/IMG_0010.dng")
	v1Rec := recordByRel(t, rep, "R01/sviluppate/IMG_0010.jpg")
	v2Rec := recordByRel(t, rep, "R01/sviluppate/IMG_0010_v2.jpg")
	homARec := recordByRel(t, rep, "R01/DSC_0001.jpg")
	homBRec := recordByRel(t, rep, "R03/DSC_0001.jpg")
	scanDevRec := recordByRel(t, rep, "R02/conversione/SCAN_01.jpg")

	findLink := func(parent, child string) (LineageLinkRow, bool) {
		for _, l := range proposed {
			if l.ParentSHA256 == parent && l.ChildSHA256 == child {
				return l, true
			}
		}
		return LineageLinkRow{}, false
	}

	// Counter-check P2: homonyms from different rolls must never be proposed or merged.
	if _, ok := findLink(homARec.SHA256, homBRec.SHA256); ok {
		t.Fatalf("homonyms must not produce a lineage proposal")
	}
	if _, ok := findLink(homBRec.SHA256, homARec.SHA256); ok {
		t.Fatalf("homonyms must not produce a lineage proposal")
	}

	linkRawV1, ok := findLink(rawRec.SHA256, v1Rec.SHA256)
	if !ok {
		t.Fatalf("missing raw->v1 proposal; proposed=%+v", proposed)
	}
	linkRawV2, ok := findLink(rawRec.SHA256, v2Rec.SHA256)
	if !ok {
		t.Fatalf("missing raw->v2 proposal; proposed=%+v", proposed)
	}
	linkScan, ok := findLink(scanRec.SHA256, scanDevRec.SHA256)
	if !ok {
		t.Fatalf("missing scan->dev proposal; proposed=%+v", proposed)
	}

	// Reject scan proposal and confirm it stays rejected across re-scan.
	if err := RejectLineage(store, linkScan.ID, t0+1); err != nil {
		t.Fatalf("RejectLineage: %v", err)
	}
	resync, err := SyncInventoryToCatalog(store, rep, t0+2)
	if err != nil {
		t.Fatalf("resync: %v", err)
	}
	if resync.ProposedLinks != 0 || resync.ShotsCreated != 0 {
		t.Fatalf("expected idempotent resync, got %+v", resync)
	}
	rejected, err := store.LineageLinksByStatus("rejected")
	if err != nil || len(rejected) != 1 || rejected[0].ID != linkScan.ID {
		t.Fatalf("rejected link not preserved: %+v err=%v", rejected, err)
	}

	// Confirm raw->v1, pin v1 in Collection A and Collection B.
	shotID, err := ConfirmLineage(store, linkRawV1.ID, t0+10)
	if err != nil {
		t.Fatalf("ConfirmLineage v1: %v", err)
	}
	v1Row, ok, err := store.VersionByContentSHA(v1Rec.SHA256)
	if err != nil || !ok || v1Row.ShotID != shotID || v1Row.VersionNum != 1 || !v1Row.IsLatest {
		t.Fatalf("unexpected v1 row: %+v ok=%v err=%v", v1Row, ok, err)
	}
	colA, err := store.CreateCollection("Raccolta A", t0+11)
	if err != nil {
		t.Fatalf("CreateCollection A: %v", err)
	}
	colB, err := store.CreateCollection("Raccolta B", t0+12)
	if err != nil {
		t.Fatalf("CreateCollection B: %v", err)
	}
	addA, err := store.AddToCollection(colA, shotID, v1Row.ID)
	if err != nil || addA.Status != "added" {
		t.Fatalf("AddToCollection A: %+v err=%v", addA, err)
	}
	dupA, err := store.AddToCollection(colA, shotID, v1Row.ID)
	if err != nil || dupA.Status != "already_present" {
		t.Fatalf("AddToCollection duplicate v1 (D256): %+v err=%v", dupA, err)
	}
	if _, err := store.AddToCollection(colB, shotID, v1Row.ID); err != nil {
		t.Fatalf("AddToCollection B: %v", err)
	}

	// Confirm raw->v2: Esplora shows only v2 (D204), Collections A & B stay pinned on v1 (D205).
	if _, err := ConfirmLineage(store, linkRawV2.ID, t0+20); err != nil {
		t.Fatalf("ConfirmLineage v2: %v", err)
	}
	v2Row, ok, err := store.VersionByContentSHA(v2Rec.SHA256)
	if err != nil || !ok || v2Row.ShotID != shotID || v2Row.VersionNum != 2 || !v2Row.IsLatest {
		t.Fatalf("unexpected v2 row: %+v ok=%v err=%v", v2Row, ok, err)
	}
	explore, err := store.LatestDevelopedForExplore()
	if err != nil {
		t.Fatalf("LatestDevelopedForExplore: %v", err)
	}
	exploreSHAs := make([]string, len(explore))
	for i, e := range explore {
		exploreSHAs[i] = e.ContentSHA256
	}
	if !slices.Contains(exploreSHAs, v2Rec.SHA256) || slices.Contains(exploreSHAs, v1Rec.SHA256) {
		t.Fatalf("D204 violated: explore must include v2 and exclude v1; got %v", exploreSHAs)
	}
	if !slices.Contains(exploreSHAs, recordByRel(t, rep, "orfani/SOLO_01.jpg").SHA256) {
		t.Fatalf("D232 violated: orphan JPG missing from Explore")
	}

	// D277: adding v2 to Collection A returns version_conflict without silent replacement.
	conflict, err := store.AddToCollection(colA, shotID, v2Row.ID)
	if err != nil || conflict.Status != "version_conflict" || conflict.ExistingVersionID != v1Row.ID || conflict.CandidateVersionID != v2Row.ID {
		t.Fatalf("D277 conflict mismatch: %+v err=%v", conflict, err)
	}
	itemsA, err := store.CollectionItems(colA)
	if err != nil || len(itemsA) != 1 || itemsA[0].VersionID != v1Row.ID || !itemsA[0].HasNewerVersion || itemsA[0].LatestVersionID != v2Row.ID {
		t.Fatalf("Collection A before replace mismatch: %+v err=%v", itemsA, err)
	}

	// Explicit replace updates only Collection A, leaving Collection B on v1.
	if err := store.ReplaceCollectionVersion(colA, shotID, v2Row.ID); err != nil {
		t.Fatalf("ReplaceCollectionVersion: %v", err)
	}
	itemsA, err = store.CollectionItems(colA)
	if err != nil || itemsA[0].VersionID != v2Row.ID || itemsA[0].HasNewerVersion {
		t.Fatalf("Collection A after replace mismatch: %+v err=%v", itemsA, err)
	}
	itemsB, err := store.CollectionItems(colB)
	if err != nil || itemsB[0].VersionID != v1Row.ID || !itemsB[0].HasNewerVersion {
		t.Fatalf("Collection B must remain on v1: %+v err=%v", itemsB, err)
	}

	// D236: analysis proposal never overwrites user correction.
	shotKey := fmt.Sprintf("%d", shotID)
	if _, err := store.SaveUserCorrection("shot", shotKey, "place", "Berlino", t0+30); err != nil {
		t.Fatalf("SaveUserCorrection: %v", err)
	}
	pres, err := store.SaveAnalysisProposal("shot", shotKey, "place", "Amburgo", "vision_v2", t0+31)
	if err != nil || !pres.PreservedOverride {
		t.Fatalf("SaveAnalysisProposal mismatch: %+v err=%v", pres, err)
	}
	notes, err := store.ListNotes("shot", shotKey)
	if err != nil || len(notes) != 2 || notes[0].Certainty != "user_override" || notes[0].Value != "Berlino" || notes[1].Certainty != "uncertain" || notes[1].Value != "Amburgo" {
		t.Fatalf("notes history mismatch: %+v err=%v", notes, err)
	}

	// EXPLAIN QUERY PLAN check for new v2 hot queries.
	for name, tc := range map[string]struct {
		q    string
		args []any
	}{
		"explore":    {queryLatestExploreSQL, nil},
		"collection": {queryCollectionItemsSQL, []any{colA}},
		"lineage":    {queryLineageByStatusSQL, []any{"proposed"}},
	} {
		plan, err := store.ExplainQueryPlan(tc.q, tc.args...)
		if err != nil {
			t.Fatalf("EXPLAIN %s: %v", name, err)
		}
		joined := strings.Join(plan, " | ")
		if !strings.Contains(joined, "SEARCH") || !strings.Contains(joined, "INDEX") {
			t.Fatalf("plan %s missing index SEARCH: %s", name, joined)
		}
	}

	after := snapshotTree(t, root)
	if !reflect.DeepEqual(before, after) {
		t.Fatalf("source files modified during Prova 4.2")
	}
}

func TestProva43_RicostruzioneDaBackup(t *testing.T) {
	srcRoot := buildProva42Fixture(t)
	tmp := t.TempDir()
	db1Path := filepath.Join(tmp, "db1", "archivista.db")
	backupPath := filepath.Join(tmp, "backup", "creative.json")

	rep, err := ScanInventory(srcRoot)
	if err != nil {
		t.Fatalf("ScanInventory: %v", err)
	}
	s1, err := OpenStore(db1Path)
	if err != nil {
		t.Fatalf("OpenStore 1: %v", err)
	}
	const t0 int64 = 1_700_000_100_000_000_000
	if _, err := SyncInventoryToCatalog(s1, rep, t0); err != nil {
		t.Fatalf("Sync: %v", err)
	}
	proposed, err := s1.LineageLinksByStatus("proposed")
	if err != nil || len(proposed) == 0 {
		t.Fatalf("no proposals: %v", err)
	}
	rawSHA := recordByRel(t, rep, "R01/raw/IMG_0010.dng").SHA256
	v1SHA := recordByRel(t, rep, "R01/sviluppate/IMG_0010.jpg").SHA256
	v2SHA := recordByRel(t, rep, "R01/sviluppate/IMG_0010_v2.jpg").SHA256
	var shotID int64
	for _, l := range proposed {
		if l.ParentSHA256 == rawSHA && (l.ChildSHA256 == v1SHA || l.ChildSHA256 == v2SHA) {
			shotID, err = ConfirmLineage(s1, l.ID, t0+1)
			if err != nil {
				t.Fatalf("ConfirmLineage: %v", err)
			}
		}
	}
	v1Row, ok, err := s1.VersionByContentSHA(v1SHA)
	if err != nil || !ok {
		t.Fatalf("v1 lookup failed")
	}
	colID, err := s1.CreateCollection("Mostra", t0+2)
	if err != nil {
		t.Fatalf("CreateCollection: %v", err)
	}
	if _, err := s1.AddToCollection(colID, shotID, v1Row.ID); err != nil {
		t.Fatalf("AddToCollection: %v", err)
	}
	if err := s1.UpdateCollectionLayout(colID, shotID, 120.5, -45.25, 1.35); err != nil {
		t.Fatalf("UpdateCollectionLayout: %v", err)
	}
	if _, err := s1.SaveUserCorrection("shot", fmt.Sprintf("%d", shotID), "title", "Luce radente", t0+3); err != nil {
		t.Fatalf("SaveUserCorrection: %v", err)
	}
	if _, err := s1.SaveUncertainNote("shot", fmt.Sprintf("%d", shotID), "year", "2018 o 2019", "note", t0+4); err != nil {
		t.Fatalf("SaveUncertainNote: %v", err)
	}

	if _, err := ExportCreativeBackup(s1, backupPath, t0+5); err != nil {
		t.Fatalf("ExportCreativeBackup: %v", err)
	}
	if err := s1.Close(); err != nil {
		t.Fatalf("close s1: %v", err)
	}

	// Simulate DB loss + relocated photo root.
	if err := os.RemoveAll(filepath.Dir(db1Path)); err != nil {
		t.Fatalf("remove db1: %v", err)
	}
	relocated := filepath.Join(tmp, "relocated_archive")
	for _, r := range rep.Files {
		data, err := os.ReadFile(filepath.Join(srcRoot, filepath.FromSlash(r.RelPath)))
		if err != nil {
			t.Fatalf("read source for relocate: %v", err)
		}
		writeFile(t, filepath.Join(relocated, filepath.FromSlash(r.RelPath)), data)
	}
	makeReadOnlyAndCleanup(t, relocated)

	s2, err := OpenStore(filepath.Join(tmp, "db2", "archivista.db"))
	if err != nil {
		t.Fatalf("OpenStore 2: %v", err)
	}
	defer func() {
		if cerr := s2.Close(); cerr != nil {
			t.Errorf("close s2: %v", cerr)
		}
	}()
	restoreRep, err := RestoreCreativeBackup(s2, backupPath, relocated)
	if err != nil {
		t.Fatalf("RestoreCreativeBackup: %v", err)
	}
	if len(restoreRep.MissingContents) != 0 || restoreRep.RestoredCollections != 1 || restoreRep.RestoredItems != 1 || restoreRep.RestoredNotes != 2 {
		t.Fatalf("unexpected restore report: %+v", restoreRep)
	}
	items, err := s2.CollectionItems(colID)
	if err != nil || len(items) != 1 || items[0].VersionID != v1Row.ID || !items[0].HasNewerVersion ||
		items[0].PosX != 120.5 || items[0].PosY != -45.25 || items[0].Scale != 1.35 {
		t.Fatalf("restored collection item mismatch: %+v err=%v", items, err)
	}
	notes, err := s2.ListNotes("shot", fmt.Sprintf("%d", shotID))
	if err != nil || len(notes) != 2 || notes[0].Value != "Luce radente" || notes[1].Certainty != "uncertain" {
		t.Fatalf("restored notes mismatch: %+v err=%v", notes, err)
	}

	// Counter-check 1: corrupted backup must be rejected.
	corruptPath := filepath.Join(tmp, "backup", "corrupt.json")
	rawBackup, err := os.ReadFile(backupPath)
	if err != nil {
		t.Fatalf("read backup: %v", err)
	}
	corrupted := bytes.Replace(rawBackup, []byte("Luce radente"), []byte("Luce diversa"), 1)
	writeFile(t, corruptPath, corrupted)
	sBad, err := OpenStore(filepath.Join(tmp, "db_bad", "archivista.db"))
	if err != nil {
		t.Fatalf("OpenStore bad: %v", err)
	}
	defer func() {
		if cerr := sBad.Close(); cerr != nil {
			t.Errorf("close sBad: %v", cerr)
		}
	}()
	if _, err := RestoreCreativeBackup(sBad, corruptPath, relocated); !errors.Is(err, ErrBackupCorrupted) {
		t.Fatalf("expected ErrBackupCorrupted, got %v", err)
	}

	// Counter-check 2: one missing file reported without losing other records.
	partialRoot := filepath.Join(tmp, "partial_archive")
	missingRel := "extra/EDIT_01.tif"
	missingSHA := recordByRel(t, rep, missingRel).SHA256
	for _, r := range rep.Files {
		if r.RelPath == missingRel {
			continue
		}
		data, err := os.ReadFile(filepath.Join(srcRoot, filepath.FromSlash(r.RelPath)))
		if err != nil {
			t.Fatalf("read source for partial: %v", err)
		}
		writeFile(t, filepath.Join(partialRoot, filepath.FromSlash(r.RelPath)), data)
	}
	sPartial, err := OpenStore(filepath.Join(tmp, "db_partial", "archivista.db"))
	if err != nil {
		t.Fatalf("OpenStore partial: %v", err)
	}
	defer func() {
		if cerr := sPartial.Close(); cerr != nil {
			t.Errorf("close sPartial: %v", cerr)
		}
	}()
	partialRep, err := RestoreCreativeBackup(sPartial, backupPath, partialRoot)
	if err != nil {
		t.Fatalf("RestoreCreativeBackup partial: %v", err)
	}
	if !slices.Equal(partialRep.MissingContents, []string{missingSHA}) || partialRep.RestoredCollections != 1 || partialRep.RestoredItems != 1 {
		t.Fatalf("unexpected partial restore: %+v", partialRep)
	}
}

func TestProvaP1_InterruzioneRipresaCopia(t *testing.T) {
	tmp := t.TempDir()
	src := filepath.Join(tmp, "card_ro")
	dst := filepath.Join(tmp, "managed_dest")
	for i := 1; i <= 36; i++ {
		img := makeSynthPNG(t, color.RGBA{R: uint8(i * 6), G: uint8(100 + i*2), B: uint8(255 - i*5), A: 255})
		writeFile(t, filepath.Join(src, fmt.Sprintf("ROLL_%02d.png", i)), img)
	}
	writeFile(t, filepath.Join(src, "ROLL_01.xmp"), []byte(synthForeignXMP))
	makeReadOnlyAndCleanup(t, src)
	before := snapshotTree(t, src)

	store, err := OpenStore(filepath.Join(tmp, "catalog", "archivista.db"))
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
	}
	defer func() {
		if cerr := store.Close(); cerr != nil {
			t.Errorf("close store: %v", cerr)
		}
	}()

	// Run 1: interrupt after 18 files.
	r1, err := RunVerifiedIngest(store, IngestOptions{BatchID: "b1", SourceDir: src, DestDir: dst, FailAfterN: 18})
	if !errors.Is(err, ErrIngestInterrupted) || r1.Copied != 18 {
		t.Fatalf("expected interruption at 18, got rep=%+v err=%v", r1, err)
	}
	entries, err := os.ReadDir(dst)
	if err != nil {
		t.Fatalf("readdir dst: %v", err)
	}
	for _, e := range entries {
		if strings.HasSuffix(e.Name(), ".part") {
			t.Fatalf("leftover .part file found: %s", e.Name())
		}
	}

	// Run 2: resume remaining 18 files.
	r2, err := RunVerifiedIngest(store, IngestOptions{BatchID: "b1", SourceDir: src, DestDir: dst})
	if err != nil || r2.Copied != 18 || r2.SkippedExisting != 18 || r2.TotalFiles != 36 {
		t.Fatalf("unexpected resume report: %+v err=%v", r2, err)
	}

	// Run 3: completely idempotent.
	r3, err := RunVerifiedIngest(store, IngestOptions{BatchID: "b1", SourceDir: src, DestDir: dst})
	if err != nil || r3.Copied != 0 || r3.SkippedExisting != 36 {
		t.Fatalf("unexpected idempotent report: %+v err=%v", r3, err)
	}

	after := snapshotTree(t, src)
	if !reflect.DeepEqual(before, after) {
		t.Fatalf("source card or foreign XMP modified during ingest")
	}
}

func TestImportExternalDevelopment(t *testing.T) {
	tmp := t.TempDir()
	extDir := filepath.Join(tmp, "wrong_folder")
	dstDir := filepath.Join(tmp, "managed", "R01", "sviluppate")
	v1Bytes := makeSynthJPEG(t, color.RGBA{R: 50, G: 50, B: 50, A: 255}, MakeModelDateOri{makeStr: "Synth", model: "M1", date: "2025:02:02 10:00:00", ori: 1})
	v2Bytes := makeSynthJPEG(t, color.RGBA{R: 200, G: 100, B: 40, A: 255}, MakeModelDateOri{makeStr: "Synth", model: "M1", date: "2025:02:02 10:00:00", ori: 1})
	initPath := filepath.Join(tmp, "init", "A.jpg")
	extPath := filepath.Join(extDir, "A_ext_v2.jpg")
	writeFile(t, initPath, v1Bytes)
	writeFile(t, extPath, v2Bytes)
	makeReadOnlyAndCleanup(t, extDir)
	beforeExt := snapshotTree(t, extDir)

	store, err := OpenStore(filepath.Join(tmp, "db", "archivista.db"))
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
	}
	defer func() {
		if cerr := store.Close(); cerr != nil {
			t.Errorf("close store: %v", cerr)
		}
	}()
	rep, err := ScanInventory(filepath.Dir(initPath))
	if err != nil {
		t.Fatalf("ScanInventory: %v", err)
	}
	if _, err := SyncInventoryToCatalog(store, rep, 100); err != nil {
		t.Fatalf("Sync: %v", err)
	}
	v1, ok, err := store.VersionByContentSHA(rep.Files[0].SHA256)
	if err != nil || !ok {
		t.Fatalf("v1 missing")
	}
	colID, err := store.CreateCollection("Selezione", 101)
	if err != nil {
		t.Fatalf("CreateCollection: %v", err)
	}
	if _, err := store.AddToCollection(colID, v1.ShotID, v1.ID); err != nil {
		t.Fatalf("AddToCollection: %v", err)
	}

	v2ID, destPath, err := ImportExternalDevelopment(store, v1.ShotID, extPath, dstDir, 102)
	if err != nil {
		t.Fatalf("ImportExternalDevelopment: %v", err)
	}
	if _, err := os.Stat(destPath); err != nil {
		t.Fatalf("imported dev missing: %v", err)
	}
	items, err := store.CollectionItems(colID)
	if err != nil || len(items) != 1 || items[0].VersionID != v1.ID || !items[0].HasNewerVersion || items[0].LatestVersionID != v2ID {
		t.Fatalf("collection pin disturbed: %+v err=%v", items, err)
	}
	afterExt := snapshotTree(t, extDir)
	if !reflect.DeepEqual(beforeExt, afterExt) {
		t.Fatalf("external source modified")
	}
}

func TestMigrazioneV1toV2(t *testing.T) {
	dbPath := filepath.Join(t.TempDir(), "legacy_v1.db")
	rawDB, err := sql.Open("sqlite", dbPath)
	if err != nil {
		t.Fatalf("sql.Open: %v", err)
	}
	if _, err := rawDB.Exec(schemaV1); err != nil {
		t.Fatalf("apply schemaV1: %v", err)
	}
	if _, err := rawDB.Exec("PRAGMA user_version = 1"); err != nil {
		t.Fatalf("set user_version=1: %v", err)
	}
	if err := rawDB.Close(); err != nil {
		t.Fatalf("close rawDB: %v", err)
	}

	store, err := OpenStore(dbPath)
	if err != nil {
		t.Fatalf("OpenStore upgrade: %v", err)
	}
	defer func() {
		if cerr := store.Close(); cerr != nil {
			t.Errorf("close store: %v", cerr)
		}
	}()
	var ver int
	if err := store.db.QueryRow("PRAGMA user_version").Scan(&ver); err != nil {
		t.Fatalf("read user_version: %v", err)
	}
	if ver != len(migrations) {
		t.Fatalf("expected user_version=%d, got %d", len(migrations), ver)
	}
}

func TestFolderClueDatesD278(t *testing.T) {
	clue := ExtractFolderClue("2019-05-14_Berlino/2018_03_prove/2020")
	if !clue.HasDateClue {
		t.Fatalf("expected HasDateClue=true")
	}
	if !slices.Equal(clue.Dates, []string{"2019-05-14", "2018-03"}) {
		t.Fatalf("unexpected dates: %v", clue.Dates)
	}
	if !slices.Equal(clue.Years, []int{2019, 2018, 2020}) {
		t.Fatalf("unexpected years: %v", clue.Years)
	}
	if !slices.Contains(clue.Tokens, "Berlino") || !slices.Contains(clue.Tokens, "prove") {
		t.Fatalf("unexpected tokens: %v", clue.Tokens)
	}
}
