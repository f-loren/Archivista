package core

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"sort"
)

// ErrBackupCorrupted indicates the backup checksum did not match its payload.
var ErrBackupCorrupted = errors.New("creative backup checksum mismatch")

// BackupCollectionItem captures a pinned Collection item and its Preparation layout.
type BackupCollectionItem struct {
	CollectionID int64   `json:"collection_id"`
	ShotID       int64   `json:"shot_id"`
	VersionID    int64   `json:"version_id"`
	SortOrder    int     `json:"sort_order"`
	PosX         float64 `json:"pos_x"`
	PosY         float64 `json:"pos_y"`
	Scale        float64 `json:"scale"`
}

// CreativeBackupPayload holds portable intellectual state independent of disk paths.
type CreativeBackupPayload struct {
	Shots               []ShotRow              `json:"shots"`
	Versions            []VersionRow           `json:"versions"`
	LineageLinks        []LineageLinkRow       `json:"lineage_links"`
	NotesAndCorrections []NoteRow              `json:"notes_and_corrections"`
	Collections         []CollectionRow        `json:"collections"`
	CollectionItems     []BackupCollectionItem `json:"collection_items"`
	RequiredContents    []string               `json:"required_contents"`
}

// CreativeBackup wraps the versioned payload and its SHA-256 integrity checksum.
type CreativeBackup struct {
	FormatVersion  int                   `json:"format_version"`
	GeneratedAtNS  int64                 `json:"generated_at_ns"`
	ChecksumSHA256 string                `json:"checksum_sha256"`
	Payload        CreativeBackupPayload `json:"payload"`
}

// RestoreReport summarizes what was reconstructed and which content digests were missing.
type RestoreReport struct {
	RestoredShots       int
	RestoredVersions    int
	RestoredLinks       int
	RestoredNotes       int
	RestoredCollections int
	RestoredItems       int
	MissingContents     []string
}

func payloadChecksum(p CreativeBackupPayload) (string, error) {
	b, err := json.Marshal(p)
	if err != nil {
		return "", err
	}
	sum := sha256.Sum256(b)
	return hex.EncodeToString(sum[:]), nil
}

// ExportCreativeBackup writes a verified, atomic JSON snapshot of creative state (Prova 4.3).
func ExportCreativeBackup(store *Store, outPath string, nowNS int64) (*CreativeBackup, error) {
	payload, err := readBackupPayload(store)
	if err != nil {
		return nil, err
	}
	checksum, err := payloadChecksum(payload)
	if err != nil {
		return nil, err
	}
	backup := &CreativeBackup{
		FormatVersion:  1,
		GeneratedAtNS:  nowNS,
		ChecksumSHA256: checksum,
		Payload:        payload,
	}
	raw, err := json.MarshalIndent(backup, "", "  ")
	if err != nil {
		return nil, err
	}
	if err := os.MkdirAll(filepath.Dir(outPath), 0o755); err != nil {
		return nil, err
	}
	tmpPath := outPath + ".tmp"
	f, err := os.OpenFile(tmpPath, os.O_CREATE|os.O_WRONLY|os.O_TRUNC, 0o644)
	if err != nil {
		return nil, err
	}
	if _, err := f.Write(raw); err != nil {
		return nil, errors.Join(err, f.Close(), os.Remove(tmpPath))
	}
	if err := f.Sync(); err != nil {
		return nil, errors.Join(err, f.Close(), os.Remove(tmpPath))
	}
	if err := f.Close(); err != nil {
		return nil, errors.Join(err, os.Remove(tmpPath))
	}
	if err := os.Rename(tmpPath, outPath); err != nil {
		return nil, errors.Join(err, os.Remove(tmpPath))
	}
	return backup, nil
}

