package core

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"sort"
	"strings"
)

var (
	rawExtensions = map[string]struct{}{
		".dng": {}, ".nef": {}, ".nrw": {}, ".cr2": {}, ".cr3": {},
		".arw": {}, ".raf": {}, ".orf": {}, ".rw2": {}, ".pef": {},
		".srw": {}, ".3fr": {}, ".iiq": {},
	}
	developedExtensions = map[string]struct{}{
		".jpg": {}, ".jpeg": {}, ".tif": {}, ".tiff": {},
		".png": {}, ".heic": {}, ".heif": {},
	}
	tiffExifExtensions = map[string]struct{}{
		".tif": {}, ".tiff": {}, ".dng": {}, ".nef": {}, ".arw": {},
		".cr2": {}, ".orf": {}, ".pef": {}, ".rw2": {}, ".srw": {},
	}
)

// PhotoRecord represents a single physical file presence observed in read-only scan mode.
type PhotoRecord struct {
	RelPath   string      `json:"rel_path"`
	Name      string      `json:"name"`
	Ext       string      `json:"ext"`
	Kind      string      `json:"kind"` // "raw" or "developed"
	SizeBytes int64       `json:"size_bytes"`
	MtimeNS   int64       `json:"mtime_ns"`
	SHA256    string      `json:"sha256"`
	Exif      ExifMeta    `json:"exif"`
	Folder    FolderClue  `json:"folder"`
	XMP       *XmpSidecar `json:"xmp,omitempty"`
	Flags     []string    `json:"flags"`
}

// DuplicateGroup lists distinct physical presences with identical full SHA-256 content.
type DuplicateGroup struct {
	SHA256   string   `json:"sha256"`
	RelPaths []string `json:"rel_paths"`
}

// CollisionGroup lists files sharing name, model, EXIF date, and byte size with different SHA-256.
type CollisionGroup struct {
	Key          string   `json:"key"`
	FileName     string   `json:"file_name"`
	Model        string   `json:"model"`
	DateOriginal string   `json:"date_original"`
	SizeBytes    int64    `json:"size_bytes"`
	RelPaths     []string `json:"rel_paths"`
	SHA256s      []string `json:"sha256s"`
}

// InventoryReport summarizes a non-destructive scan without auto-merging duplicates or collisions.
type InventoryReport struct {
	TotalPresences   int              `json:"total_presences"`
	DistinctContents int              `json:"distinct_contents"`
	DuplicateGroups  []DuplicateGroup `json:"duplicate_groups"`
	CollisionGroups  []CollisionGroup `json:"collision_groups"`
	XmpSidecars      int              `json:"xmp_sidecars"`
	Files            []PhotoRecord    `json:"files"`
}

