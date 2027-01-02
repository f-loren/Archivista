package core

import (
	"database/sql"
	"errors"
	"fmt"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
)

// LineageSummary reports catalog synchronization counts without auto-merging uncertain pairs (D233).
type LineageSummary struct {
	ShotsCreated  int
	ProposedLinks int
}

var devVersionSuffixRe = regexp.MustCompile(`(?i)[-_ ](?:v\d+|edit\d*)$`)

func baseStemForLineage(fileName string) string {
	stem := strings.ToLower(strings.TrimSuffix(fileName, filepath.Ext(fileName)))
	return devVersionSuffixRe.ReplaceAllString(stem, "")
}

func versionRoleForKind(kind string) string {
	switch kind {
	case "raw":
		return "original_raw"
	case "scan":
		return "original_scan"
	default:
		return "developed"
	}
}

func originKindForRecord(r PhotoRecord) (kind, label string) {
	scope := blockRootDir(r.Folder.RawRelDir)
	if r.Kind == "scan" || isInsideScanDir(r.Folder.RawRelDir) {
		return "roll", scope
	}
	if scope != "" {
		return "origin_collection", scope
	}
	return "unknown", ""
}

func isCollisionRecord(r PhotoRecord) bool {
	return slices.Contains(r.Flags, "collision_same_meta_diff_content")
}

// SyncInventoryToCatalog persists an inventory report, ensures every distinct content has an
// autonomous shot (D232), and proposes candidate lineage links without auto-merging (D233).
func SyncInventoryToCatalog(store *Store, rep *InventoryReport, nowNS int64) (*LineageSummary, error) {
	if err := store.SaveInventory(rep); err != nil {
		return nil, err
	}
	summary := &LineageSummary{}

	// Deduplicate distinct contents in deterministic order (rep.Files is sorted by RelPath).
	seenSHA := make(map[string]struct{})
	for _, r := range rep.Files {
		if _, ok := seenSHA[r.SHA256]; ok {
			continue
		}
		seenSHA[r.SHA256] = struct{}{}
		_, exists, err := store.VersionByContentSHA(r.SHA256)
		if err != nil {
			return nil, err
		}
		if exists {
			continue
		}
		origKind, origLabel := originKindForRecord(r)
		role := versionRoleForKind(r.Kind)
		if _, _, err := store.CreateShotWithVersion(
			origKind, origLabel, r.Exif.DateOriginal, r.Exif.Model, r.SHA256, role, nowNS,
		); err != nil {
			return nil, err
		}
		summary.ShotsCreated++
	}

	// Build candidate proposals excluding any record flagged as an ambiguous collision.
	var eligible []PhotoRecord
	for _, r := range rep.Files {
		if isCollisionRecord(r) {
			continue
		}
		eligible = append(eligible, r)
	}

	type proposal struct {
		parent string
		child  string
		kind   string
		reason string
	}
	var candidates []proposal
	propSeen := make(map[string]struct{})
	addProp := func(parent, child, kind, reason string) {
		if parent == child {
			return
		}
		key := parent + "|" + child + "|" + kind
		if _, ok := propSeen[key]; ok {
			return
		}
		propSeen[key] = struct{}{}
		candidates = append(candidates, proposal{parent: parent, child: child, kind: kind, reason: reason})
	}

	for i := 0; i < len(eligible); i++ {
		for j := i + 1; j < len(eligible); j++ {
			a, b := eligible[i], eligible[j]
			if a.SHA256 == b.SHA256 {
				continue // exact duplicate, handled separately (D231)
			}
			sameScope := blockRootDir(a.Folder.RawRelDir) == blockRootDir(b.Folder.RawRelDir)
			stemA := baseStemForLineage(a.Name)
			stemB := baseStemForLineage(b.Name)
			sameBaseStem := stemA != "" && stemA == stemB
			sameUID := a.Exif.ImageUniqueID != "" && a.Exif.ImageUniqueID == b.Exif.ImageUniqueID

			aOrig := a.Kind == "raw" || a.Kind == "scan"
			bOrig := b.Kind == "raw" || b.Kind == "scan"

			switch {
			case aOrig && b.Kind == "developed":
				if (sameScope && sameBaseStem) || sameUID {
					kind := "raw_to_dev"
					if a.Kind == "scan" {
						kind = "scan_to_dev"
					}
					reason := "same_block_stem"
					if sameUID {
						reason = "same_image_unique_id"
					}
					addProp(a.SHA256, b.SHA256, kind, reason)
				}
			case bOrig && a.Kind == "developed":
				if (sameScope && sameBaseStem) || sameUID {
					kind := "raw_to_dev"
					if b.Kind == "scan" {
						kind = "scan_to_dev"
					}
					reason := "same_block_stem"
					if sameUID {
						reason = "same_image_unique_id"
					}
					addProp(b.SHA256, a.SHA256, kind, reason)
				}
			case a.Kind == "developed" && b.Kind == "developed":
				if sameUID || (sameScope && sameBaseStem) {
					parent, child := a, b
					rawA := strings.ToLower(strings.TrimSuffix(a.Name, filepath.Ext(a.Name)))
					rawB := strings.ToLower(strings.TrimSuffix(b.Name, filepath.Ext(b.Name)))
					if rawA != stemA && rawB == stemB {
						parent, child = b, a
					} else if rawA == rawB && a.RelPath > b.RelPath {
						parent, child = b, a
					}
					reason := "same_block_base_stem"
					if sameUID {
						reason = "same_image_unique_id"
					}
					addProp(parent.SHA256, child.SHA256, "dev_to_dev", reason)
				}
			}
		}
	}

	for _, c := range candidates {
		res, err := store.db.Exec(
			`INSERT INTO lineage_links (parent_sha256, child_sha256, kind, status, reason, updated_at_ns)
			 VALUES (?1, ?2, ?3, 'proposed', ?4, ?5)
			 ON CONFLICT(parent_sha256, child_sha256, kind) DO NOTHING`,
			c.parent, c.child, c.kind, c.reason, nowNS,
		)
		if err != nil {
			return nil, err
		}
		n, err := res.RowsAffected()
		if err != nil {
			return nil, err
		}
		if n > 0 {
			summary.ProposedLinks++
		}
	}
	return summary, nil
}

