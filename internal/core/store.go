package core

import (
	"database/sql"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"

	_ "modernc.org/sqlite"
)

const schemaV1 = `
CREATE TABLE contents (
	sha256 TEXT PRIMARY KEY,
	size_bytes INTEGER NOT NULL,
	kind TEXT NOT NULL,
	width INTEGER NOT NULL,
	height INTEGER NOT NULL,
	exif_make TEXT NOT NULL,
	exif_model TEXT NOT NULL,
	exif_date_original TEXT NOT NULL,
	exif_orientation INTEGER NOT NULL,
	has_preview INTEGER NOT NULL
);

CREATE TABLE presences (
	id INTEGER PRIMARY KEY,
	rel_path TEXT NOT NULL UNIQUE,
	file_name TEXT NOT NULL,
	ext TEXT NOT NULL,
	sha256 TEXT NOT NULL REFERENCES contents(sha256),
	mtime_ns INTEGER NOT NULL,
	folder_rel_dir TEXT NOT NULL,
	folder_years_json TEXT NOT NULL,
	folder_tokens_json TEXT NOT NULL,
	folder_has_date_clue INTEGER NOT NULL,
	xmp_rel_path TEXT NOT NULL,
	xmp_foreign INTEGER NOT NULL,
	xmp_creator_tool TEXT NOT NULL,
	xmp_subjects_json TEXT NOT NULL,
	flags_json TEXT NOT NULL
);

CREATE INDEX idx_presences_sha256 ON presences(sha256);

CREATE TABLE folder_year_clues (
	presence_id INTEGER NOT NULL REFERENCES presences(id) ON DELETE CASCADE,
	year INTEGER NOT NULL,
	PRIMARY KEY (presence_id, year)
);

CREATE INDEX idx_folder_year_clues_year ON folder_year_clues(year);
`

const schemaV2 = `
ALTER TABLE presences ADD COLUMN folder_dates_json TEXT NOT NULL DEFAULT '[]';

CREATE TABLE shots (
	id INTEGER PRIMARY KEY,
	origin_kind TEXT NOT NULL CHECK (origin_kind IN ('roll','origin_collection','unknown')),
	origin_label TEXT NOT NULL,
	capture_date_exif TEXT NOT NULL,
	camera_model TEXT NOT NULL,
	created_at_ns INTEGER NOT NULL
);

CREATE TABLE versions (
	id INTEGER PRIMARY KEY,
	shot_id INTEGER NOT NULL REFERENCES shots(id) ON DELETE CASCADE,
	content_sha256 TEXT NOT NULL REFERENCES contents(sha256),
	version_num INTEGER NOT NULL,
	role TEXT NOT NULL CHECK (role IN ('original_raw','original_scan','developed')),
	is_latest INTEGER NOT NULL DEFAULT 0,
	created_at_ns INTEGER NOT NULL,
	UNIQUE (shot_id, content_sha256)
);

CREATE INDEX idx_versions_shot_latest ON versions(shot_id, is_latest);
CREATE INDEX idx_versions_content ON versions(content_sha256);
CREATE INDEX idx_versions_explore ON versions(role, is_latest, shot_id);

CREATE TABLE lineage_links (
	id INTEGER PRIMARY KEY,
	parent_sha256 TEXT NOT NULL REFERENCES contents(sha256),
	child_sha256 TEXT NOT NULL REFERENCES contents(sha256),
	kind TEXT NOT NULL CHECK (kind IN ('raw_to_dev','scan_to_dev','dev_to_dev')),
	status TEXT NOT NULL CHECK (status IN ('proposed','confirmed','rejected')),
	reason TEXT NOT NULL,
	updated_at_ns INTEGER NOT NULL,
	UNIQUE (parent_sha256, child_sha256, kind)
);

CREATE INDEX idx_lineage_status ON lineage_links(status);
CREATE INDEX idx_lineage_parent ON lineage_links(parent_sha256);
CREATE INDEX idx_lineage_child ON lineage_links(child_sha256);

CREATE TABLE notes_and_corrections (
	id INTEGER PRIMARY KEY,
	target_kind TEXT NOT NULL CHECK (target_kind IN ('shot','content','collection')),
	target_id TEXT NOT NULL,
	field TEXT NOT NULL,
	value TEXT NOT NULL,
	certainty TEXT NOT NULL CHECK (certainty IN ('verified','uncertain','user_override')),
	source TEXT NOT NULL,
	created_at_ns INTEGER NOT NULL
);

CREATE INDEX idx_notes_target ON notes_and_corrections(target_kind, target_id, field);
CREATE INDEX idx_notes_certainty_field ON notes_and_corrections(certainty, field);

CREATE TABLE collections (
	id INTEGER PRIMARY KEY,
	name TEXT NOT NULL UNIQUE COLLATE NOCASE,
	created_at_ns INTEGER NOT NULL
);

CREATE TABLE collection_items (
	collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
	shot_id INTEGER NOT NULL REFERENCES shots(id) ON DELETE CASCADE,
	version_id INTEGER NOT NULL REFERENCES versions(id) ON DELETE RESTRICT,
	sort_order INTEGER NOT NULL,
	pos_x REAL NOT NULL DEFAULT 0,
	pos_y REAL NOT NULL DEFAULT 0,
	scale REAL NOT NULL DEFAULT 1,
	PRIMARY KEY (collection_id, shot_id)
);

CREATE INDEX idx_collection_items_order ON collection_items(collection_id, sort_order);

CREATE TABLE ingest_journal (
	batch_id TEXT NOT NULL,
	source_rel_path TEXT NOT NULL,
	dest_rel_path TEXT NOT NULL,
	expected_sha256 TEXT NOT NULL,
	status TEXT NOT NULL CHECK (status IN ('pending','copied','skipped_existing','failed')),
	updated_at_ns INTEGER NOT NULL,
	PRIMARY KEY (batch_id, source_rel_path)
);

CREATE INDEX idx_ingest_batch_status ON ingest_journal(batch_id, status);

CREATE TABLE recovery_journal (
	id INTEGER PRIMARY KEY,
	kind TEXT NOT NULL,
	payload_json TEXT NOT NULL,
	updated_at_ns INTEGER NOT NULL
);
`

