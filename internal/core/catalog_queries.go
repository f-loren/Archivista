package core

import (
	"database/sql"
	"encoding/json"
	"errors"
	"fmt"
	"sort"
	"strconv"
	"strings"
)

// ErrSimulatedCrash is returned when SaveBatchToCollection trips its test failpoint before commit.
var ErrSimulatedCrash = errors.New("simulated crash before commit")

// Exported SQL constants for EXPLAIN QUERY PLAN verification in tests.
const (
	QueryExplorePhotosSQL = `
SELECT v.shot_id, v.id, v.version_num, v.content_sha256,
       c.width, c.height, c.exif_orientation,
       s.origin_kind, s.origin_label, s.capture_date_exif, s.camera_model,
       (SELECT p.file_name FROM presences p WHERE p.sha256 = v.content_sha256 ORDER BY p.rel_path LIMIT 1) AS file_name,
       (SELECT p.rel_path FROM presences p WHERE p.sha256 = v.content_sha256 ORDER BY p.rel_path LIMIT 1) AS rel_path,
       (SELECT p.folder_rel_dir FROM presences p WHERE p.sha256 = v.content_sha256 ORDER BY p.rel_path LIMIT 1) AS folder_rel_dir,
       (SELECT p.folder_dates_json FROM presences p WHERE p.sha256 = v.content_sha256 ORDER BY p.rel_path LIMIT 1) AS folder_dates_json,
       (SELECT p.folder_years_json FROM presences p WHERE p.sha256 = v.content_sha256 ORDER BY p.rel_path LIMIT 1) AS folder_years_json,
       (SELECT p.folder_tokens_json FROM presences p WHERE p.sha256 = v.content_sha256 ORDER BY p.rel_path LIMIT 1) AS folder_tokens_json,
       (SELECT p.xmp_subjects_json FROM presences p WHERE p.sha256 = v.content_sha256 ORDER BY p.rel_path LIMIT 1) AS xmp_subjects_json,
       (SELECT p.flags_json FROM presences p WHERE p.sha256 = v.content_sha256 ORDER BY p.rel_path LIMIT 1) AS flags_json,
       (SELECT COUNT(*) FROM versions v2 WHERE v2.shot_id = v.shot_id) AS version_count,
       (SELECT COUNT(*) FROM versions v3 WHERE v3.shot_id = v.shot_id AND v3.role IN ('original_raw','original_scan')) AS original_count
FROM versions v
JOIN shots s ON s.id = v.shot_id
JOIN contents c ON c.sha256 = v.content_sha256
WHERE v.role = 'developed' AND v.is_latest = 1
ORDER BY v.shot_id`

	QueryContentRelPathSQL = `
SELECT p.rel_path, p.ext, c.kind
FROM presences p
JOIN contents c ON c.sha256 = p.sha256
WHERE p.sha256 = ?1
ORDER BY p.rel_path
LIMIT 1`

	QueryArchiveGroupShotsSQL = `
SELECT s.id, s.origin_kind, s.origin_label, s.capture_date_exif, s.camera_model
FROM shots s
WHERE s.origin_kind = ?1 AND s.origin_label = ?2
ORDER BY s.capture_date_exif, s.id`

	QueryDraftItemsSQL = `
SELECT draft_id, shot_id, version_id, content_sha256, sort_order, pos_x, pos_y, scale
FROM draft_items
WHERE draft_id = ?1
ORDER BY sort_order, shot_id`

	QueryRecoveryByKindSQL = `
SELECT payload_json, updated_at_ns
FROM recovery_journal
WHERE kind = ?1
ORDER BY id DESC
LIMIT 1`

	QueryShotVersionsSQL = `
SELECT v.id, v.shot_id, v.content_sha256, v.version_num, v.role, v.is_latest, v.created_at_ns,
       c.width, c.height,
       COALESCE((SELECT p.rel_path FROM presences p WHERE p.sha256 = v.content_sha256 ORDER BY p.rel_path LIMIT 1), '') AS rel_path
FROM versions v
JOIN contents c ON c.sha256 = v.content_sha256
WHERE v.shot_id = ?1
ORDER BY CASE v.role WHEN 'original_raw' THEN 0 WHEN 'original_scan' THEN 1 ELSE 2 END, v.version_num, v.id`
)

// ExplorePhotoRow is the enriched view of a shot's latest developed version (D204).
type ExplorePhotoRow struct {
	ShotID          int64     `json:"shot_id"`
	VersionID       int64     `json:"version_id"`
	VersionNum      int       `json:"version_num"`
	ContentSHA256   string    `json:"content_sha256"`
	Width           int       `json:"width"`
	Height          int       `json:"height"`
	Orientation     int       `json:"orientation"`
	FileName        string    `json:"file_name"`
	RelPath         string    `json:"rel_path"`
	OriginKind      string    `json:"origin_kind"`
	OriginLabel     string    `json:"origin_label"`
	CaptureDateExif string    `json:"capture_date_exif"`
	CameraModel     string    `json:"camera_model"`
	FolderRelDir    string    `json:"folder_rel_dir"`
	FolderDates     []string  `json:"folder_dates"`
	FolderYears     []int     `json:"folder_years"`
	FolderTokens    []string  `json:"folder_tokens"`
	XmpSubjects     []string  `json:"xmp_subjects"`
	Flags           []string  `json:"flags"`
	VersionCount    int       `json:"version_count"`
	HasOriginal     bool      `json:"has_original"`
	Notes           []NoteRow `json:"notes"`
}

