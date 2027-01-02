package main

import (
	"errors"
	"fmt"
	"image"
	"image/color"
	"image/jpeg"
	"math"
	"os"
	"path/filepath"

	"github.com/f-loren/Archivista/internal/core"
)

type demoSpec struct {
	relPath string
	w, h    int
	bgA     color.RGBA
	bgB     color.RGBA
	accent  color.RGBA
	bw      bool
	tags    []string
	year    string
}

func seedDemoWorkspace(baseDir string) (photosDir, dbPath, cacheDir string, err error) {
	photosDir = filepath.Join(baseDir, "photos")
	dbPath = filepath.Join(baseDir, "catalog", "archivista.db")
	cacheDir = filepath.Join(baseDir, "previews")
	if err := os.MkdirAll(photosDir, 0o755); err != nil {
		return "", "", "", err
	}

	specs := []demoSpec{
		// R01: analog roll including one shot with v.1 B&W + v.2 color (Foto 18 demo).
		{"R01_2024-05_Costa/sviluppate/R01_01.jpg", 900, 600, color.RGBA{18, 22, 26, 255}, color.RGBA{196, 198, 200, 255}, color.RGBA{240, 240, 240, 255}, true, []string{"mare", "orizzonte", "bianco e nero"}, "2024"},
		{"R01_2024-05_Costa/sviluppate/R01_01_v2.jpg", 900, 600, color.RGBA{14, 34, 52, 255}, color.RGBA{214, 148, 92, 255}, color.RGBA{186, 46, 36, 255}, false, []string{"mare", "orizzonte", "sera"}, "2024"},
		{"R01_2024-05_Costa/sviluppate/R01_02.jpg", 600, 900, color.RGBA{20, 28, 38, 255}, color.RGBA{108, 126, 144, 255}, color.RGBA{226, 210, 184, 255}, false, []string{"architettura", "verticale", "ombra"}, "2024"},
		{"R01_2024-05_Costa/sviluppate/R01_03.jpg", 720, 720, color.RGBA{46, 18, 16, 255}, color.RGBA{168, 72, 48, 255}, color.RGBA{235, 228, 218, 255}, false, []string{"muro", "geometria", "luce"}, "2024"},
		{"R01_2024-05_Costa/sviluppate/R01_04.jpg", 960, 540, color.RGBA{12, 16, 24, 255}, color.RGBA{64, 92, 118, 255}, color.RGBA{212, 174, 118, 255}, false, []string{"notte", "silenzio", "acqua"}, "2024"},
		{"R01_2024-05_Costa/sviluppate/R01_05.jpg", 720, 900, color.RGBA{24, 24, 24, 255}, color.RGBA{148, 148, 148, 255}, color.RGBA{245, 245, 245, 255}, true, []string{"nebbia", "albero", "inverno"}, "2024"},
		{"R01_2024-05_Costa/sviluppate/R01_06.jpg", 900, 600, color.RGBA{34, 42, 32, 255}, color.RGBA{132, 146, 112, 255}, color.RGBA{222, 198, 128, 255}, false, []string{"vento", "erba", "campagna"}, "2024"},
		// R02: analog roll with scan-only and developed photos.
		{"R02_2023-10_Citta/conversione/R02_01.jpg", 900, 600, color.RGBA{16, 22, 32, 255}, color.RGBA{88, 118, 152, 255}, color.RGBA{228, 92, 62, 255}, false, []string{"pioggia", "strada", "notte"}, "2023"},
		{"R02_2023-10_Citta/conversione/R02_02.jpg", 640, 800, color.RGBA{22, 22, 22, 255}, color.RGBA{182, 182, 182, 255}, color.RGBA{250, 250, 250, 255}, true, []string{"scale", "ombre", "persone"}, "2023"},
		{"R02_2023-10_Citta/conversione/R02_03.jpg", 900, 600, color.RGBA{30, 38, 48, 255}, color.RGBA{196, 174, 144, 255}, color.RGBA{18, 20, 22, 255}, false, []string{"cemento", "mare", "minimal"}, "2023"},
		{"R02_2023-10_Citta/conversione/R02_04.jpg", 720, 720, color.RGBA{14, 18, 28, 255}, color.RGBA{58, 72, 112, 255}, color.RGBA{234, 228, 210, 255}, false, []string{"finestra", "luce", "tende"}, "2023"},
		{"R02_2023-10_Citta/conversione/R02_05.jpg", 900, 600, color.RGBA{54, 34, 28, 255}, color.RGBA{210, 144, 98, 255}, color.RGBA{26, 30, 34, 255}, false, []string{"tramonto", "orizzonte", "figura"}, "2023"},
		// D01: digital origin collection.
		{"D01_2025-02_Studio/sviluppate/D01_01.jpg", 900, 600, color.RGBA{18, 44, 48, 255}, color.RGBA{64, 132, 136, 255}, color.RGBA{234, 94, 52, 255}, false, []string{"sedia", "colore", "sera"}, "2025"},
		{"D01_2025-02_Studio/sviluppate/D01_02.jpg", 600, 900, color.RGBA{24, 26, 34, 255}, color.RGBA{136, 144, 168, 255}, color.RGBA{242, 232, 214, 255}, false, []string{"tessuto", "vento", "spiaggia"}, "2025"},
		{"D01_2025-02_Studio/sviluppate/D01_03.jpg", 960, 540, color.RGBA{20, 20, 20, 255}, color.RGBA{128, 128, 128, 255}, color.RGBA{232, 232, 232, 255}, true, []string{"isola", "nebbia", "acqua"}, "2025"},
		{"D01_2025-02_Studio/sviluppate/D01_04.jpg", 720, 720, color.RGBA{38, 28, 44, 255}, color.RGBA{176, 128, 118, 255}, color.RGBA{24, 34, 26, 255}, false, []string{"cipresso", "colline", "crepuscolo"}, "2025"},
		{"D01_2025-02_Studio/sviluppate/D01_05.jpg", 900, 600, color.RGBA{26, 38, 56, 255}, color.RGBA{112, 168, 186, 255}, color.RGBA{218, 64, 48, 255}, false, []string{"ombrellone", "spiaggia", "vento"}, "2025"},
		{"D01_2025-02_Studio/sviluppate/D01_06.jpg", 640, 800, color.RGBA{20, 28, 34, 255}, color.RGBA{92, 108, 118, 255}, color.RGBA{240, 240, 238, 255}, false, []string{"gabbiano", "movimento", "mare"}, "2025"},
	}

	for i, sp := range specs {
		full := filepath.Join(photosDir, filepath.FromSlash(sp.relPath))
		if err := os.MkdirAll(filepath.Dir(full), 0o755); err != nil {
			return "", "", "", err
		}
		if err := writeSynthArtworkJPEG(full, sp, i); err != nil {
			return "", "", "", err
		}
		if len(sp.tags) > 0 {
			xmpPath := full + ".xmp"
			var items string
			for _, tg := range sp.tags {
				items += fmt.Sprintf("        <rdf:li>%s</rdf:li>\n", tg)
			}
			xmp := fmt.Sprintf(`<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
  <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
    <rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:dc="http://purl.org/dc/elements/1.1/">
      <xmp:CreatorTool>Archivista</xmp:CreatorTool>
      <dc:subject><rdf:Bag>
%s      </rdf:Bag></dc:subject>
    </rdf:Description>
  </rdf:RDF>
</x:xmpmeta>`, items)
			if err := os.WriteFile(xmpPath, []byte(xmp), 0o644); err != nil {
				return "", "", "", err
			}
		}
	}

	// Add one scan-only shot (no developed JPG) so Archive clearly shows undeveloped originals (D206).
	scanOnly := filepath.Join(photosDir, "R02_2023-10_Citta", "scansione", "R02_09_NEGATIVO.tif")
	if err := os.MkdirAll(filepath.Dir(scanOnly), 0o755); err != nil {
		return "", "", "", err
	}
	minimalTIFF := []byte{'I', 'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x00, 0x01, 4, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0}
	if err := os.WriteFile(scanOnly, minimalTIFF, 0o644); err != nil {
		return "", "", "", err
	}

	return photosDir, dbPath, cacheDir, nil
}

func populateDemoCatalog(store *core.Store, photosDir string) error {
	rep, err := core.ScanInventory(photosDir)
	if err != nil {
		return err
	}
	now := int64(1_735_819_200_000_000_000)
	if _, err := core.SyncInventoryToCatalog(store, rep, now); err != nil {
		return err
	}

	// Confirm the R01_01 v.1 -> v.2 lineage so v.2 appears in Esplora and Raccolta A pins v.1 (D204, D205, D277).
	var v1SHA, v2SHA string
	for _, f := range rep.Files {
		switch f.Name {
		case "R01_01.jpg":
			v1SHA = f.SHA256
		case "R01_01_v2.jpg":
			v2SHA = f.SHA256
		}
	}
	links, err := store.LineageLinksByStatus("proposed")
	if err != nil {
		return err
	}
	var shotID int64
	for _, l := range links {
		if l.ParentSHA256 == v1SHA && l.ChildSHA256 == v2SHA {
			shotID, err = core.ConfirmLineage(store, l.ID, now+1)
			if err != nil {
				return err
			}
		}
	}
	if shotID != 0 {
		v1Row, ok, err := store.VersionByContentSHA(v1SHA)
		if err != nil {
			return err
		}
		if ok {
			colID, err := store.CreateCollection("Raccolta A", now+2)
			if err != nil {
				return err
			}
			if _, err := store.AddToCollection(colID, shotID, v1Row.ID); err != nil {
				return err
			}
			if _, err := store.SaveUncertainNote("shot", fmt.Sprintf("%d", shotID), "year", "2023 o 2024", "note", now+3); err != nil {
				return err
			}
		}
	}
	return nil
}

func writeSynthArtworkJPEG(path string, sp demoSpec, idx int) error {
	img := image.NewRGBA(image.Rect(0, 0, sp.w, sp.h))
	cx := float64(sp.w) * (0.28 + 0.44*float64((idx*3)%5)/4.0)
	cy := float64(sp.h) * (0.26 + 0.48*float64((idx*2)%4)/3.0)
	horizon := float64(sp.h) * (0.42 + 0.24*float64(idx%3)/2.0)

	for y := 0; y < sp.h; y++ {
		ty := float64(y) / float64(sp.h)
		for x := 0; x < sp.w; x++ {
			tx := float64(x) / float64(sp.w)
			mix := ty*0.72 + tx*0.28
			if y > int(horizon) {
				mix = mix*0.55 + 0.45
			}
			r := float64(sp.bgA.R)*(1-mix) + float64(sp.bgB.R)*mix
			g := float64(sp.bgA.G)*(1-mix) + float64(sp.bgB.G)*mix
			b := float64(sp.bgA.B)*(1-mix) + float64(sp.bgB.B)*mix

			// Subtle geometric accent shape unique per photo.
			d := math.Hypot(float64(x)-cx, float64(y)-cy)
			rad := float64(min(sp.w, sp.h)) * (0.09 + 0.04*float64(idx%3))
			switch idx % 3 {
			case 0:
				if d < rad {
					edge := max(0, min(1, (rad-d)/18.0))
					r = r*(1-edge) + float64(sp.accent.R)*edge
					g = g*(1-edge) + float64(sp.accent.G)*edge
					b = b*(1-edge) + float64(sp.accent.B)*edge
				}
			case 1:
				if float64(x) > cx-rad*0.7 && float64(x) < cx+rad*0.7 && float64(y) > cy-rad*1.1 && float64(y) < cy+rad*1.1 {
					r = r*0.25 + float64(sp.accent.R)*0.75
					g = g*0.25 + float64(sp.accent.G)*0.75
					b = b*0.25 + float64(sp.accent.B)*0.75
				}
			default:
				diag := math.Abs((float64(x)-cx)*0.7 + (float64(y)-cy))
				if diag < rad*0.42 {
					r = r*0.2 + float64(sp.accent.R)*0.8
					g = g*0.2 + float64(sp.accent.G)*0.8
					b = b*0.2 + float64(sp.accent.B)*0.8
				}
			}

			// Fine tonal grain for tactile darkroom look.
			hash := (x*73856093 ^ y*19349663 ^ idx*83492791) & 15
			grain := float64(hash-8) * 1.15
			r = max(0, min(255, r+grain))
			g = max(0, min(255, g+grain))
			b = max(0, min(255, b+grain))

			if sp.bw {
				l := 0.299*r + 0.587*g + 0.114*b
				r, g, b = l, l, l
			}
			img.SetRGBA(x, y, color.RGBA{uint8(r), uint8(g), uint8(b), 255})
		}
	}

	f, err := os.OpenFile(path, os.O_CREATE|os.O_WRONLY|os.O_TRUNC, 0o644)
	if err != nil {
		return err
	}
	if err := jpeg.Encode(f, img, &jpeg.Options{Quality: 86}); err != nil {
		return errors.Join(err, f.Close())
	}
	return f.Close()
}