const schemaV3 = `
CREATE TABLE drafts (
	id INTEGER PRIMARY KEY,
	name TEXT NOT NULL,
	source_collection_id INTEGER,
	keep_layout INTEGER NOT NULL DEFAULT 0,
	created_at_ns INTEGER NOT NULL
);

CREATE TABLE draft_items (
	draft_id INTEGER NOT NULL REFERENCES drafts(id) ON DELETE CASCADE,
	shot_id INTEGER NOT NULL,
	version_id INTEGER NOT NULL,
	content_sha256 TEXT NOT NULL,
	sort_order INTEGER NOT NULL,
	pos_x REAL NOT NULL DEFAULT 0,
	pos_y REAL NOT NULL DEFAULT 0,
	scale REAL NOT NULL DEFAULT 1,
	PRIMARY KEY (draft_id, shot_id)
);

CREATE INDEX idx_draft_items_order ON draft_items(draft_id, sort_order);
CREATE INDEX idx_recovery_journal_kind ON recovery_journal(kind, id);
CREATE INDEX idx_shots_origin ON shots(origin_kind, origin_label, capture_date_exif);
CREATE INDEX idx_presences_folder ON presences(folder_rel_dir);
`

var migrations = []string{schemaV1, schemaV2, schemaV3}

// Store persists inventory records in a pure-Go SQLite database outside the photo root.
type Store struct {
	db *sql.DB
}

// StoredPresence represents a presence row loaded from SQLite.
type StoredPresence struct {
	ID               int64
	RelPath          string
	FileName         string
	SHA256           string
	ExifDateOriginal string
	FolderRelDir     string
	FolderDates      []string
	FolderYears      []int
	XmpRelPath       string
	XmpForeign       bool
	Flags            []string
}

// ShotRow represents a logical photograph record independent of file paths.
type ShotRow struct {
	ID              int64  `json:"id"`
	OriginKind      string `json:"origin_kind"`
	OriginLabel     string `json:"origin_label"`
	CaptureDateExif string `json:"capture_date_exif"`
	CameraModel     string `json:"camera_model"`
	CreatedAtNS     int64  `json:"created_at_ns"`
}

// VersionRow represents a concrete version (RAW, scan, or developed export) belonging to a shot.
type VersionRow struct {
	ID            int64  `json:"id"`
	ShotID        int64  `json:"shot_id"`
	ContentSHA256 string `json:"content_sha256"`
	VersionNum    int    `json:"version_num"`
	Role          string `json:"role"`
	IsLatest      bool   `json:"is_latest"`
	CreatedAtNS   int64  `json:"created_at_ns"`
}

