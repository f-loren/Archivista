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

var migrations = []string{schemaV1}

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
	FolderYears      []int
	XmpRelPath       string
	XmpForeign       bool
	Flags            []string
}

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
	folder_rel_dir, folder_years_json, folder_tokens_json, folder_has_date_clue,
	xmp_rel_path, xmp_foreign, xmp_creator_tool, xmp_subjects_json, flags_json
) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
ON CONFLICT(rel_path) DO UPDATE SET
	file_name = excluded.file_name,
	ext = excluded.ext,
	sha256 = excluded.sha256,
	mtime_ns = excluded.mtime_ns,
	folder_rel_dir = excluded.folder_rel_dir,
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
			r.Folder.RawRelDir, string(yearsJSON), string(tokensJSON), hasDateClue,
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
       p.folder_rel_dir, p.folder_years_json, p.xmp_rel_path, p.xmp_foreign, p.flags_json
FROM presences p
JOIN contents c ON c.sha256 = p.sha256
WHERE p.sha256 = ?1
ORDER BY p.rel_path`

const queryByUncertainYearSQL = `
SELECT p.id, p.rel_path, p.file_name, p.sha256, c.exif_date_original,
       p.folder_rel_dir, p.folder_years_json, p.xmp_rel_path, p.xmp_foreign, p.flags_json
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
		var yearsJSON, flagsJSON string
		var xmpForeign int
		if err := rows.Scan(
			&p.ID, &p.RelPath, &p.FileName, &p.SHA256, &p.ExifDateOriginal,
			&p.FolderRelDir, &yearsJSON, &p.XmpRelPath, &xmpForeign, &flagsJSON,
		); err != nil {
			return nil, err
		}
		p.XmpForeign = xmpForeign != 0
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