func readBackupPayload(store *Store) (p CreativeBackupPayload, err error) {
	// Shots.
	sRows, err := store.db.Query(
		`SELECT id, origin_kind, origin_label, capture_date_exif, camera_model, created_at_ns FROM shots ORDER BY id`,
	)
	if err != nil {
		return p, err
	}
	defer func() {
		if cerr := sRows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	for sRows.Next() {
		var r ShotRow
		if err := sRows.Scan(&r.ID, &r.OriginKind, &r.OriginLabel, &r.CaptureDateExif, &r.CameraModel, &r.CreatedAtNS); err != nil {
			return p, err
		}
		p.Shots = append(p.Shots, r)
	}
	if err := sRows.Err(); err != nil {
		return p, err
	}

	// Versions.
	vRows, err := store.db.Query(
		`SELECT id, shot_id, content_sha256, version_num, role, is_latest, created_at_ns FROM versions ORDER BY id`,
	)
	if err != nil {
		return p, err
	}
	defer func() {
		if cerr := vRows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	reqSet := make(map[string]struct{})
	for vRows.Next() {
		var v VersionRow
		var latest int
		if err := vRows.Scan(&v.ID, &v.ShotID, &v.ContentSHA256, &v.VersionNum, &v.Role, &latest, &v.CreatedAtNS); err != nil {
			return p, err
		}
		v.IsLatest = latest != 0
		reqSet[v.ContentSHA256] = struct{}{}
		p.Versions = append(p.Versions, v)
	}
	if err := vRows.Err(); err != nil {
		return p, err
	}

	// Lineage links.
	lRows, err := store.db.Query(
		`SELECT id, parent_sha256, child_sha256, kind, status, reason, updated_at_ns FROM lineage_links ORDER BY id`,
	)
	if err != nil {
		return p, err
	}
	defer func() {
		if cerr := lRows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	for lRows.Next() {
		var l LineageLinkRow
		if err := lRows.Scan(&l.ID, &l.ParentSHA256, &l.ChildSHA256, &l.Kind, &l.Status, &l.Reason, &l.UpdatedAtNS); err != nil {
			return p, err
		}
		reqSet[l.ParentSHA256] = struct{}{}
		reqSet[l.ChildSHA256] = struct{}{}
		p.LineageLinks = append(p.LineageLinks, l)
	}
	if err := lRows.Err(); err != nil {
		return p, err
	}

	// Notes & corrections.
	nRows, err := store.db.Query(
		`SELECT id, target_kind, target_id, field, value, certainty, source, created_at_ns FROM notes_and_corrections ORDER BY id`,
	)
	if err != nil {
		return p, err
	}
	defer func() {
		if cerr := nRows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	for nRows.Next() {
		var n NoteRow
		if err := nRows.Scan(&n.ID, &n.TargetKind, &n.TargetID, &n.Field, &n.Value, &n.Certainty, &n.Source, &n.CreatedAtNS); err != nil {
			return p, err
		}
		p.NotesAndCorrections = append(p.NotesAndCorrections, n)
	}
	if err := nRows.Err(); err != nil {
		return p, err
	}

	// Collections.
	cRows, err := store.db.Query(`SELECT id, name, created_at_ns FROM collections ORDER BY id`)
	if err != nil {
		return p, err
	}
	defer func() {
		if cerr := cRows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	for cRows.Next() {
		var c CollectionRow
		if err := cRows.Scan(&c.ID, &c.Name, &c.CreatedAtNS); err != nil {
			return p, err
		}
		p.Collections = append(p.Collections, c)
	}
	if err := cRows.Err(); err != nil {
		return p, err
	}

	// Collection items.
	ciRows, err := store.db.Query(
		`SELECT collection_id, shot_id, version_id, sort_order, pos_x, pos_y, scale
		 FROM collection_items ORDER BY collection_id, sort_order, shot_id`,
	)
	if err != nil {
		return p, err
	}
	defer func() {
		if cerr := ciRows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	for ciRows.Next() {
		var it BackupCollectionItem
		if err := ciRows.Scan(&it.CollectionID, &it.ShotID, &it.VersionID, &it.SortOrder, &it.PosX, &it.PosY, &it.Scale); err != nil {
			return p, err
		}
		p.CollectionItems = append(p.CollectionItems, it)
	}
	if err := ciRows.Err(); err != nil {
		return p, err
	}

	for sha := range reqSet {
		p.RequiredContents = append(p.RequiredContents, sha)
	}
	sort.Strings(p.RequiredContents)
	return p, nil
}

// RestoreCreativeBackup rebuilds creative state into store from backupPath and relocatedPhotoRoot,
// re-linking every file by full SHA-256 regardless of moved disk paths (D156, Prova 4.3).
func RestoreCreativeBackup(store *Store, backupPath, relocatedPhotoRoot string) (*RestoreReport, error) {
	raw, err := os.ReadFile(backupPath)
	if err != nil {
		return nil, err
	}
	var backup CreativeBackup
	if err := json.Unmarshal(raw, &backup); err != nil {
		return nil, err
	}
	gotChecksum, err := payloadChecksum(backup.Payload)
	if err != nil {
		return nil, err
	}
	if gotChecksum != backup.ChecksumSHA256 {
		return nil, ErrBackupCorrupted
	}

	inv, err := ScanInventory(relocatedPhotoRoot)
	if err != nil {
		return nil, err
	}
	if err := store.SaveInventory(inv); err != nil {
		return nil, err
	}

	presentSHA := make(map[string]struct{}, len(inv.Files))
	for _, r := range inv.Files {
		presentSHA[r.SHA256] = struct{}{}
	}
	rep := &RestoreReport{}
	for _, sha := range backup.Payload.RequiredContents {
		if _, ok := presentSHA[sha]; !ok {
			rep.MissingContents = append(rep.MissingContents, sha)
		}
	}

	tx, err := store.db.Begin()
	if err != nil {
		return nil, err
	}

	restoredShots := make(map[int64]struct{})
	shotsWithPresentVersion := make(map[int64]struct{})
	for _, v := range backup.Payload.Versions {
		if _, ok := presentSHA[v.ContentSHA256]; ok {
			shotsWithPresentVersion[v.ShotID] = struct{}{}
		}
	}
	for _, s := range backup.Payload.Shots {
		if _, ok := shotsWithPresentVersion[s.ID]; !ok {
			continue
		}
		if _, err := tx.Exec(
			`INSERT INTO shots (id, origin_kind, origin_label, capture_date_exif, camera_model, created_at_ns)
			 VALUES (?1, ?2, ?3, ?4, ?5, ?6)`,
			s.ID, s.OriginKind, s.OriginLabel, s.CaptureDateExif, s.CameraModel, s.CreatedAtNS,
		); err != nil {
			return nil, errors.Join(err, tx.Rollback())
		}
		restoredShots[s.ID] = struct{}{}
		rep.RestoredShots++
	}

	restoredVersions := make(map[int64]struct{})
	for _, v := range backup.Payload.Versions {
		if _, ok := presentSHA[v.ContentSHA256]; !ok {
			continue
		}
		if _, ok := restoredShots[v.ShotID]; !ok {
			continue
		}
		isLatest := 0
		if v.IsLatest {
			isLatest = 1
		}
		if _, err := tx.Exec(
			`INSERT INTO versions (id, shot_id, content_sha256, version_num, role, is_latest, created_at_ns)
			 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)`,
			v.ID, v.ShotID, v.ContentSHA256, v.VersionNum, v.Role, isLatest, v.CreatedAtNS,
		); err != nil {
			return nil, errors.Join(err, tx.Rollback())
		}
		restoredVersions[v.ID] = struct{}{}
		rep.RestoredVersions++
	}

	for _, l := range backup.Payload.LineageLinks {
		if _, ok := presentSHA[l.ParentSHA256]; !ok {
			continue
		}
		if _, ok := presentSHA[l.ChildSHA256]; !ok {
			continue
		}
		if _, err := tx.Exec(
			`INSERT INTO lineage_links (id, parent_sha256, child_sha256, kind, status, reason, updated_at_ns)
			 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)`,
			l.ID, l.ParentSHA256, l.ChildSHA256, l.Kind, l.Status, l.Reason, l.UpdatedAtNS,
		); err != nil {
			return nil, errors.Join(err, tx.Rollback())
		}
		rep.RestoredLinks++
	}

	for _, n := range backup.Payload.NotesAndCorrections {
		if _, err := tx.Exec(
			`INSERT INTO notes_and_corrections (id, target_kind, target_id, field, value, certainty, source, created_at_ns)
			 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)`,
			n.ID, n.TargetKind, n.TargetID, n.Field, n.Value, n.Certainty, n.Source, n.CreatedAtNS,
		); err != nil {
			return nil, errors.Join(err, tx.Rollback())
		}
		rep.RestoredNotes++
	}

	for _, c := range backup.Payload.Collections {
		if _, err := tx.Exec(
			`INSERT INTO collections (id, name, created_at_ns) VALUES (?1, ?2, ?3)`,
			c.ID, c.Name, c.CreatedAtNS,
		); err != nil {
			return nil, errors.Join(err, tx.Rollback())
		}
		rep.RestoredCollections++
	}

	for _, it := range backup.Payload.CollectionItems {
		if _, ok := restoredShots[it.ShotID]; !ok {
			continue
		}
		if _, ok := restoredVersions[it.VersionID]; !ok {
			continue
		}
		if _, err := tx.Exec(
			`INSERT INTO collection_items (collection_id, shot_id, version_id, sort_order, pos_x, pos_y, scale)
			 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)`,
			it.CollectionID, it.ShotID, it.VersionID, it.SortOrder, it.PosX, it.PosY, it.Scale,
		); err != nil {
			return nil, errors.Join(err, tx.Rollback())
		}
		rep.RestoredItems++
	}

	if err := tx.Commit(); err != nil {
		return nil, err
	}
	return rep, nil
}