// ExploreVersionRow represents the single latest developed version eligible for Esplora (D204).
type ExploreVersionRow struct {
	ShotID          int64  `json:"shot_id"`
	VersionID       int64  `json:"version_id"`
	VersionNum      int    `json:"version_num"`
	ContentSHA256   string `json:"content_sha256"`
	CaptureDateExif string `json:"capture_date_exif"`
	CameraModel     string `json:"camera_model"`
}

// LineageLinkRow represents a proposed, confirmed, or rejected parent-child relationship (D233).
type LineageLinkRow struct {
	ID           int64  `json:"id"`
	ParentSHA256 string `json:"parent_sha256"`
	ChildSHA256  string `json:"child_sha256"`
	Kind         string `json:"kind"`
	Status       string `json:"status"`
	Reason       string `json:"reason"`
	UpdatedAtNS  int64  `json:"updated_at_ns"`
}

// NoteRow stores verified data, uncertain notes, or protected user overrides (D207, D235, D236).
type NoteRow struct {
	ID          int64  `json:"id"`
	TargetKind  string `json:"target_kind"`
	TargetID    string `json:"target_id"`
	Field       string `json:"field"`
	Value       string `json:"value"`
	Certainty   string `json:"certainty"`
	Source      string `json:"source"`
	CreatedAtNS int64  `json:"created_at_ns"`
}

// ProposalResult reports how an analysis proposal was stored relative to user overrides (D236).
type ProposalResult struct {
	NoteID            int64
	PreservedOverride bool
}

// CollectionRow represents a photographer-curated Collection.
type CollectionRow struct {
	ID          int64  `json:"id"`
	Name        string `json:"name"`
	CreatedAtNS int64  `json:"created_at_ns"`
}

// CollectionItemRow represents a Collection entry pinned to a specific version (D205, D277).
type CollectionItemRow struct {
	CollectionID    int64   `json:"collection_id"`
	ShotID          int64   `json:"shot_id"`
	VersionID       int64   `json:"version_id"`
	VersionNum      int     `json:"version_num"`
	ContentSHA256   string  `json:"content_sha256"`
	SortOrder       int     `json:"sort_order"`
	PosX            float64 `json:"pos_x"`
	PosY            float64 `json:"pos_y"`
	Scale           float64 `json:"scale"`
	LatestVersionID int64   `json:"latest_version_id"`
	HasNewerVersion bool    `json:"has_newer_version"`
}

// CollectionAddResult reports the outcome of AddToCollection under D256 and D277.
type CollectionAddResult struct {
	Status             string // "added", "already_present", "version_conflict"
	ExistingVersionID  int64
	CandidateVersionID int64
}

// Hot SQL queries exported so tests verify index usage via EXPLAIN QUERY PLAN.
const (
	queryLatestExploreSQL = `
SELECT v.shot_id, v.id, v.version_num, v.content_sha256, s.capture_date_exif, s.camera_model
FROM versions v
JOIN shots s ON s.id = v.shot_id
WHERE v.role = 'developed' AND v.is_latest = 1
ORDER BY v.shot_id`

	queryCollectionItemsSQL = `
SELECT ci.collection_id, ci.shot_id, ci.version_id, v.version_num, v.content_sha256,
       ci.sort_order, ci.pos_x, ci.pos_y, ci.scale,
       COALESCE((
           SELECT lv.id FROM versions lv
           WHERE lv.shot_id = ci.shot_id AND lv.role = 'developed' AND lv.is_latest = 1
           LIMIT 1
       ), ci.version_id) AS latest_version_id
FROM collection_items ci
JOIN versions v ON v.id = ci.version_id
WHERE ci.collection_id = ?1
ORDER BY ci.sort_order`

	queryLineageByStatusSQL = `
SELECT id, parent_sha256, child_sha256, kind, status, reason, updated_at_ns
FROM lineage_links
WHERE status = ?1
ORDER BY id`
)

// OpenStore opens or creates the SQLite catalog at dbPath and applies versioned migrations.
func OpenStore(dbPath string) (*Store, error) {
	if err := os.MkdirAll(filepath.Dir(dbPath), 0o755); err != nil {
		return nil, err
	}
	db, err := sql.Open("sqlite", dbPath)
	if err != nil {
		return nil, err
	}
	db.SetMaxOpenConns(1)

	for _, pragma := range []string{
		"PRAGMA foreign_keys = ON",
		"PRAGMA busy_timeout = 5000",
		"PRAGMA journal_mode = WAL",
	} {
		if _, err := db.Exec(pragma); err != nil {
			cerr := db.Close()
			return nil, errors.Join(err, cerr)
		}
	}

	if err := migrate(db); err != nil {
		cerr := db.Close()
		return nil, errors.Join(err, cerr)
	}
	return &Store{db: db}, nil
}