// ConfirmLineage marks a link confirmed and attaches child_sha256 as a version of the parent's shot
// without altering versions already pinned in Collections (D204, D205, D233).
func ConfirmLineage(store *Store, linkID int64, nowNS int64) (parentShotID int64, err error) {
	tx, err := store.db.Begin()
	if err != nil {
		return 0, err
	}
	var parentSHA, childSHA, kind string
	if err := tx.QueryRow(
		`SELECT parent_sha256, child_sha256, kind FROM lineage_links WHERE id = ?1`,
		linkID,
	).Scan(&parentSHA, &childSHA, &kind); err != nil {
		return 0, errors.Join(err, tx.Rollback())
	}

	if err := tx.QueryRow(
		`SELECT shot_id FROM versions WHERE content_sha256 = ?1 ORDER BY id LIMIT 1`,
		parentSHA,
	).Scan(&parentShotID); err != nil {
		return 0, errors.Join(fmt.Errorf("parent content %s missing version: %w", parentSHA, err), tx.Rollback())
	}

	var childContentKind string
	if err := tx.QueryRow(`SELECT kind FROM contents WHERE sha256 = ?1`, childSHA).Scan(&childContentKind); err != nil {
		return 0, errors.Join(err, tx.Rollback())
	}
	childRole := versionRoleForKind(childContentKind)
	if kind == "raw_to_dev" || kind == "scan_to_dev" || kind == "dev_to_dev" {
		childRole = "developed"
	}

	var childVersionID, childShotID int64
	err = tx.QueryRow(
		`SELECT id, shot_id FROM versions WHERE content_sha256 = ?1 ORDER BY id LIMIT 1`,
		childSHA,
	).Scan(&childVersionID, &childShotID)
	if err != nil && !errors.Is(err, sql.ErrNoRows) {
		return 0, errors.Join(err, tx.Rollback())
	}

	if errors.Is(err, sql.ErrNoRows) {
		verNum := 0
		isLatest := 0
		if childRole == "developed" {
			var maxVer int
			if err := tx.QueryRow(
				`SELECT COALESCE(MAX(version_num), 0) FROM versions WHERE shot_id = ?1 AND role = 'developed'`,
				parentShotID,
			).Scan(&maxVer); err != nil {
				return 0, errors.Join(err, tx.Rollback())
			}
			verNum = maxVer + 1
			isLatest = 1
			if _, err := tx.Exec(
				`UPDATE versions SET is_latest = 0 WHERE shot_id = ?1 AND role = 'developed' AND is_latest = 1`,
				parentShotID,
			); err != nil {
				return 0, errors.Join(err, tx.Rollback())
			}
		}
		if _, err := tx.Exec(
			`INSERT INTO versions (shot_id, content_sha256, version_num, role, is_latest, created_at_ns)
			 VALUES (?1, ?2, ?3, ?4, ?5, ?6)`,
			parentShotID, childSHA, verNum, childRole, isLatest, nowNS,
		); err != nil {
			return 0, errors.Join(err, tx.Rollback())
		}
	} else if childShotID != parentShotID {
		// Prevent silently overwriting a Collection that already pins both shots separately.
		var conflictCount int
		if err := tx.QueryRow(
			`SELECT COUNT(*) FROM collection_items c1
			 JOIN collection_items c2 ON c1.collection_id = c2.collection_id
			 WHERE c1.shot_id = ?1 AND c2.shot_id = ?2`,
			parentShotID, childShotID,
		).Scan(&conflictCount); err != nil {
			return 0, errors.Join(err, tx.Rollback())
		}
		if conflictCount > 0 {
			return 0, errors.Join(fmt.Errorf("cannot merge shots %d and %d: both pinned in same collection", parentShotID, childShotID), tx.Rollback())
		}

		verNum := 0
		isLatest := 0
		if childRole == "developed" {
			var maxVer int
			if err := tx.QueryRow(
				`SELECT COALESCE(MAX(version_num), 0) FROM versions WHERE shot_id = ?1 AND role = 'developed'`,
				parentShotID,
			).Scan(&maxVer); err != nil {
				return 0, errors.Join(err, tx.Rollback())
			}
			verNum = maxVer + 1
			isLatest = 1
			if _, err := tx.Exec(
				`UPDATE versions SET is_latest = 0 WHERE shot_id = ?1 AND role = 'developed' AND is_latest = 1`,
				parentShotID,
			); err != nil {
				return 0, errors.Join(err, tx.Rollback())
			}
		}
		if _, err := tx.Exec(
			`UPDATE versions SET shot_id = ?1, version_num = ?2, role = ?3, is_latest = ?4 WHERE id = ?5`,
			parentShotID, verNum, childRole, isLatest, childVersionID,
		); err != nil {
			return 0, errors.Join(err, tx.Rollback())
		}
		if _, err := tx.Exec(
			`UPDATE collection_items SET shot_id = ?1 WHERE shot_id = ?2 AND version_id = ?3`,
			parentShotID, childShotID, childVersionID,
		); err != nil {
			return 0, errors.Join(err, tx.Rollback())
		}
		var remaining int
		if err := tx.QueryRow(`SELECT COUNT(*) FROM versions WHERE shot_id = ?1`, childShotID).Scan(&remaining); err != nil {
			return 0, errors.Join(err, tx.Rollback())
		}
		if remaining == 0 {
			if _, err := tx.Exec(`DELETE FROM shots WHERE id = ?1`, childShotID); err != nil {
				return 0, errors.Join(err, tx.Rollback())
			}
		}
	}

	if _, err := tx.Exec(
		`UPDATE lineage_links SET status = 'confirmed', updated_at_ns = ?2 WHERE id = ?1`,
		linkID, nowNS,
	); err != nil {
		return 0, errors.Join(err, tx.Rollback())
	}
	if err := tx.Commit(); err != nil {
		return 0, err
	}
	return parentShotID, nil
}

// RejectLineage marks a proposed link rejected so future scans do not re-propose it (D233).
func RejectLineage(store *Store, linkID int64, nowNS int64) error {
	res, err := store.db.Exec(
		`UPDATE lineage_links SET status = 'rejected', updated_at_ns = ?2 WHERE id = ?1`,
		linkID, nowNS,
	)
	if err != nil {
		return err
	}
	n, err := res.RowsAffected()
	if err != nil {
		return err
	}
	if n == 0 {
		return fmt.Errorf("lineage link %d not found", linkID)
	}
	return nil
}
