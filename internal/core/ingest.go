package core

import (
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"time"
)

// ErrIngestInterrupted is returned when a verified copy batch stops early via FailAfterN.
var ErrIngestInterrupted = errors.New("ingest interrupted")

// IngestOptions configures a read-only-source, resumable verified copy batch.
type IngestOptions struct {
	BatchID    string
	SourceDir  string
	DestDir    string
	FailAfterN int
}

// IngestReport summarizes the outcome of a verified ingest batch.
type IngestReport struct {
	BatchID         string
	Copied          int
	SkippedExisting int
	TotalFiles      int
	DestPaths       []string
}

// RunVerifiedIngest copies photographic files from SourceDir to DestDir using atomic
// .part -> Sync -> SHA-256 verify -> Rename semantics, resumable via ingest_journal (P1, D200).
func RunVerifiedIngest(store *Store, opts IngestOptions) (*IngestReport, error) {
	if opts.BatchID == "" {
		return nil, errors.New("batch ID is required")
	}
	if err := os.MkdirAll(opts.DestDir, 0o755); err != nil {
		return nil, err
	}

	var srcFiles []string
	err := filepath.WalkDir(opts.SourceDir, func(path string, d fs.DirEntry, walkErr error) error {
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
		rel, err := filepath.Rel(opts.SourceDir, path)
		if err != nil {
			return err
		}
		ext := strings.ToLower(filepath.Ext(name))
		if classifyPhotoKind(ext, filepath.ToSlash(filepath.Dir(rel))) == "" {
			return nil
		}
		srcFiles = append(srcFiles, filepath.ToSlash(rel))
		return nil
	})
	if err != nil {
		return nil, err
	}
	sort.Strings(srcFiles)

	rep := &IngestReport{
		BatchID:    opts.BatchID,
		TotalFiles: len(srcFiles),
	}
	copiedThisRun := 0

	for _, rel := range srcFiles {
		srcPath := filepath.Join(opts.SourceDir, filepath.FromSlash(rel))
		destPath := filepath.Join(opts.DestDir, filepath.FromSlash(rel))
		srcSHA, _, err := SHA256File(srcPath)
		if err != nil {
			return rep, fmt.Errorf("hash source %s: %w", rel, err)
		}
		nowNS := time.Now().UnixNano()

		if _, err := store.db.Exec(
			`INSERT INTO ingest_journal (batch_id, source_rel_path, dest_rel_path, expected_sha256, status, updated_at_ns)
			 VALUES (?1, ?2, ?3, ?4, 'pending', ?5)
			 ON CONFLICT(batch_id, source_rel_path) DO NOTHING`,
			opts.BatchID, rel, rel, srcSHA, nowNS,
		); err != nil {
			return rep, err
		}

		skipped, err := copyVerifiedAtomic(srcPath, destPath, srcSHA)
		if err != nil {
			if _, jerr := store.db.Exec(
				`UPDATE ingest_journal SET status = 'failed', updated_at_ns = ?3
				 WHERE batch_id = ?1 AND source_rel_path = ?2`,
				opts.BatchID, rel, time.Now().UnixNano(),
			); jerr != nil {
				return rep, errors.Join(err, jerr)
			}
			return rep, err
		}

		status := "copied"
		if skipped {
			status = "skipped_existing"
			rep.SkippedExisting++
		} else {
			rep.Copied++
			copiedThisRun++
		}
		rep.DestPaths = append(rep.DestPaths, destPath)

		if _, err := store.db.Exec(
			`UPDATE ingest_journal SET status = ?3, expected_sha256 = ?4, updated_at_ns = ?5
			 WHERE batch_id = ?1 AND source_rel_path = ?2`,
			opts.BatchID, rel, status, srcSHA, time.Now().UnixNano(),
		); err != nil {
			return rep, err
		}

		if opts.FailAfterN > 0 && copiedThisRun >= opts.FailAfterN {
			return rep, ErrIngestInterrupted
		}
	}

	return rep, nil
}