// ShotVersionDetail describes a single version (RAW, scan, or developed) belonging to a shot.
type ShotVersionDetail struct {
	ID            int64  `json:"id"`
	ShotID        int64  `json:"shot_id"`
	ContentSHA256 string `json:"content_sha256"`
	VersionNum    int    `json:"version_num"`
	Role          string `json:"role"`
	IsLatest      bool   `json:"is_latest"`
	CreatedAtNS   int64  `json:"created_at_ns"`
	Width         int    `json:"width"`
	Height        int    `json:"height"`
	RelPath       string `json:"rel_path"`
}

// ArchiveGroupRow summarizes a chronological roll or origin collection in Archivio (D191, D206).
type ArchiveGroupRow struct {
	OriginKind       string `json:"origin_kind"`
	OriginLabel      string `json:"origin_label"`
	TotalShots       int    `json:"total_shots"`
	DevelopedShots   int    `json:"developed_shots"`
	UndevelopedCount int    `json:"undeveloped_count"`
	CoverSHA256      string `json:"cover_sha256"`
	MinDate          string `json:"min_date"`
	MaxDate          string `json:"max_date"`
}

// ArchiveShotRow represents a shot inside an Archive group, including RAW/scan-only entries.
type ArchiveShotRow struct {
	ShotID          int64               `json:"shot_id"`
	OriginKind      string              `json:"origin_kind"`
	OriginLabel     string              `json:"origin_label"`
	CaptureDateExif string              `json:"capture_date_exif"`
	CameraModel     string              `json:"camera_model"`
	PreviewSHA256   string              `json:"preview_sha256"`
	IsDeveloped     bool                `json:"is_developed"`
	Versions        []ShotVersionDetail `json:"versions"`
	Notes           []NoteRow           `json:"notes"`
}

// BiographyCollectionEntry links a shot to a Collection where it appears (D209, D237).
type BiographyCollectionEntry struct {
	CollectionID    int64  `json:"collection_id"`
	CollectionName  string `json:"collection_name"`
	VersionID       int64  `json:"version_id"`
	VersionNum      int    `json:"version_num"`
	LatestVersionID int64  `json:"latest_version_id"`
	HasNewerVersion bool   `json:"has_newer_version"`
}

// BiographyDraftEntry links a shot to a Draft where it appears (D209, D237).
type BiographyDraftEntry struct {
	DraftID       int64  `json:"draft_id"`
	DraftName     string `json:"draft_name"`
	VersionID     int64  `json:"version_id"`
	ContentSHA256 string `json:"content_sha256"`
}

// ShotBiographyRow holds on-demand history for a single photograph (D209, D237).
type ShotBiographyRow struct {
	Shot        ShotRow                    `json:"shot"`
	Versions    []ShotVersionDetail        `json:"versions"`
	Collections []BiographyCollectionEntry `json:"collections"`
	Drafts      []BiographyDraftEntry      `json:"drafts"`
	Notes       []NoteRow                  `json:"notes"`
}

// CollectionSummary lists a Collection with item counts and custom-layout indicator.
type CollectionSummary struct {
	ID              int64               `json:"id"`
	Name            string              `json:"name"`
	CreatedAtNS     int64               `json:"created_at_ns"`
	ItemCount       int                 `json:"item_count"`
	NewerCount      int                 `json:"newer_count"`
	HasCustomLayout bool                `json:"has_custom_layout"`
	Items           []CollectionItemRow `json:"items,omitempty"`
}

// CollectionBatchItem represents an item submitted when saving from Cart to a Collection.
type CollectionBatchItem struct {
	ShotID    int64   `json:"shot_id"`
	VersionID int64   `json:"version_id"`
	PosX      float64 `json:"pos_x"`
	PosY      float64 `json:"pos_y"`
	Scale     float64 `json:"scale"`
}

// VersionConflictDetail describes a D277 conflict when a Collection already pins another version.
type VersionConflictDetail struct {
	ShotID             int64  `json:"shot_id"`
	ExistingVersionID  int64  `json:"existing_version_id"`
	ExistingVersionNum int    `json:"existing_version_num"`
	ExistingSHA256     string `json:"existing_sha256"`
	CandidateVersionID int64  `json:"candidate_version_id"`
	CandidateVerNum    int    `json:"candidate_version_num"`
	CandidateSHA256    string `json:"candidate_sha256"`
}

// CollectionBatchReport reports the result of a transactional batch save (D223, D256, D257, D277).
type CollectionBatchReport struct {
	Added          int                     `json:"added"`
	Replaced       int                     `json:"replaced"`
	KeptExisting   int                     `json:"kept_existing"`
	AlreadyPresent int                     `json:"already_present"`
	Conflicts      []VersionConflictDetail `json:"conflicts,omitempty"`
}

// DraftSummary lists an independent Project Draft (D197, D260).
type DraftSummary struct {
	ID                 int64          `json:"id"`
	Name               string         `json:"name"`
	SourceCollectionID *int64         `json:"source_collection_id,omitempty"`
	KeepLayout         bool           `json:"keep_layout"`
	CreatedAtNS        int64          `json:"created_at_ns"`
	ItemCount          int            `json:"item_count"`
	Items              []DraftItemRow `json:"items,omitempty"`
}

