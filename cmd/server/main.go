package main

import (
	"context"
	"errors"
	"flag"
	"log"
	"net/http"
	"os"
	"os/signal"
	"strconv"
	"syscall"
	"time"

	"github.com/f-loren/Archivista/internal/core"
	"github.com/f-loren/Archivista/internal/httpapi"
)

func envOr(key, fallback string) string {
	if v := os.Getenv(key); v != "" {
		return v
	}
	return fallback
}

func envIntOr(key string, fallback int) int {
	if v := os.Getenv(key); v != "" {
		if n, err := strconv.Atoi(v); err == nil && n >= 0 {
			return n
		}
	}
	return fallback
}

func main() {
	addr := flag.String("addr", envOr("ARCHIVISTA_ADDR", "127.0.0.1:8090"), "HTTP listen address")
	photosDir := flag.String("photos", envOr("ARCHIVISTA_PHOTOS", ""), "read-only photo root directory")
	dbPath := flag.String("db", envOr("ARCHIVISTA_DB", "./data/archivista.db"), "SQLite catalog path")
	cacheDir := flag.String("cache", envOr("ARCHIVISTA_CACHE", "./data/previews"), "local preview cache directory")
	frontendDir := flag.String("frontend", envOr("ARCHIVISTA_FRONTEND", "./frontend"), "frontend static directory")
	mediaWorkers := flag.Int("workers", envIntOr("ARCHIVISTA_MEDIA_WORKERS", 0), "max parallel media workers (0=auto)")
	demo := flag.Bool("demo", false, "generate a temporary synthetic archive for testing")
	flag.Parse()

	var tempDemoDir string
	if *demo {
		dir, err := os.MkdirTemp("", "archivista-demo-*")
		if err != nil {
			log.Fatalf("create demo dir: %v", err)
		}
		tempDemoDir = dir
		defer func() {
			if rerr := os.RemoveAll(tempDemoDir); rerr != nil {
				log.Printf("cleanup demo dir: %v", rerr)
			}
		}()

		pDir, dPath, cDir, err := seedDemoWorkspace(tempDemoDir)
		if err != nil {
			log.Fatalf("seed demo workspace: %v", err)
		}
		*photosDir = pDir
		*dbPath = dPath
		*cacheDir = cDir
	}

	store, err := core.OpenStore(*dbPath)
	if err != nil {
		log.Fatalf("open store: %v", err)
	}

	if *demo {
		if err := populateDemoCatalog(store, *photosDir); err != nil {
			log.Printf("demo catalog error: %v", err)
			if cerr := store.Close(); cerr != nil {
				log.Printf("close store: %v", cerr)
			}
			os.Exit(1)
		}
	}

	srv, err := httpapi.NewServer(httpapi.Config{
		Store:           store,
		PhotoRootDir:    *photosDir,
		PreviewCacheDir: *cacheDir,
		FrontendDir:     *frontendDir,
		MediaWorkers:    *mediaWorkers,
	})
	if err != nil {
		log.Printf("create server: %v", err)
		if cerr := store.Close(); cerr != nil {
			log.Printf("close store: %v", cerr)
		}
		os.Exit(1)
	}

	ctx, stop := signal.NotifyContext(context.Background(), syscall.SIGINT, syscall.SIGTERM)
	defer stop()

	if err := srv.PrewarmPreviews(ctx); err != nil && !errors.Is(err, context.Canceled) {
		log.Printf("preview prewarm warning: %v", err)
	}

	caps := srv.Media().Capabilities()
	httpSrv := &http.Server{
		Addr:              *addr,
		Handler:           srv.Handler(),
		ReadHeaderTimeout: 10 * time.Second,
	}

	errCh := make(chan error, 1)
	go func() {
		log.Printf(
			"Archivista server listening on http://%s (demo=%v, disk_online=%v, media: vips=%v exiftool=%v libraw=%v libheif=%v)",
			*addr, *demo, srv.Media().IsDiskOnline(), caps.VipsThumbnail, caps.ExifTool, caps.LibRaw, caps.HeifConvert,
		)
		errCh <- httpSrv.ListenAndServe()
	}()

	select {
	case err := <-errCh:
		if err != nil && !errors.Is(err, http.ErrServerClosed) {
			log.Printf("server error: %v", err)
		}
	case <-ctx.Done():
		log.Printf("shutdown signal received, draining connections...")
		// Close SSE streams first so Shutdown returns promptly without closing DB early.
		srv.CloseEvents()
		shutCtx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
		if err := httpSrv.Shutdown(shutCtx); err != nil {
			log.Printf("http shutdown error: %v", err)
		}
		cancel()
		// Voluntary exit clears temporary Cart/flags recovery state (D214, D215, D267).
		if err := store.MarkCleanShutdown(time.Now().UnixNano()); err != nil {
			log.Printf("mark clean shutdown error: %v", err)
		}
	}

	if err := store.Close(); err != nil {
		log.Printf("store close error: %v", err)
	}
}