// copyVerifiedAtomic copies src to dst via dst+".part", fsyncs, verifies SHA-256, and renames.
// If dst already exists with the same SHA-256, it returns skipped=true without rewriting.
// If dst already exists with different bytes, it returns an error without overwriting.
func copyVerifiedAtomic(src, dst, expectedSHA string) (skipped bool, err error) {
	if _, statErr := os.Stat(dst); statErr == nil {
		existingSHA, _, herr := SHA256File(dst)
		if herr != nil {
			return false, herr
		}
		if existingSHA == expectedSHA {
			return true, nil
		}
		return false, fmt.Errorf("destination exists with different content, refusing overwrite: %s", dst)
	} else if !os.IsNotExist(statErr) {
		return false, statErr
	}

	if err := os.MkdirAll(filepath.Dir(dst), 0o755); err != nil {
		return false, err
	}
	partPath := dst + ".part"
	cleanupPart := true
	defer func() {
		if cleanupPart {
			if rerr := os.Remove(partPath); rerr != nil && !os.IsNotExist(rerr) && err == nil {
				err = rerr
			}
		}
	}()

	srcFile, err := os.Open(src)
	if err != nil {
		return false, err
	}
	outFile, err := os.OpenFile(partPath, os.O_CREATE|os.O_WRONLY|os.O_TRUNC, 0o644)
	if err != nil {
		return false, errors.Join(err, srcFile.Close())
	}
	if _, err := io.Copy(outFile, srcFile); err != nil {
		return false, errors.Join(err, outFile.Close(), srcFile.Close())
	}
	if err := srcFile.Close(); err != nil {
		return false, errors.Join(err, outFile.Close())
	}
	if err := outFile.Sync(); err != nil {
		return false, errors.Join(err, outFile.Close())
	}
	if err := outFile.Close(); err != nil {
		return false, err
	}

	gotSHA, _, err := SHA256File(partPath)
	if err != nil {
		return false, err
	}
	if gotSHA != expectedSHA {
		return false, fmt.Errorf("sha256 mismatch on copied file %s: got %s want %s", dst, gotSHA, expectedSHA)
	}
	if err := os.Rename(partPath, dst); err != nil {
		return false, err
	}
	cleanupPart = false
	return false, nil
}

// ImportExternalDevelopment imports a development saved outside the managed folder (D234),
// verifies its copy atomically, records its presence, and registers it as the latest developed version of shotID.
func ImportExternalDevelopment(store *Store, shotID int64, srcDevPath, destDir string, nowNS int64) (versionID int64, destPath string, err error) {
	sha, size, err := SHA256File(srcDevPath)
	if err != nil {
		return 0, "", err
	}
	baseName := filepath.Base(srcDevPath)
	destPath = filepath.Join(destDir, baseName)
	if _, err := copyVerifiedAtomic(srcDevPath, destPath, sha); err != nil {
		return 0, "", err
	}

	ext := strings.ToLower(filepath.Ext(baseName))
	meta := ExifMeta{Orientation: 1}
	switch {
	case ext == ".jpg" || ext == ".jpeg":
		meta, err = ReadJPEGExif(destPath)
		if err != nil {
			return 0, "", err
		}
	default:
		if _, ok := tiffExifExtensions[ext]; ok {
			meta, err = ReadTIFFExif(destPath)
			if err != nil {
				return 0, "", err
			}
		}
	}

	info, err := os.Stat(destPath)
	if err != nil {
		return 0, "", err
	}
	rec := PhotoRecord{
		RelPath:   filepath.ToSlash(baseName),
		Name:      baseName,
		Ext:       ext,
		Kind:      "developed",
		SizeBytes: size,
		MtimeNS:   info.ModTime().UnixNano(),
		SHA256:    sha,
		Exif:      meta,
		Folder:    ExtractFolderClue(""),
	}
	if err := store.SaveInventory(&InventoryReport{
		TotalPresences:   1,
		DistinctContents: 1,
		Files:            []PhotoRecord{rec},
	}); err != nil {
		return 0, "", err
	}

	versionID, _, err = store.AddVersionToShot(shotID, sha, "developed", nowNS)
	if err != nil {
		return 0, "", err
	}
	return versionID, destPath, nil
}