// DraftItemInput is used when creating a new independent Draft.
type DraftItemInput struct {
	ShotID        int64   `json:"shot_id"`
	VersionID     int64   `json:"version_id"`
	ContentSHA256 string  `json:"content_sha256"`
	PosX          float64 `json:"pos_x"`
	PosY          float64 `json:"pos_y"`
	Scale         float64 `json:"scale"`
}

// DraftItemRow is a persisted item inside an independent Draft (D260).
type DraftItemRow struct {
	DraftID       int64   `json:"draft_id"`
	ShotID        int64   `json:"shot_id"`
	VersionID     int64   `json:"version_id"`
	ContentSHA256 string  `json:"content_sha256"`
	SortOrder     int     `json:"sort_order"`
	PosX          float64 `json:"pos_x"`
	PosY          float64 `json:"pos_y"`
	Scale         float64 `json:"scale"`
}

func decodeStringSlice(raw sql.NullString) ([]string, error) {
	if !raw.Valid || raw.String == "" || raw.String == "null" {
		return []string{}, nil
	}
	var out []string
	if err := json.Unmarshal([]byte(raw.String), &out); err != nil {
		return nil, err
	}
	if out == nil {
		return []string{}, nil
	}
	return out, nil
}

func decodeIntSlice(raw sql.NullString) ([]int, error) {
	if !raw.Valid || raw.String == "" || raw.String == "null" {
		return []int{}, nil
	}
	var out []int
	if err := json.Unmarshal([]byte(raw.String), &out); err != nil {
		return nil, err
	}
	if out == nil {
		return []int{}, nil
	}
	return out, nil
}