func migrate(db *sql.DB) error {
	var ver int
	if err := db.QueryRow("PRAGMA user_version").Scan(&ver); err != nil {
		return err
	}
	if ver > len(migrations) {
		return fmt.Errorf("database schema version %d is newer than supported %d", ver, len(migrations))
	}
	for i := ver; i < len(migrations); i++ {
		tx, err := db.Begin()
		if err != nil {
			return err
		}
		if _, err := tx.Exec(migrations[i]); err != nil {
			return errors.Join(err, tx.Rollback())
		}
		if _, err := tx.Exec(fmt.Sprintf("PRAGMA user_version = %d", i+1)); err != nil {
			return errors.Join(err, tx.Rollback())
		}
		if err := tx.Commit(); err != nil {
			return err
		}
	}
	return nil
}

// Close closes the underlying SQLite connection.
func (s *Store) Close() error {
	return s.db.Close()
}

// SaveInventory atomically stores all contents, physical presences, and folder year clues.
func (s *Store) SaveInventory(rep *InventoryReport) error {
	tx, err := s.db.Begin()
	if err != nil {
		return err
	}

	const insertContent = `
INSERT INTO contents (
	sha256, size_bytes, kind, width, height, exif_make, exif_model,
	exif_date_original, exif_orientation, has_preview
) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
ON CONFLICT(sha256) DO NOTHING`

	const upsertPresence = `
INSERT INTO presences (
	rel_path, file_name, ext, sha256, mtime_ns,
	folder_rel_dir, folder_dates_json, folder_years_json, folder_tokens_json, folder_has_date_clue,
	xmp_rel_path, xmp_foreign, xmp_creator_tool, xmp_subjects_json, flags_json
) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
ON CONFLICT(rel_path) DO UPDATE SET
	file_name = excluded.file_name,
	ext = excluded.ext,
	sha256 = excluded.sha256,
	mtime_ns = excluded.mtime_ns,
	folder_rel_dir = excluded.folder_rel_dir,
	folder_dates_json = excluded.folder_dates_json,
	folder_years_json = excluded.folder_years_json,
	folder_tokens_json = excluded.folder_tokens_json,
	folder_has_date_clue = excluded.folder_has_date_clue,
	xmp_rel_path = excluded.xmp_rel_path,
	xmp_foreign = excluded.xmp_foreign,
	xmp_creator_tool = excluded.xmp_creator_tool,
	xmp_subjects_json = excluded.xmp_subjects_json,
	flags_json = excluded.flags_json
RETURNING id`

	for _, r := range rep.Files {
		hasPreview := 0
		if r.Exif.HasPreview {
			hasPreview = 1
		}
		if _, err := tx.Exec(
			insertContent,
			r.SHA256, r.SizeBytes, r.Kind, r.Exif.Width, r.Exif.Height,
			r.Exif.Make, r.Exif.Model, r.Exif.DateOriginal, r.Exif.Orientation, hasPreview,
		); err != nil {
			return errors.Join(err, tx.Rollback())
		}

		datesJSON, err := json.Marshal(r.Folder.Dates)
		if err != nil {
			return errors.Join(err, tx.Rollback())
		}
		yearsJSON, err := json.Marshal(r.Folder.Years)
		if err != nil {
			return errors.Join(err, tx.Rollback())
		}
		tokensJSON, err := json.Marshal(r.Folder.Tokens)
		if err != nil {
			return errors.Join(err, tx.Rollback())
		}
		flagsJSON, err := json.Marshal(r.Flags)
		if err != nil {
			return errors.Join(err, tx.Rollback())
		}

		hasDateClue := 0
		if r.Folder.HasDateClue {
			hasDateClue = 1
		}
		xmpRel := ""
		xmpForeign := 0
		xmpCreator := ""
		var subjects []string
		if r.XMP != nil {
			xmpRel = r.XMP.RelPath
			if r.XMP.IsForeign {
				xmpForeign = 1
			}
			xmpCreator = r.XMP.CreatorTool
			subjects = r.XMP.Subjects
		}
		subjectsJSON, err := json.Marshal(subjects)
		if err != nil {
			return errors.Join(err, tx.Rollback())
		}

		var presenceID int64
		if err := tx.QueryRow(
			upsertPresence,
			r.RelPath, r.Name, r.Ext, r.SHA256, r.MtimeNS,
			r.Folder.RawRelDir, string(datesJSON), string(yearsJSON), string(tokensJSON), hasDateClue,
			xmpRel, xmpForeign, xmpCreator, string(subjectsJSON), string(flagsJSON),
		).Scan(&presenceID); err != nil {
			return errors.Join(err, tx.Rollback())
		}

		if _, err := tx.Exec("DELETE FROM folder_year_clues WHERE presence_id = ?1", presenceID); err != nil {
			return errors.Join(err, tx.Rollback())
		}
		for _, y := range r.Folder.Years {
			if _, err := tx.Exec(
				"INSERT INTO folder_year_clues (presence_id, year) VALUES (?1, ?2)",
				presenceID, y,
			); err != nil {
				return errors.Join(err, tx.Rollback())
			}
		}
	}

	return tx.Commit()
}