// SHA256File computes the full streaming SHA-256 digest of a file without modifying it.
func SHA256File(path string) (digest string, size int64, err error) {
	f, err := os.Open(path)
	if err != nil {
		return "", 0, err
	}
	defer func() {
		if cerr := f.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	h := sha256.New()
	n, err := io.Copy(h, f)
	if err != nil {
		return "", 0, err
	}
	return hex.EncodeToString(h.Sum(nil)), n, nil
}

// ScanInventory performs a strictly read-only inventory of rootDir.
func ScanInventory(rootDir string) (*InventoryReport, error) {
	var records []PhotoRecord
	dirRawStems := make(map[string]map[string]struct{})
	dirDevStems := make(map[string]map[string]struct{})

	err := filepath.WalkDir(rootDir, func(path string, d fs.DirEntry, walkErr error) error {
		if walkErr != nil {
			return walkErr
		}
		name := d.Name()
		if strings.HasPrefix(name, ".") {
			if d.IsDir() {
				return filepath.SkipDir
			}
			return nil
		}
		if d.IsDir() {
			return nil
		}
		ext := strings.ToLower(filepath.Ext(name))
		kind := ""
		if _, ok := rawExtensions[ext]; ok {
			kind = "raw"
		} else if _, ok := developedExtensions[ext]; ok {
			kind = "developed"
		} else {
			return nil
		}

		info, err := d.Info()
		if err != nil {
			return err
		}
		rel, err := filepath.Rel(rootDir, path)
		if err != nil {
			return err
		}
		relSlash := filepath.ToSlash(rel)
		relDir := filepath.ToSlash(filepath.Dir(rel))
		if relDir == "." {
			relDir = ""
		}

		sum, size, err := SHA256File(path)
		if err != nil {
			return fmt.Errorf("sha256 %s: %w", relSlash, err)
		}

		meta := ExifMeta{Orientation: 1}
		switch {
		case ext == ".jpg" || ext == ".jpeg":
			meta, err = ReadJPEGExif(path)
			if err != nil {
				return fmt.Errorf("exif jpeg %s: %w", relSlash, err)
			}
		default:
			if _, ok := tiffExifExtensions[ext]; ok {
				meta, err = ReadTIFFExif(path)
				if err != nil {
					return fmt.Errorf("exif tiff %s: %w", relSlash, err)
				}
			}
		}

		xmp, err := findSidecar(rootDir, path)
		if err != nil {
			return fmt.Errorf("xmp %s: %w", relSlash, err)
		}

		stem := strings.ToLower(strings.TrimSuffix(name, filepath.Ext(name)))
		if kind == "raw" {
			if dirRawStems[relDir] == nil {
				dirRawStems[relDir] = make(map[string]struct{})
			}
			dirRawStems[relDir][stem] = struct{}{}
		} else {
			if dirDevStems[relDir] == nil {
				dirDevStems[relDir] = make(map[string]struct{})
			}
			dirDevStems[relDir][stem] = struct{}{}
		}

		records = append(records, PhotoRecord{
			RelPath:   relSlash,
			Name:      name,
			Ext:       ext,
			Kind:      kind,
			SizeBytes: size,
			MtimeNS:   info.ModTime().UnixNano(),
			SHA256:    sum,
			Exif:      meta,
			Folder:    ExtractFolderClue(relDir),
			XMP:       xmp,
		})
		return nil
	})
	if err != nil {
		return nil, err
	}

	sort.Slice(records, func(i, j int) bool {
		return records[i].RelPath < records[j].RelPath
	})

	bySHA := make(map[string][]int)
	type collisionKey struct {
		name  string
		model string
		date  string
		size  int64
	}
	byCollision := make(map[collisionKey][]int)
	xmpCount := 0

	for i := range records {
		r := &records[i]
		bySHA[r.SHA256] = append(bySHA[r.SHA256], i)
		if r.XMP != nil {
			xmpCount++
		}
		ck := collisionKey{
			name:  strings.ToLower(r.Name),
			model: r.Exif.Model,
			date:  r.Exif.DateOriginal,
			size:  r.SizeBytes,
		}
		byCollision[ck] = append(byCollision[ck], i)
	}

	dupSet := make(map[string]struct{})
	var dupGroups []DuplicateGroup
	for sha, idxs := range bySHA {
		if len(idxs) < 2 {
			continue
		}
		paths := make([]string, len(idxs))
		for k, idx := range idxs {
			paths[k] = records[idx].RelPath
		}
		dupSet[sha] = struct{}{}
		dupGroups = append(dupGroups, DuplicateGroup{SHA256: sha, RelPaths: paths})
	}
	sort.Slice(dupGroups, func(i, j int) bool {
		return dupGroups[i].SHA256 < dupGroups[j].SHA256
	})

	collisionIdxs := make(map[int]struct{})
	var colGroups []CollisionGroup
	for ck, idxs := range byCollision {
		if len(idxs) < 2 {
			continue
		}
		distinct := make(map[string]struct{})
		var paths []string
		var shas []string
		for _, idx := range idxs {
			rec := records[idx]
			paths = append(paths, rec.RelPath)
			if _, ok := distinct[rec.SHA256]; !ok {
				distinct[rec.SHA256] = struct{}{}
				shas = append(shas, rec.SHA256)
			}
		}
		if len(distinct) < 2 {
			continue
		}
		for _, idx := range idxs {
			collisionIdxs[idx] = struct{}{}
		}
		sort.Strings(shas)
		colGroups = append(colGroups, CollisionGroup{
			Key:          fmt.Sprintf("%s|%s|%s|%d", ck.name, ck.model, ck.date, ck.size),
			FileName:     records[idxs[0]].Name,
			Model:        ck.model,
			DateOriginal: ck.date,
			SizeBytes:    ck.size,
			RelPaths:     paths,
			SHA256s:      shas,
		})
	}
	sort.Slice(colGroups, func(i, j int) bool {
		return colGroups[i].Key < colGroups[j].Key
	})

	for i := range records {
		r := &records[i]
		stem := strings.ToLower(strings.TrimSuffix(r.Name, filepath.Ext(r.Name)))
		dir := r.Folder.RawRelDir
		var flags []string

		if r.Kind == "raw" {
			if _, ok := dirDevStems[dir][stem]; !ok {
				flags = append(flags, "raw_no_development")
			}
			if !r.Exif.HasPreview {
				flags = append(flags, "raw_no_preview")
			}
		} else {
			if _, ok := dirRawStems[dir][stem]; !ok {
				flags = append(flags, "jpg_without_raw")
			}
		}
		if r.Exif.DateOriginal == "" {
			flags = append(flags, "no_exif_date")
		}
		if r.Folder.HasDateClue {
			flags = append(flags, "has_folder_date_clue")
		}
		if r.XMP != nil && r.XMP.IsForeign {
			flags = append(flags, "xmp_foreign_preserved")
		}
		if _, ok := dupSet[r.SHA256]; ok {
			flags = append(flags, "duplicate_exact")
		}
		if _, ok := collisionIdxs[i]; ok {
			flags = append(flags, "collision_same_meta_diff_content")
		}
		r.Flags = flags
	}

	return &InventoryReport{
		TotalPresences:   len(records),
		DistinctContents: len(bySHA),
		DuplicateGroups:  dupGroups,
		CollisionGroups:  colGroups,
		XmpSidecars:      xmpCount,
		Files:            records,
	}, nil
}

func findSidecar(rootDir, photoPath string) (*XmpSidecar, error) {
	candidates := []string{
		photoPath + ".xmp",
		strings.TrimSuffix(photoPath, filepath.Ext(photoPath)) + ".xmp",
	}
	for _, cand := range candidates {
		info, err := os.Stat(cand)
		if err != nil {
			if os.IsNotExist(err) {
				continue
			}
			return nil, err
		}
		if info.IsDir() {
			continue
		}
		rel, err := filepath.Rel(rootDir, cand)
		if err != nil {
			return nil, err
		}
		return ReadXMP(cand, rel)
	}
	return nil, nil
}