// ListExplorePhotos returns the single latest developed version of each shot enriched with metadata.
func (s *Store) ListExplorePhotos() (out []ExplorePhotoRow, err error) {
	notesByShot, err := s.allShotNotes()
	if err != nil {
		return nil, err
	}

	rows, err := s.db.Query(QueryExplorePhotosSQL)
	if err != nil {
		return nil, err
	}
	defer func() {
		if cerr := rows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()

	for rows.Next() {
		var r ExplorePhotoRow
		var fileName, relPath, folderRelDir sql.NullString
		var datesJSON, yearsJSON, tokensJSON, subjectsJSON, flagsJSON sql.NullString
		var origCount int
		if err := rows.Scan(
			&r.ShotID, &r.VersionID, &r.VersionNum, &r.ContentSHA256,
			&r.Width, &r.Height, &r.Orientation,
			&r.OriginKind, &r.OriginLabel, &r.CaptureDateExif, &r.CameraModel,
			&fileName, &relPath, &folderRelDir,
			&datesJSON, &yearsJSON, &tokensJSON, &subjectsJSON, &flagsJSON,
			&r.VersionCount, &origCount,
		); err != nil {
			return nil, err
		}
		r.FileName = fileName.String
		r.RelPath = relPath.String
		r.FolderRelDir = folderRelDir.String
		r.HasOriginal = origCount > 0
		if r.FolderDates, err = decodeStringSlice(datesJSON); err != nil {
			return nil, err
		}
		if r.FolderYears, err = decodeIntSlice(yearsJSON); err != nil {
			return nil, err
		}
		if r.FolderTokens, err = decodeStringSlice(tokensJSON); err != nil {
			return nil, err
		}
		if r.XmpSubjects, err = decodeStringSlice(subjectsJSON); err != nil {
			return nil, err
		}
		if r.Flags, err = decodeStringSlice(flagsJSON); err != nil {
			return nil, err
		}
		if n, ok := notesByShot[r.ShotID]; ok {
			r.Notes = n
		} else {
			r.Notes = []NoteRow{}
		}
		out = append(out, r)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	if out == nil {
		return []ExplorePhotoRow{}, nil
	}
	return out, nil
}

func (s *Store) allShotNotes() (map[int64][]NoteRow, error) {
	rows, err := s.db.Query(
		`SELECT id, target_kind, target_id, field, value, certainty, source, created_at_ns
		 FROM notes_and_corrections
		 WHERE target_kind = 'shot'
		 ORDER BY id`,
	)
	if err != nil {
		return nil, err
	}
	defer func() {
		if cerr := rows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	out := make(map[int64][]NoteRow)
	for rows.Next() {
		var n NoteRow
		if err := rows.Scan(&n.ID, &n.TargetKind, &n.TargetID, &n.Field, &n.Value, &n.Certainty, &n.Source, &n.CreatedAtNS); err != nil {
			return nil, err
		}
		shotID, perr := strconv.ParseInt(n.TargetID, 10, 64)
		if perr != nil {
			continue
		}
		out[shotID] = append(out[shotID], n)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	return out, nil
}

// ContentRelPath resolves the canonical physical relative path for a content SHA-256.
func (s *Store) ContentRelPath(sha string) (relPath, ext, kind string, found bool, err error) {
	err = s.db.QueryRow(QueryContentRelPathSQL, sha).Scan(&relPath, &ext, &kind)
	if errors.Is(err, sql.ErrNoRows) {
		return "", "", "", false, nil
	}
	if err != nil {
		return "", "", "", false, err
	}
	return relPath, ext, kind, true, nil
}

// ContentOrientation returns the stored EXIF orientation (1..8) for a content SHA-256.
func (s *Store) ContentOrientation(sha string) (int, error) {
	var ori int
	err := s.db.QueryRow(`SELECT exif_orientation FROM contents WHERE sha256 = ?1`, sha).Scan(&ori)
	if errors.Is(err, sql.ErrNoRows) {
		return 1, nil
	}
	if err != nil {
		return 1, err
	}
	if ori < 1 || ori > 8 {
		return 1, nil
	}
	return ori, nil
}

// ShotVersions returns all versions (RAW, scan, developed) belonging to shotID.
func (s *Store) ShotVersions(shotID int64) (out []ShotVersionDetail, err error) {
	rows, err := s.db.Query(QueryShotVersionsSQL, shotID)
	if err != nil {
		return nil, err
	}
	defer func() {
		if cerr := rows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	for rows.Next() {
		var v ShotVersionDetail
		var latest int
		if err := rows.Scan(&v.ID, &v.ShotID, &v.ContentSHA256, &v.VersionNum, &v.Role, &latest, &v.CreatedAtNS, &v.Width, &v.Height, &v.RelPath); err != nil {
			return nil, err
		}
		v.IsLatest = latest != 0
		out = append(out, v)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	if out == nil {
		return []ShotVersionDetail{}, nil
	}
	return out, nil
}

// ListArchiveGroups returns chronological rolls and origin collections including undeveloped shots (D191, D206).
func (s *Store) ListArchiveGroups() (out []ArchiveGroupRow, err error) {
	rows, err := s.db.Query(
		`SELECT s.id, s.origin_kind, s.origin_label, s.capture_date_exif
		 FROM shots s
		 ORDER BY s.origin_kind, s.origin_label, s.capture_date_exif, s.id`,
	)
	if err != nil {
		return nil, err
	}
	type shotBrief struct {
		id    int64
		kind  string
		label string
		date  string
	}
	var briefs []shotBrief
	for rows.Next() {
		var b shotBrief
		if err := rows.Scan(&b.id, &b.kind, &b.label, &b.date); err != nil {
			return nil, errors.Join(err, rows.Close())
		}
		briefs = append(briefs, b)
	}
	if err := rows.Err(); err != nil {
		return nil, errors.Join(err, rows.Close())
	}
	if err := rows.Close(); err != nil {
		return nil, err
	}

	latestDev := make(map[int64]string)
	anySHA := make(map[int64]string)
	vRows, err := s.db.Query(
		`SELECT shot_id, content_sha256, role, is_latest FROM versions ORDER BY is_latest DESC, id`,
	)
	if err != nil {
		return nil, err
	}
	for vRows.Next() {
		var sid int64
		var sha, role string
		var latest int
		if err := vRows.Scan(&sid, &sha, &role, &latest); err != nil {
			return nil, errors.Join(err, vRows.Close())
		}
		if _, ok := anySHA[sid]; !ok {
			anySHA[sid] = sha
		}
		if role == "developed" && latest == 1 {
			latestDev[sid] = sha
		}
	}
	if err := vRows.Err(); err != nil {
		return nil, errors.Join(err, vRows.Close())
	}
	if err := vRows.Close(); err != nil {
		return nil, err
	}

	type gKey struct {
		kind  string
		label string
	}
	groupMap := make(map[gKey]*ArchiveGroupRow)
	for _, b := range briefs {
		k := gKey{kind: b.kind, label: b.label}
		g, ok := groupMap[k]
		if !ok {
			g = &ArchiveGroupRow{OriginKind: b.kind, OriginLabel: b.label}
			groupMap[k] = g
		}
		g.TotalShots++
		if devSHA, ok := latestDev[b.id]; ok {
			g.DevelopedShots++
			if g.CoverSHA256 == "" {
				g.CoverSHA256 = devSHA
			}
		} else {
			g.UndevelopedCount++
			if g.CoverSHA256 == "" {
				g.CoverSHA256 = anySHA[b.id]
			}
		}
		if b.date != "" {
			if g.MinDate == "" || b.date < g.MinDate {
				g.MinDate = b.date
			}
			if g.MaxDate == "" || b.date > g.MaxDate {
				g.MaxDate = b.date
			}
		}
	}

	for _, g := range groupMap {
		out = append(out, *g)
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].MinDate != out[j].MinDate {
			if out[i].MinDate == "" {
				return false
			}
			if out[j].MinDate == "" {
				return true
			}
			return out[i].MinDate < out[j].MinDate
		}
		if out[i].OriginKind != out[j].OriginKind {
			return out[i].OriginKind < out[j].OriginKind
		}
		return out[i].OriginLabel < out[j].OriginLabel
	})
	if out == nil {
		return []ArchiveGroupRow{}, nil
	}
	return out, nil
}

// ArchiveGroupShots returns every shot in a roll or origin collection, including RAW/scan-only entries.
func (s *Store) ArchiveGroupShots(originKind, originLabel string) (out []ArchiveShotRow, err error) {
	rows, err := s.db.Query(QueryArchiveGroupShotsSQL, originKind, originLabel)
	if err != nil {
		return nil, err
	}
	for rows.Next() {
		var r ArchiveShotRow
		if err := rows.Scan(&r.ShotID, &r.OriginKind, &r.OriginLabel, &r.CaptureDateExif, &r.CameraModel); err != nil {
			return nil, errors.Join(err, rows.Close())
		}
		out = append(out, r)
	}
	if err := rows.Err(); err != nil {
		return nil, errors.Join(err, rows.Close())
	}
	if err := rows.Close(); err != nil {
		return nil, err
	}

	for i := range out {
		vers, verr := s.ShotVersions(out[i].ShotID)
		if verr != nil {
			return nil, verr
		}
		out[i].Versions = vers
		for _, v := range vers {
			if v.Role == "developed" && v.IsLatest {
				out[i].IsDeveloped = true
				out[i].PreviewSHA256 = v.ContentSHA256
				break
			}
		}
		if out[i].PreviewSHA256 == "" && len(vers) > 0 {
			out[i].PreviewSHA256 = vers[0].ContentSHA256
		}
		notes, nerr := s.ListNotes("shot", strconv.FormatInt(out[i].ShotID, 10))
		if nerr != nil {
			return nil, nerr
		}
		if notes == nil {
			notes = []NoteRow{}
		}
		out[i].Notes = notes
	}
	if out == nil {
		return []ArchiveShotRow{}, nil
	}
	return out, nil
}

// ShotBiography reconstructs on-demand saved choices, versions, and notes for a shot (D209, D237).
func (s *Store) ShotBiography(shotID int64) (*ShotBiographyRow, error) {
	var shot ShotRow
	err := s.db.QueryRow(
		`SELECT id, origin_kind, origin_label, capture_date_exif, camera_model, created_at_ns FROM shots WHERE id = ?1`,
		shotID,
	).Scan(&shot.ID, &shot.OriginKind, &shot.OriginLabel, &shot.CaptureDateExif, &shot.CameraModel, &shot.CreatedAtNS)
	if err != nil {
		return nil, err
	}

	vers, err := s.ShotVersions(shotID)
	if err != nil {
		return nil, err
	}

	var latestID int64
	for _, v := range vers {
		if v.Role == "developed" && v.IsLatest {
			latestID = v.ID
			break
		}
	}

	cRows, err := s.db.Query(
		`SELECT c.id, c.name, ci.version_id, v.version_num
		 FROM collection_items ci
		 JOIN collections c ON c.id = ci.collection_id
		 JOIN versions v ON v.id = ci.version_id
		 WHERE ci.shot_id = ?1
		 ORDER BY c.id`,
		shotID,
	)
	if err != nil {
		return nil, err
	}
	var cols []BiographyCollectionEntry
	for cRows.Next() {
		var e BiographyCollectionEntry
		if err := cRows.Scan(&e.CollectionID, &e.CollectionName, &e.VersionID, &e.VersionNum); err != nil {
			return nil, errors.Join(err, cRows.Close())
		}
		if latestID != 0 {
			e.LatestVersionID = latestID
			e.HasNewerVersion = latestID != e.VersionID
		} else {
			e.LatestVersionID = e.VersionID
		}
		cols = append(cols, e)
	}
	if err := cRows.Err(); err != nil {
		return nil, errors.Join(err, cRows.Close())
	}
	if err := cRows.Close(); err != nil {
		return nil, err
	}
	if cols == nil {
		cols = []BiographyCollectionEntry{}
	}

	dRows, err := s.db.Query(
		`SELECT d.id, d.name, di.version_id, di.content_sha256
		 FROM draft_items di
		 JOIN drafts d ON d.id = di.draft_id
		 WHERE di.shot_id = ?1
		 ORDER BY d.id`,
		shotID,
	)
	if err != nil {
		return nil, err
	}
	var drafts []BiographyDraftEntry
	for dRows.Next() {
		var e BiographyDraftEntry
		if err := dRows.Scan(&e.DraftID, &e.DraftName, &e.VersionID, &e.ContentSHA256); err != nil {
			return nil, errors.Join(err, dRows.Close())
		}
		drafts = append(drafts, e)
	}
	if err := dRows.Err(); err != nil {
		return nil, errors.Join(err, dRows.Close())
	}
	if err := dRows.Close(); err != nil {
		return nil, err
	}
	if drafts == nil {
		drafts = []BiographyDraftEntry{}
	}

	notes, err := s.ListNotes("shot", strconv.FormatInt(shotID, 10))
	if err != nil {
		return nil, err
	}
	if notes == nil {
		notes = []NoteRow{}
	}

	return &ShotBiographyRow{
		Shot:        shot,
		Versions:    vers,
		Collections: cols,
		Drafts:      drafts,
		Notes:       notes,
	}, nil
}

// ListCollections returns all named Collections with summary counters.
func (s *Store) ListCollections() (out []CollectionSummary, err error) {
	rows, err := s.db.Query(`SELECT id, name, created_at_ns FROM collections ORDER BY id`)
	if err != nil {
		return nil, err
	}
	for rows.Next() {
		var c CollectionSummary
		if err := rows.Scan(&c.ID, &c.Name, &c.CreatedAtNS); err != nil {
			return nil, errors.Join(err, rows.Close())
		}
		out = append(out, c)
	}
	if err := rows.Err(); err != nil {
		return nil, errors.Join(err, rows.Close())
	}
	if err := rows.Close(); err != nil {
		return nil, err
	}

	for i := range out {
		items, ierr := s.CollectionItems(out[i].ID)
		if ierr != nil {
			return nil, ierr
		}
		out[i].ItemCount = len(items)
		for _, it := range items {
			if it.HasNewerVersion {
				out[i].NewerCount++
			}
			if it.PosX != 0 || it.PosY != 0 || it.Scale != 1 {
				out[i].HasCustomLayout = true
			}
		}
	}
	if out == nil {
		return []CollectionSummary{}, nil
	}
	return out, nil
}

// GetCollection returns a single Collection with all pinned items.
func (s *Store) GetCollection(collectionID int64) (*CollectionSummary, error) {
	var c CollectionSummary
	if err := s.db.QueryRow(
		`SELECT id, name, created_at_ns FROM collections WHERE id = ?1`,
		collectionID,
	).Scan(&c.ID, &c.Name, &c.CreatedAtNS); err != nil {
		return nil, err
	}
	items, err := s.CollectionItems(collectionID)
	if err != nil {
		return nil, err
	}
	if items == nil {
		items = []CollectionItemRow{}
	}
	c.Items = items
	c.ItemCount = len(items)
	for _, it := range items {
		if it.HasNewerVersion {
			c.NewerCount++
		}
		if it.PosX != 0 || it.PosY != 0 || it.Scale != 1 {
			c.HasCustomLayout = true
		}
	}
	return &c, nil
}

// RemoveFromCollection deletes a shot entry from a Collection.
func (s *Store) RemoveFromCollection(collectionID, shotID int64) error {
	_, err := s.db.Exec(
		`DELETE FROM collection_items WHERE collection_id = ?1 AND shot_id = ?2`,
		collectionID, shotID,
	)
	return err
}

// ReorderCollection updates sort_order for items in a Collection without altering Preparation positions.
func (s *Store) ReorderCollection(collectionID int64, shotIDs []int64) error {
	tx, err := s.db.Begin()
	if err != nil {
		return err
	}
	for idx, sid := range shotIDs {
		if _, err := tx.Exec(
			`UPDATE collection_items SET sort_order = ?3 WHERE collection_id = ?1 AND shot_id = ?2`,
			collectionID, sid, idx+1,
		); err != nil {
			return errors.Join(err, tx.Rollback())
		}
	}
	return tx.Commit()
}

// SaveBatchToCollection atomically saves items into a Collection respecting D256, D257, D258, and D277.
// If any shot has an unresolved version_conflict, the entire transaction rolls back and Conflicts is returned.
func (s *Store) SaveBatchToCollection(collectionID int64, items []CollectionBatchItem, resolutions map[int64]string, preserveLayout bool, failBeforeCommit bool) (*CollectionBatchReport, error) {
	tx, err := s.db.Begin()
	if err != nil {
		return nil, err
	}
	rep := &CollectionBatchReport{}

	var colExists int
	if err := tx.QueryRow(`SELECT COUNT(*) FROM collections WHERE id = ?1`, collectionID).Scan(&colExists); err != nil {
		return nil, errors.Join(err, tx.Rollback())
	}
	if colExists == 0 {
		return nil, errors.Join(fmt.Errorf("collection %d not found", collectionID), tx.Rollback())
	}

	var customCount int
	if err := tx.QueryRow(
		`SELECT COUNT(*) FROM collection_items WHERE collection_id = ?1 AND (pos_x != 0 OR pos_y != 0 OR scale != 1)`,
		collectionID,
	).Scan(&customCount); err != nil {
		return nil, errors.Join(err, tx.Rollback())
	}
	hasExistingCustomLayout := customCount > 0

	var nextOrder int
	if err := tx.QueryRow(
		`SELECT COALESCE(MAX(sort_order), 0) + 1 FROM collection_items WHERE collection_id = ?1`,
		collectionID,
	).Scan(&nextOrder); err != nil {
		return nil, errors.Join(err, tx.Rollback())
	}

	for _, it := range items {
		var candShotID int64
		var candVerNum int
		var candSHA string
		if err := tx.QueryRow(
			`SELECT shot_id, version_num, content_sha256 FROM versions WHERE id = ?1`,
			it.VersionID,
		).Scan(&candShotID, &candVerNum, &candSHA); err != nil {
			return nil, errors.Join(err, tx.Rollback())
		}
		if candShotID != it.ShotID {
			return nil, errors.Join(fmt.Errorf("version %d belongs to shot %d, not %d", it.VersionID, candShotID, it.ShotID), tx.Rollback())
		}

		var existingVerID int64
		err = tx.QueryRow(
			`SELECT version_id FROM collection_items WHERE collection_id = ?1 AND shot_id = ?2`,
			collectionID, it.ShotID,
		).Scan(&existingVerID)
		if err == nil {
			if existingVerID == it.VersionID {
				rep.AlreadyPresent++
				continue
			}
			res := ""
			if resolutions != nil {
				res = resolutions[it.ShotID]
			}
			switch res {
			case "replace":
				if _, err := tx.Exec(
					`UPDATE collection_items SET version_id = ?3 WHERE collection_id = ?1 AND shot_id = ?2`,
					collectionID, it.ShotID, it.VersionID,
				); err != nil {
					return nil, errors.Join(err, tx.Rollback())
				}
				rep.Replaced++
			case "keep":
				rep.KeptExisting++
			default:
				var existVerNum int
				var existSHA string
				if err := tx.QueryRow(
					`SELECT version_num, content_sha256 FROM versions WHERE id = ?1`,
					existingVerID,
				).Scan(&existVerNum, &existSHA); err != nil {
					return nil, errors.Join(err, tx.Rollback())
				}
				rep.Conflicts = append(rep.Conflicts, VersionConflictDetail{
					ShotID:             it.ShotID,
					ExistingVersionID:  existingVerID,
					ExistingVersionNum: existVerNum,
					ExistingSHA256:     existSHA,
					CandidateVersionID: it.VersionID,
					CandidateVerNum:    candVerNum,
					CandidateSHA256:    candSHA,
				})
			}
			continue
		}
		if !errors.Is(err, sql.ErrNoRows) {
			return nil, errors.Join(err, tx.Rollback())
		}

		posX, posY, scale := 0.0, 0.0, 1.0
		if preserveLayout && !hasExistingCustomLayout {
			posX = it.PosX
			posY = it.PosY
			if it.Scale > 0 {
				scale = it.Scale
			}
		} else if hasExistingCustomLayout {
			// D257: place newly added items in staging area so curated layout remains untouched.
			posX = -1
			posY = -1
			scale = 1
		}
		if _, err := tx.Exec(
			`INSERT INTO collection_items (collection_id, shot_id, version_id, sort_order, pos_x, pos_y, scale)
			 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)`,
			collectionID, it.ShotID, it.VersionID, nextOrder, posX, posY, scale,
		); err != nil {
			return nil, errors.Join(err, tx.Rollback())
		}
		nextOrder++
		rep.Added++
	}

	if len(rep.Conflicts) > 0 {
		if rerr := tx.Rollback(); rerr != nil {
			return nil, rerr
		}
		rep.Added = 0
		rep.Replaced = 0
		rep.KeptExisting = 0
		return rep, nil
	}
	if failBeforeCommit {
		return nil, errors.Join(ErrSimulatedCrash, tx.Rollback())
	}
	if err := tx.Commit(); err != nil {
		return nil, err
	}
	return rep, nil
}

// CreateDraft creates an independent Project Draft copying items and optionally layout (D226, D260).
func (s *Store) CreateDraft(name string, sourceCollectionID *int64, items []DraftItemInput, keepLayout bool, nowNS int64) (int64, error) {
	if strings.TrimSpace(name) == "" {
		return 0, errors.New("draft name is required")
	}
	tx, err := s.db.Begin()
	if err != nil {
		return 0, err
	}
	var srcCol sql.NullInt64
	if sourceCollectionID != nil {
		srcCol = sql.NullInt64{Int64: *sourceCollectionID, Valid: true}
	}
	kl := 0
	if keepLayout {
		kl = 1
	}
	var draftID int64
	if err := tx.QueryRow(
		`INSERT INTO drafts (name, source_collection_id, keep_layout, created_at_ns)
		 VALUES (?1, ?2, ?3, ?4) RETURNING id`,
		name, srcCol, kl, nowNS,
	).Scan(&draftID); err != nil {
		return 0, errors.Join(err, tx.Rollback())
	}

	for i, it := range items {
		px, py, sc := 0.0, 0.0, 1.0
		if keepLayout {
			px = it.PosX
			py = it.PosY
			if it.Scale > 0 {
				sc = it.Scale
			}
		}
		if _, err := tx.Exec(
			`INSERT INTO draft_items (draft_id, shot_id, version_id, content_sha256, sort_order, pos_x, pos_y, scale)
			 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)`,
			draftID, it.ShotID, it.VersionID, it.ContentSHA256, i+1, px, py, sc,
		); err != nil {
			return 0, errors.Join(err, tx.Rollback())
		}
	}
	if err := tx.Commit(); err != nil {
		return 0, err
	}
	return draftID, nil
}

// ListDrafts returns all independent Project Drafts.
func (s *Store) ListDrafts() (out []DraftSummary, err error) {
	rows, err := s.db.Query(
		`SELECT d.id, d.name, d.source_collection_id, d.keep_layout, d.created_at_ns,
		        (SELECT COUNT(*) FROM draft_items di WHERE di.draft_id = d.id) AS item_count
		 FROM drafts d ORDER BY d.id`,
	)
	if err != nil {
		return nil, err
	}
	defer func() {
		if cerr := rows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	for rows.Next() {
		var d DraftSummary
		var srcCol sql.NullInt64
		var kl int
		if err := rows.Scan(&d.ID, &d.Name, &srcCol, &kl, &d.CreatedAtNS, &d.ItemCount); err != nil {
			return nil, err
		}
		if srcCol.Valid {
			v := srcCol.Int64
			d.SourceCollectionID = &v
		}
		d.KeepLayout = kl != 0
		out = append(out, d)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	if out == nil {
		return []DraftSummary{}, nil
	}
	return out, nil
}

// GetDraft returns a single Project Draft with its independent items.
func (s *Store) GetDraft(draftID int64) (*DraftSummary, error) {
	var d DraftSummary
	var srcCol sql.NullInt64
	var kl int
	if err := s.db.QueryRow(
		`SELECT id, name, source_collection_id, keep_layout, created_at_ns FROM drafts WHERE id = ?1`,
		draftID,
	).Scan(&d.ID, &d.Name, &srcCol, &kl, &d.CreatedAtNS); err != nil {
		return nil, err
	}
	if srcCol.Valid {
		v := srcCol.Int64
		d.SourceCollectionID = &v
	}
	d.KeepLayout = kl != 0
	items, err := s.DraftItems(draftID)
	if err != nil {
		return nil, err
	}
	d.Items = items
	d.ItemCount = len(items)
	return &d, nil
}

// DraftItems returns all items in draftID ordered by sort_order.
func (s *Store) DraftItems(draftID int64) (out []DraftItemRow, err error) {
	rows, err := s.db.Query(QueryDraftItemsSQL, draftID)
	if err != nil {
		return nil, err
	}
	defer func() {
		if cerr := rows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	for rows.Next() {
		var it DraftItemRow
		if err := rows.Scan(&it.DraftID, &it.ShotID, &it.VersionID, &it.ContentSHA256, &it.SortOrder, &it.PosX, &it.PosY, &it.Scale); err != nil {
			return nil, err
		}
		out = append(out, it)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	if out == nil {
		return []DraftItemRow{}, nil
	}
	return out, nil
}

// UpdateDraftItemLayout updates an item's independent Preparation position and scale inside a Draft.
func (s *Store) UpdateDraftItemLayout(draftID, shotID int64, posX, posY, scale float64) error {
	res, err := s.db.Exec(
		`UPDATE draft_items SET pos_x = ?3, pos_y = ?4, scale = ?5 WHERE draft_id = ?1 AND shot_id = ?2`,
		draftID, shotID, posX, posY, scale,
	)
	if err != nil {
		return err
	}
	affected, err := res.RowsAffected()
	if err != nil {
		return err
	}
	if affected == 0 {
		return fmt.Errorf("shot %d not present in draft %d", shotID, draftID)
	}
	return nil
}

// WriteRecoveryRecord atomically replaces the latest recovery_journal record for kind (D267).
func (s *Store) WriteRecoveryRecord(kind string, payload any, nowNS int64) error {
	raw, err := json.Marshal(payload)
	if err != nil {
		return err
	}
	tx, err := s.db.Begin()
	if err != nil {
		return err
	}
	if _, err := tx.Exec(`DELETE FROM recovery_journal WHERE kind = ?1`, kind); err != nil {
		return errors.Join(err, tx.Rollback())
	}
	if _, err := tx.Exec(
		`INSERT INTO recovery_journal (kind, payload_json, updated_at_ns) VALUES (?1, ?2, ?3)`,
		kind, string(raw), nowNS,
	); err != nil {
		return errors.Join(err, tx.Rollback())
	}
	return tx.Commit()
}

// ReadRecoveryRecord fetches the latest recovery_journal record for kind.
func (s *Store) ReadRecoveryRecord(kind string) (payloadJSON string, updatedAtNS int64, ok bool, err error) {
	err = s.db.QueryRow(QueryRecoveryByKindSQL, kind).Scan(&payloadJSON, &updatedAtNS)
	if errors.Is(err, sql.ErrNoRows) {
		return "", 0, false, nil
	}
	if err != nil {
		return "", 0, false, err
	}
	return payloadJSON, updatedAtNS, true, nil
}

// DeleteRecoveryRecord removes a recovery_journal record for kind.
func (s *Store) DeleteRecoveryRecord(kind string) error {
	_, err := s.db.Exec(`DELETE FROM recovery_journal WHERE kind = ?1`, kind)
	return err
}

type lifecyclePayload struct {
	CleanShutdown bool `json:"clean_shutdown"`
}

// MarkSessionActive records that a session is running without clean shutdown (D267).
func (s *Store) MarkSessionActive(nowNS int64) error {
	return s.WriteRecoveryRecord("lifecycle", lifecyclePayload{CleanShutdown: false}, nowNS)
}

// MarkCleanShutdown records voluntary exit and clears temporary Cart/flags recovery state (D214, D215).
func (s *Store) MarkCleanShutdown(nowNS int64) error {
	tx, err := s.db.Begin()
	if err != nil {
		return err
	}
	raw, err := json.Marshal(lifecyclePayload{CleanShutdown: true})
	if err != nil {
		return errors.Join(err, tx.Rollback())
	}
	for _, kind := range []string{"lifecycle", "session_state", "pending_save"} {
		if _, err := tx.Exec(`DELETE FROM recovery_journal WHERE kind = ?1`, kind); err != nil {
			return errors.Join(err, tx.Rollback())
		}
	}
	if _, err := tx.Exec(
		`INSERT INTO recovery_journal (kind, payload_json, updated_at_ns) VALUES (?1, ?2, ?3)`,
		"lifecycle", string(raw), nowNS,
	); err != nil {
		return errors.Join(err, tx.Rollback())
	}
	return tx.Commit()
}

// PendingCrashRecovery returns saved temporary state only when the previous session did not exit cleanly (D267).
func (s *Store) PendingCrashRecovery() (sessionJSON, pendingSaveJSON string, hasRecovery bool, err error) {
	lcRaw, _, lcOK, err := s.ReadRecoveryRecord("lifecycle")
	if err != nil {
		return "", "", false, err
	}
	if !lcOK {
		return "", "", false, nil
	}
	var lc lifecyclePayload
	if err := json.Unmarshal([]byte(lcRaw), &lc); err != nil {
		return "", "", false, err
	}
	if lc.CleanShutdown {
		return "", "", false, nil
	}
	sessRaw, _, sessOK, err := s.ReadRecoveryRecord("session_state")
	if err != nil {
		return "", "", false, err
	}
	if !sessOK || sessRaw == "" {
		return "", "", false, nil
	}
	pendingRaw, _, pendingOK, err := s.ReadRecoveryRecord("pending_save")
	if err != nil {
		return "", "", false, err
	}
	if !pendingOK {
		pendingRaw = ""
	}
	return sessRaw, pendingRaw, true, nil
}