const queryBySHA256SQL = `
SELECT p.id, p.rel_path, p.file_name, p.sha256, c.exif_date_original,
       p.folder_rel_dir, p.folder_dates_json, p.folder_years_json, p.xmp_rel_path, p.xmp_foreign, p.flags_json
FROM presences p
JOIN contents c ON c.sha256 = p.sha256
WHERE p.sha256 = ?1
ORDER BY p.rel_path`

const queryByUncertainYearSQL = `
SELECT p.id, p.rel_path, p.file_name, p.sha256, c.exif_date_original,
       p.folder_rel_dir, p.folder_dates_json, p.folder_years_json, p.xmp_rel_path, p.xmp_foreign, p.flags_json
FROM folder_year_clues y
JOIN presences p ON p.id = y.presence_id
JOIN contents c ON c.sha256 = p.sha256
WHERE y.year = ?1
ORDER BY p.rel_path`

// FindBySHA256 returns all physical presences matching a full content digest.
func (s *Store) FindBySHA256(sha string) ([]StoredPresence, error) {
	return s.queryPresences(queryBySHA256SQL, sha)
}

// FindByUncertainYear returns presences whose historical folder path hints at year.
func (s *Store) FindByUncertainYear(year int) ([]StoredPresence, error) {
	return s.queryPresences(queryByUncertainYearSQL, year)
}

