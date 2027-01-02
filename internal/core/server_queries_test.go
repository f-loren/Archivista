package core

import (
	"path/filepath"
	"strings"
	"testing"
)

func TestExplainQueryPlanV3(t *testing.T) {
	dbPath := filepath.Join(t.TempDir(), "v3.db")
	store, err := OpenStore(dbPath)
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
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

	cases := map[string]struct {
		q    string
		args []any
	}{
		"explore_photos":  {QueryExplorePhotosSQL, nil},
		"content_path":    {QueryContentRelPathSQL, []any{strings.Repeat("a", 64)}},
		"archive_shots":   {QueryArchiveGroupShotsSQL, []any{"roll", "R01"}},
		"draft_items":     {QueryDraftItemsSQL, []any{int64(1)}},
		"recovery_kind":   {QueryRecoveryByKindSQL, []any{"session_state"}},
		"shot_versions":   {QueryShotVersionsSQL, []any{int64(1)}},
	}

	for name, tc := range cases {
		plan, err := store.ExplainQueryPlan(tc.q, tc.args...)
		if err != nil {
			t.Fatalf("EXPLAIN %s: %v", name, err)
		}
		joined := strings.Join(plan, " | ")
		if !strings.Contains(joined, "SEARCH") || !strings.Contains(joined, "INDEX") {
			t.Fatalf("query %s missing index SEARCH: %s", name, joined)
		}
	}
}

func TestMigrazioneV2toV3(t *testing.T) {
	dbPath := filepath.Join(t.TempDir(), "upgrade_v2_v3.db")
	store, err := OpenStore(dbPath)
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
	}
	if err := store.MarkSessionActive(100); err != nil {
		t.Fatalf("MarkSessionActive: %v", err)
	}
	if err := store.WriteRecoveryRecord("session_state", map[string]string{"tour_id": "t1"}, 101); err != nil {
		t.Fatalf("WriteRecoveryRecord: %v", err)
	}
	_, _, hasRec, err := store.PendingCrashRecovery()
	if err != nil || !hasRec {
		t.Fatalf("expected crash recovery true, got hasRec=%v err=%v", hasRec, err)
	}
	if err := store.MarkCleanShutdown(102); err != nil {
		t.Fatalf("MarkCleanShutdown: %v", err)
	}
	_, _, hasRec, err = store.PendingCrashRecovery()
	if err != nil || hasRec {
		t.Fatalf("expected crash recovery false after clean shutdown, got hasRec=%v err=%v", hasRec, err)
	}
	if err := store.Close(); err != nil {
		t.Fatalf("close store: %v", err)
	}
}