func (s *Store) queryPresences(query string, arg any) (out []StoredPresence, err error) {
	rows, err := s.db.Query(query, arg)
	if err != nil {
		return nil, err
	}
	defer func() {
		if cerr := rows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()

	for rows.Next() {
		var p StoredPresence
		var datesJSON, yearsJSON, flagsJSON string
		var xmpForeign int
		if err := rows.Scan(
			&p.ID, &p.RelPath, &p.FileName, &p.SHA256, &p.ExifDateOriginal,
			&p.FolderRelDir, &datesJSON, &yearsJSON, &p.XmpRelPath, &xmpForeign, &flagsJSON,
		); err != nil {
			return nil, err
		}
		p.XmpForeign = xmpForeign != 0
		if err := json.Unmarshal([]byte(datesJSON), &p.FolderDates); err != nil {
			return nil, err
		}
		if err := json.Unmarshal([]byte(yearsJSON), &p.FolderYears); err != nil {
			return nil, err
		}
		if err := json.Unmarshal([]byte(flagsJSON), &p.Flags); err != nil {
			return nil, err
		}
		out = append(out, p)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	return out, nil
}

// CreateShotWithVersion inserts a new logical shot and its initial version atomically.
func (s *Store) CreateShotWithVersion(originKind, originLabel, captureDate, cameraModel, contentSHA, role string, nowNS int64) (shotID, versionID int64, err error) {
	tx, err := s.db.Begin()
	if err != nil {
		return 0, 0, err
	}
	if err := tx.QueryRow(
		`INSERT INTO shots (origin_kind, origin_label, capture_date_exif, camera_model, created_at_ns)
		 VALUES (?1, ?2, ?3, ?4, ?5) RETURNING id`,
		originKind, originLabel, captureDate, cameraModel, nowNS,
	).Scan(&shotID); err != nil {
		return 0, 0, errors.Join(err, tx.Rollback())
	}
	versionNum := 0
	isLatest := 0
	if role == "developed" {
		versionNum = 1
		isLatest = 1
	}
	if err := tx.QueryRow(
		`INSERT INTO versions (shot_id, content_sha256, version_num, role, is_latest, created_at_ns)
		 VALUES (?1, ?2, ?3, ?4, ?5, ?6) RETURNING id`,
		shotID, contentSHA, versionNum, role, isLatest, nowNS,
	).Scan(&versionID); err != nil {
		return 0, 0, errors.Join(err, tx.Rollback())
	}
	if err := tx.Commit(); err != nil {
		return 0, 0, err
	}
	return shotID, versionID, nil
}

// AddVersionToShot attaches contentSHA to shotID. For developed versions it advances is_latest
// without modifying any existing Collection item pins (D204, D205).
func (s *Store) AddVersionToShot(shotID int64, contentSHA, role string, nowNS int64) (versionID int64, versionNum int, err error) {
	tx, err := s.db.Begin()
	if err != nil {
		return 0, 0, err
	}
	isLatest := 0
	if role == "developed" {
		var maxVer int
		if err := tx.QueryRow(
			`SELECT COALESCE(MAX(version_num), 0) FROM versions WHERE shot_id = ?1 AND role = 'developed'`,
			shotID,
		).Scan(&maxVer); err != nil {
			return 0, 0, errors.Join(err, tx.Rollback())
		}
		versionNum = maxVer + 1
		isLatest = 1
		if _, err := tx.Exec(
			`UPDATE versions SET is_latest = 0 WHERE shot_id = ?1 AND role = 'developed' AND is_latest = 1`,
			shotID,
		); err != nil {
			return 0, 0, errors.Join(err, tx.Rollback())
		}
	}
	if err := tx.QueryRow(
		`INSERT INTO versions (shot_id, content_sha256, version_num, role, is_latest, created_at_ns)
		 VALUES (?1, ?2, ?3, ?4, ?5, ?6) RETURNING id`,
		shotID, contentSHA, versionNum, role, isLatest, nowNS,
	).Scan(&versionID); err != nil {
		return 0, 0, errors.Join(err, tx.Rollback())
	}
	if err := tx.Commit(); err != nil {
		return 0, 0, err
	}
	return versionID, versionNum, nil
}

// VersionByContentSHA returns the version row associated with a full content digest, if any.
func (s *Store) VersionByContentSHA(sha string) (VersionRow, bool, error) {
	var v VersionRow
	var latest int
	err := s.db.QueryRow(
		`SELECT id, shot_id, content_sha256, version_num, role, is_latest, created_at_ns
		 FROM versions WHERE content_sha256 = ?1 ORDER BY id LIMIT 1`,
		sha,
	).Scan(&v.ID, &v.ShotID, &v.ContentSHA256, &v.VersionNum, &v.Role, &latest, &v.CreatedAtNS)
	if errors.Is(err, sql.ErrNoRows) {
		return VersionRow{}, false, nil
	}
	if err != nil {
		return VersionRow{}, false, err
	}
	v.IsLatest = latest != 0
	return v, true, nil
}

// LatestDevelopedForExplore returns only the latest developed version of each shot (D204).
func (s *Store) LatestDevelopedForExplore() (out []ExploreVersionRow, err error) {
	rows, err := s.db.Query(queryLatestExploreSQL)
	if err != nil {
		return nil, err
	}
	defer func() {
		if cerr := rows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	for rows.Next() {
		var r ExploreVersionRow
		if err := rows.Scan(&r.ShotID, &r.VersionID, &r.VersionNum, &r.ContentSHA256, &r.CaptureDateExif, &r.CameraModel); err != nil {
			return nil, err
		}
		out = append(out, r)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	return out, nil
}

// SaveUserCorrection records a protected user correction (D236).
func (s *Store) SaveUserCorrection(targetKind, targetID, field, value string, nowNS int64) (int64, error) {
	return s.insertNote(targetKind, targetID, field, value, "user_override", "user", nowNS)
}

// SaveUncertainNote records an uncertain memory or note kept distinct from verified data (D207, D235).
func (s *Store) SaveUncertainNote(targetKind, targetID, field, value, source string, nowNS int64) (int64, error) {
	return s.insertNote(targetKind, targetID, field, value, "uncertain", source, nowNS)
}

// SaveAnalysisProposal records an automated proposal without altering any user_override (D236).
func (s *Store) SaveAnalysisProposal(targetKind, targetID, field, value, source string, nowNS int64) (ProposalResult, error) {
	var overrideCount int
	if err := s.db.QueryRow(
		`SELECT COUNT(*) FROM notes_and_corrections
		 WHERE target_kind = ?1 AND target_id = ?2 AND field = ?3 AND certainty = 'user_override'`,
		targetKind, targetID, field,
	).Scan(&overrideCount); err != nil {
		return ProposalResult{}, err
	}
	id, err := s.insertNote(targetKind, targetID, field, value, "uncertain", source, nowNS)
	if err != nil {
		return ProposalResult{}, err
	}
	return ProposalResult{NoteID: id, PreservedOverride: overrideCount > 0}, nil
}

func (s *Store) insertNote(targetKind, targetID, field, value, certainty, source string, nowNS int64) (int64, error) {
	var id int64
	err := s.db.QueryRow(
		`INSERT INTO notes_and_corrections (target_kind, target_id, field, value, certainty, source, created_at_ns)
		 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) RETURNING id`,
		targetKind, targetID, field, value, certainty, source, nowNS,
	).Scan(&id)
	return id, err
}

// ListNotes returns all notes, uncertain hints, and user overrides for a target.
func (s *Store) ListNotes(targetKind, targetID string) (out []NoteRow, err error) {
	rows, err := s.db.Query(
		`SELECT id, target_kind, target_id, field, value, certainty, source, created_at_ns
		 FROM notes_and_corrections
		 WHERE target_kind = ?1 AND target_id = ?2
		 ORDER BY id`,
		targetKind, targetID,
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
		var n NoteRow
		if err := rows.Scan(&n.ID, &n.TargetKind, &n.TargetID, &n.Field, &n.Value, &n.Certainty, &n.Source, &n.CreatedAtNS); err != nil {
			return nil, err
		}
		out = append(out, n)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	return out, nil
}

// CreateCollection inserts a new named Collection.
func (s *Store) CreateCollection(name string, nowNS int64) (int64, error) {
	var id int64
	err := s.db.QueryRow(
		`INSERT INTO collections (name, created_at_ns) VALUES (?1, ?2) RETURNING id`,
		name, nowNS,
	).Scan(&id)
	return id, err
}

// AddToCollection enforces D256 and D277: at most one version per shot in each Collection.
func (s *Store) AddToCollection(collectionID, shotID, versionID int64) (CollectionAddResult, error) {
	tx, err := s.db.Begin()
	if err != nil {
		return CollectionAddResult{}, err
	}
	var verShotID int64
	if err := tx.QueryRow(`SELECT shot_id FROM versions WHERE id = ?1`, versionID).Scan(&verShotID); err != nil {
		return CollectionAddResult{}, errors.Join(err, tx.Rollback())
	}
	if verShotID != shotID {
		return CollectionAddResult{}, errors.Join(fmt.Errorf("version %d belongs to shot %d, not %d", versionID, verShotID, shotID), tx.Rollback())
	}

	var existingVersionID int64
	err = tx.QueryRow(
		`SELECT version_id FROM collection_items WHERE collection_id = ?1 AND shot_id = ?2`,
		collectionID, shotID,
	).Scan(&existingVersionID)
	if err == nil {
		if cerr := tx.Commit(); cerr != nil {
			return CollectionAddResult{}, cerr
		}
		if existingVersionID == versionID {
			return CollectionAddResult{
				Status:             "already_present",
				ExistingVersionID:  existingVersionID,
				CandidateVersionID: versionID,
			}, nil
		}
		return CollectionAddResult{
			Status:             "version_conflict",
			ExistingVersionID:  existingVersionID,
			CandidateVersionID: versionID,
		}, nil
	}
	if !errors.Is(err, sql.ErrNoRows) {
		return CollectionAddResult{}, errors.Join(err, tx.Rollback())
	}

	var nextOrder int
	if err := tx.QueryRow(
		`SELECT COALESCE(MAX(sort_order), 0) + 1 FROM collection_items WHERE collection_id = ?1`,
		collectionID,
	).Scan(&nextOrder); err != nil {
		return CollectionAddResult{}, errors.Join(err, tx.Rollback())
	}
	if _, err := tx.Exec(
		`INSERT INTO collection_items (collection_id, shot_id, version_id, sort_order) VALUES (?1, ?2, ?3, ?4)`,
		collectionID, shotID, versionID, nextOrder,
	); err != nil {
		return CollectionAddResult{}, errors.Join(err, tx.Rollback())
	}
	if err := tx.Commit(); err != nil {
		return CollectionAddResult{}, err
	}
	return CollectionAddResult{Status: "added", CandidateVersionID: versionID}, nil
}

// ReplaceCollectionVersion switches a single Collection's pinned version for shotID (D205, D277).
func (s *Store) ReplaceCollectionVersion(collectionID, shotID, newVersionID int64) error {
	tx, err := s.db.Begin()
	if err != nil {
		return err
	}
	var verShotID int64
	if err := tx.QueryRow(`SELECT shot_id FROM versions WHERE id = ?1`, newVersionID).Scan(&verShotID); err != nil {
		return errors.Join(err, tx.Rollback())
	}
	if verShotID != shotID {
		return errors.Join(fmt.Errorf("version %d belongs to shot %d, not %d", newVersionID, verShotID, shotID), tx.Rollback())
	}
	res, err := tx.Exec(
		`UPDATE collection_items SET version_id = ?3 WHERE collection_id = ?1 AND shot_id = ?2`,
		collectionID, shotID, newVersionID,
	)
	if err != nil {
		return errors.Join(err, tx.Rollback())
	}
	affected, err := res.RowsAffected()
	if err != nil {
		return errors.Join(err, tx.Rollback())
	}
	if affected == 0 {
		return errors.Join(fmt.Errorf("shot %d not present in collection %d", shotID, collectionID), tx.Rollback())
	}
	return tx.Commit()
}

// UpdateCollectionLayout stores Preparation position and scale independently of sort_order (D196).
func (s *Store) UpdateCollectionLayout(collectionID, shotID int64, posX, posY, scale float64) error {
	res, err := s.db.Exec(
		`UPDATE collection_items SET pos_x = ?3, pos_y = ?4, scale = ?5 WHERE collection_id = ?1 AND shot_id = ?2`,
		collectionID, shotID, posX, posY, scale,
	)
	if err != nil {
		return err
	}
	affected, err := res.RowsAffected()
	if err != nil {
		return err
	}
	if affected == 0 {
		return fmt.Errorf("shot %d not present in collection %d", shotID, collectionID)
	}
	return nil
}

// CollectionItems returns entries ordered by sort_order and flags newer developed versions (D205).
func (s *Store) CollectionItems(collectionID int64) (out []CollectionItemRow, err error) {
	rows, err := s.db.Query(queryCollectionItemsSQL, collectionID)
	if err != nil {
		return nil, err
	}
	defer func() {
		if cerr := rows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	for rows.Next() {
		var r CollectionItemRow
		if err := rows.Scan(
			&r.CollectionID, &r.ShotID, &r.VersionID, &r.VersionNum, &r.ContentSHA256,
			&r.SortOrder, &r.PosX, &r.PosY, &r.Scale, &r.LatestVersionID,
		); err != nil {
			return nil, err
		}
		r.HasNewerVersion = r.LatestVersionID != r.VersionID
		out = append(out, r)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	return out, nil
}

// LineageLinksByStatus returns lineage links filtered by status ("proposed", "confirmed", "rejected").
func (s *Store) LineageLinksByStatus(status string) (out []LineageLinkRow, err error) {
	rows, err := s.db.Query(queryLineageByStatusSQL, status)
	if err != nil {
		return nil, err
	}
	defer func() {
		if cerr := rows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	for rows.Next() {
		var l LineageLinkRow
		if err := rows.Scan(&l.ID, &l.ParentSHA256, &l.ChildSHA256, &l.Kind, &l.Status, &l.Reason, &l.UpdatedAtNS); err != nil {
			return nil, err
		}
		out = append(out, l)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	return out, nil
}

// ExplainQueryPlan returns SQLite EXPLAIN QUERY PLAN detail lines for a query.
func (s *Store) ExplainQueryPlan(query string, args ...any) (lines []string, err error) {
	rows, err := s.db.Query("EXPLAIN QUERY PLAN "+query, args...)
	if err != nil {
		return nil, err
	}
	defer func() {
		if cerr := rows.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()

	for rows.Next() {
		var id, parent, notused int
		var detail string
		if err := rows.Scan(&id, &parent, &notused, &detail); err != nil {
			return nil, err
		}
		lines = append(lines, detail)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	return lines, nil
}
