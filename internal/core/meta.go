package core

import (
	"bytes"
	"encoding/binary"
	"encoding/xml"
	"errors"
	"io"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"unicode"
)

const (
	nsXMP       = "http://ns.adobe.com/xap/1.0/"
	nsDC        = "http://purl.org/dc/elements/1.1/"
	nsRDF       = "http://www.w3.org/1999/02/22-rdf-syntax-ns#"
	nsLightroom = "http://ns.adobe.com/lightroom/1.0/"
	nsCRS       = "http://ns.adobe.com/camera-raw-settings/1.0/"
	nsDarktable = "http://darktable.sf.net/"
)

// ExifMeta holds read-only photographic metadata extracted from EXIF/TIFF structures.
type ExifMeta struct {
	Make          string `json:"make"`
	Model         string `json:"model"`
	DateOriginal  string `json:"date_original"`
	ImageUniqueID string `json:"image_unique_id"`
	Orientation   int    `json:"orientation"`
	Width         int    `json:"width"`
	Height        int    `json:"height"`
	HasPreview    bool   `json:"has_preview"`
}

// XmpSidecar holds parsed metadata from an adjacent XMP sidecar file.
type XmpSidecar struct {
	RelPath              string   `json:"rel_path"`
	CreatorTool          string   `json:"creator_tool"`
	Rating               string   `json:"rating"`
	Label                string   `json:"label"`
	Subjects             []string `json:"subjects"`
	HierarchicalSubjects []string `json:"hierarchical_subjects"`
	ForeignTags          []string `json:"foreign_tags"`
	IsForeign            bool     `json:"is_foreign"`
	IsArchivistaOwn      bool     `json:"is_archivista_own"`
}

// FolderClue preserves historical folder hints separately from verified EXIF metadata.
type FolderClue struct {
	RawRelDir   string   `json:"raw_rel_dir"`
	Dates       []string `json:"dates"`
	Years       []int    `json:"years"`
	Tokens      []string `json:"tokens"`
	HasDateClue bool     `json:"has_date_clue"`
}

var (
	folderDateFullRe  = regexp.MustCompile(`(?:^|[^0-9])((?:19|20)\d{2})[-_.](0[1-9]|1[0-2])[-_.](0[1-9]|[12]\d|3[01])(?:$|[^0-9])`)
	folderDateMonthRe = regexp.MustCompile(`(?:^|[^0-9])((?:19|20)\d{2})[-_.](0[1-9]|1[0-2])(?:$|[^0-9])`)
)

// ReadJPEGExif scans JPEG markers sequentially (without a fixed header cap) up to SOS/EOI.
func ReadJPEGExif(path string) (meta ExifMeta, err error) {
	meta = ExifMeta{Orientation: 1}
	f, err := os.Open(path)
	if err != nil {
		return meta, err
	}
	defer func() {
		if cerr := f.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()

	var soi [2]byte
	if _, err := io.ReadFull(f, soi[:]); err != nil {
		if errors.Is(err, io.EOF) || errors.Is(err, io.ErrUnexpectedEOF) {
			return meta, nil
		}
		return meta, err
	}
	if soi[0] != 0xFF || soi[1] != 0xD8 {
		return meta, nil
	}

	var b [1]byte
	var lenBuf [2]byte
	exifFound := false
	sofFound := false
	for {
		// Advance to the next 0xFF marker prefix and skip fill bytes.
		if _, err := io.ReadFull(f, b[:]); err != nil {
			if errors.Is(err, io.EOF) {
				return meta, nil
			}
			return meta, err
		}
		if b[0] != 0xFF {
			return meta, nil
		}
		marker := byte(0xFF)
		for marker == 0xFF {
			if _, err := io.ReadFull(f, b[:]); err != nil {
				if errors.Is(err, io.EOF) {
					return meta, nil
				}
				return meta, err
			}
			marker = b[0]
		}
		if marker == 0xDA || marker == 0xD9 {
			return meta, nil
		}
		// Standalone markers without a length field (TEM, RST0..RST7, SOI).
		if marker == 0x01 || (marker >= 0xD0 && marker <= 0xD8) {
			continue
		}
		if _, err := io.ReadFull(f, lenBuf[:]); err != nil {
			if errors.Is(err, io.EOF) || errors.Is(err, io.ErrUnexpectedEOF) {
				return meta, nil
			}
			return meta, err
		}
		segLen := int(binary.BigEndian.Uint16(lenBuf[:]))
		if segLen < 2 {
			return meta, nil
		}
		payloadLen := segLen - 2

		if marker == 0xE1 && !exifFound && payloadLen >= 6 {
			payload := make([]byte, payloadLen)
			if _, err := io.ReadFull(f, payload); err != nil {
				if errors.Is(err, io.EOF) || errors.Is(err, io.ErrUnexpectedEOF) {
					return meta, nil
				}
				return meta, err
			}
			if bytes.HasPrefix(payload, []byte("Exif\x00\x00")) {
				parsed := parseTIFFBytes(payload[6:])
				w, h := meta.Width, meta.Height
				meta = parsed
				if meta.Width == 0 {
					meta.Width = w
				}
				if meta.Height == 0 {
					meta.Height = h
				}
				exifFound = true
			}
			continue
		}

		if (marker == 0xC0 || marker == 0xC1 || marker == 0xC2) && !sofFound && payloadLen >= 5 {
			sof := make([]byte, 5)
			if _, err := io.ReadFull(f, sof); err != nil {
				if errors.Is(err, io.EOF) || errors.Is(err, io.ErrUnexpectedEOF) {
					return meta, nil
				}
				return meta, err
			}
			if meta.Height == 0 {
				meta.Height = int(binary.BigEndian.Uint16(sof[1:3]))
			}
			if meta.Width == 0 {
				meta.Width = int(binary.BigEndian.Uint16(sof[3:5]))
			}
			sofFound = true
			if rest := int64(payloadLen - 5); rest > 0 {
				if _, err := f.Seek(rest, io.SeekCurrent); err != nil {
					return meta, err
				}
			}
			continue
		}

		if _, err := f.Seek(int64(payloadLen), io.SeekCurrent); err != nil {
			return meta, err
		}
	}
}

// ReadTIFFExif reads IFD0 and ExifIFD from TIFF/DNG-family files without loading the whole file.
func ReadTIFFExif(path string) (meta ExifMeta, err error) {
	meta = ExifMeta{Orientation: 1}
	f, err := os.Open(path)
	if err != nil {
		return meta, err
	}
	defer func() {
		if cerr := f.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()
	fi, err := f.Stat()
	if err != nil {
		return meta, err
	}
	parseTIFFSeeker(f, fi.Size(), &meta)
	return meta, nil
}

func parseTIFFBytes(data []byte) ExifMeta {
	meta := ExifMeta{Orientation: 1}
	parseTIFFSeeker(bytes.NewReader(data), int64(len(data)), &meta)
	return meta
}

func parseTIFFSeeker(rs io.ReadSeeker, size int64, meta *ExifMeta) {
	if size < 8 {
		return
	}
	var hdr [8]byte
	if _, err := rs.Seek(0, io.SeekStart); err != nil {
		return
	}
	if _, err := io.ReadFull(rs, hdr[:]); err != nil {
		return
	}
	var bo binary.ByteOrder
	switch {
	case hdr[0] == 'I' && hdr[1] == 'I':
		bo = binary.LittleEndian
	case hdr[0] == 'M' && hdr[1] == 'M':
		bo = binary.BigEndian
	default:
		return
	}
	if bo.Uint16(hdr[2:4]) != 42 {
		return
	}
	ifdOff := int64(bo.Uint32(hdr[4:8]))
	dateFallback := ""
	walkTIFFIFD(rs, size, bo, ifdOff, 0, meta, &dateFallback)
	if meta.DateOriginal == "" && dateFallback != "" {
		meta.DateOriginal = dateFallback
	}
}

func walkTIFFIFD(rs io.ReadSeeker, size int64, bo binary.ByteOrder, off int64, depth int, meta *ExifMeta, dateFallback *string) {
	if depth > 2 || off < 0 || off+2 > size {
		return
	}
	if _, err := rs.Seek(off, io.SeekStart); err != nil {
		return
	}
	var countBuf [2]byte
	if _, err := io.ReadFull(rs, countBuf[:]); err != nil {
		return
	}
	n := int(bo.Uint16(countBuf[:]))
	if n <= 0 || off+2+int64(n)*12 > size {
		return
	}
	entries := make([]byte, n*12)
	if _, err := io.ReadFull(rs, entries); err != nil {
		return
	}

	readASCII := func(ent []byte, entPos int64) string {
		cnt := int(bo.Uint32(ent[4:8]))
		if cnt <= 0 || cnt > 4096 {
			return ""
		}
		if cnt <= 4 {
			return strings.TrimRight(string(ent[8:8+cnt]), "\x00 ")
		}
		voff := int64(bo.Uint32(ent[8:12]))
		if voff < 0 || voff+int64(cnt) > size {
			return ""
		}
		if _, err := rs.Seek(voff, io.SeekStart); err != nil {
			return ""
		}
		buf := make([]byte, cnt)
		if _, err := io.ReadFull(rs, buf); err != nil {
			return ""
		}
		return strings.TrimRight(string(buf), "\x00 ")
	}
	readUint := func(ent []byte) int {
		if bo.Uint16(ent[2:4]) == 3 {
			return int(bo.Uint16(ent[8:10]))
		}
		return int(bo.Uint32(ent[8:12]))
	}

	var exifPtr int64
	for i := 0; i < n; i++ {
		ent := entries[i*12 : (i+1)*12]
		tag := bo.Uint16(ent[0:2])
		typ := bo.Uint16(ent[2:4])
		cnt := int(bo.Uint32(ent[4:8]))
		switch tag {
		case 0x0100: // ImageWidth
			if meta.Width == 0 {
				meta.Width = readUint(ent)
			}
		case 0x0101: // ImageLength
			if meta.Height == 0 {
				meta.Height = readUint(ent)
			}
		case 0x010F: // Make
			if typ == 2 && meta.Make == "" {
				meta.Make = readASCII(ent, off+2+int64(i*12))
			}
		case 0x0110: // Model
			if typ == 2 && meta.Model == "" {
				meta.Model = readASCII(ent, off+2+int64(i*12))
			}
		case 0x0112: // Orientation
			if ori := int(bo.Uint16(ent[8:10])); ori >= 1 && ori <= 8 {
				meta.Orientation = ori
			}
		case 0x0132: // DateTime (fallback only when DateTimeOriginal is absent)
			if typ == 2 && *dateFallback == "" {
				*dateFallback = readASCII(ent, off+2+int64(i*12))
			}
		case 0x014A: // SubIFD (often embedded preview in DNG)
			if cnt > 0 {
				if voff := int64(bo.Uint32(ent[8:12])); voff > 0 && voff < size {
					meta.HasPreview = true
				}
			}
		case 0x0201: // JPEGInterchangeFormat
			if cnt > 0 && bo.Uint32(ent[8:12]) > 0 {
				meta.HasPreview = true
			}
		case 0x9003: // DateTimeOriginal
			if typ == 2 && meta.DateOriginal == "" {
				meta.DateOriginal = readASCII(ent, off+2+int64(i*12))
			}
		case 0xA420: // ImageUniqueID
			if typ == 2 && meta.ImageUniqueID == "" {
				meta.ImageUniqueID = readASCII(ent, off+2+int64(i*12))
			}
		case 0x8769: // ExifIFDPointer
			exifPtr = int64(bo.Uint32(ent[8:12]))
		}
	}
	if exifPtr > 0 && exifPtr < size {
		walkTIFFIFD(rs, size, bo, exifPtr, depth+1, meta, dateFallback)
	}
}

// ReadXMP parses an XMP sidecar using resolved XML namespace URIs (read-only).
func ReadXMP(path, relPath string) (info *XmpSidecar, err error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer func() {
		if cerr := f.Close(); cerr != nil && err == nil {
			err = cerr
		}
	}()

	out := &XmpSidecar{RelPath: filepath.ToSlash(relPath)}
	foreignSeen := make(map[string]struct{})
	addForeign := func(ns, local string) {
		var tag string
		switch ns {
		case nsCRS:
			tag = "crs:" + local
		case nsDarktable:
			tag = "darktable:" + local
		default:
			return
		}
		if _, ok := foreignSeen[tag]; !ok {
			foreignSeen[tag] = struct{}{}
			out.ForeignTags = append(out.ForeignTags, tag)
		}
		out.IsForeign = true
	}
	checkArchivistaNS := func(ns string) {
		if strings.Contains(strings.ToLower(ns), "archivista") {
			out.IsArchivistaOwn = true
		}
	}

	dec := xml.NewDecoder(f)
	var stack []xml.Name
	inTag := func(ns, local string) bool {
		for _, n := range stack {
			if n.Space == ns && n.Local == local {
				return true
			}
		}
		return false
	}

	for {
		tok, derr := dec.Token()
		if errors.Is(derr, io.EOF) {
			break
		}
		if derr != nil {
			return nil, derr
		}
		switch t := tok.(type) {
		case xml.StartElement:
			checkArchivistaNS(t.Name.Space)
			if t.Name.Space == nsCRS || t.Name.Space == nsDarktable {
				addForeign(t.Name.Space, t.Name.Local)
			}
			for _, attr := range t.Attr {
				if attr.Name.Local == "xmlns" || attr.Name.Space == "xmlns" {
					checkArchivistaNS(attr.Value)
					continue
				}
				checkArchivistaNS(attr.Name.Space)
				switch attr.Name.Space {
				case nsXMP:
					switch attr.Name.Local {
					case "CreatorTool":
						out.CreatorTool = strings.TrimSpace(attr.Value)
					case "Rating":
						out.Rating = strings.TrimSpace(attr.Value)
					case "Label":
						out.Label = strings.TrimSpace(attr.Value)
					}
				case nsCRS, nsDarktable:
					addForeign(attr.Name.Space, attr.Name.Local)
				}
			}
			stack = append(stack, t.Name)
		case xml.EndElement:
			if len(stack) > 0 {
				stack = stack[:len(stack)-1]
			}
		case xml.CharData:
			text := strings.TrimSpace(string(t))
			if text == "" || len(stack) == 0 {
				continue
			}
			cur := stack[len(stack)-1]
			if cur.Space == nsXMP {
				switch cur.Local {
				case "CreatorTool":
					out.CreatorTool = text
				case "Rating":
					out.Rating = text
				case "Label":
					out.Label = text
				}
			}
			if cur.Space == nsRDF && cur.Local == "li" {
				if inTag(nsDC, "subject") {
					out.Subjects = append(out.Subjects, text)
				} else if inTag(nsLightroom, "hierarchicalSubject") {
					out.HierarchicalSubjects = append(out.HierarchicalSubjects, text)
				}
			}
		}
	}

	if out.CreatorTool != "" && !strings.Contains(strings.ToLower(out.CreatorTool), "archivista") {
		out.IsForeign = true
	}
	return out, nil
}

// ExtractFolderClue keeps raw directory names, candidate dates, 4-digit years, and tokens
// strictly separate from verified EXIF fields (D278).
func ExtractFolderClue(relDir string) FolderClue {
	norm := filepath.ToSlash(relDir)
	if norm == "." {
		norm = ""
	}
	clue := FolderClue{RawRelDir: norm}
	if norm == "" {
		return clue
	}

	dateSeen := make(map[string]struct{})
	yearSeen := make(map[int]struct{})
	tokSeen := make(map[string]struct{})
	addDate := func(d string, y int) {
		if _, ok := dateSeen[d]; !ok {
			dateSeen[d] = struct{}{}
			clue.Dates = append(clue.Dates, d)
		}
		if y >= 1900 && y <= 2099 {
			if _, ok := yearSeen[y]; !ok {
				yearSeen[y] = struct{}{}
				clue.Years = append(clue.Years, y)
			}
		}
	}
	splitFn := func(r rune) bool {
		return !unicode.IsLetter(r) && !unicode.IsDigit(r)
	}
	for _, seg := range strings.Split(norm, "/") {
		fullPrefixes := make(map[string]struct{})
		for _, m := range folderDateFullRe.FindAllStringSubmatch(seg, -1) {
			y, err := strconv.Atoi(m[1])
			if err != nil {
				continue
			}
			full := m[1] + "-" + m[2] + "-" + m[3]
			fullPrefixes[m[1]+"-"+m[2]] = struct{}{}
			addDate(full, y)
		}
		for _, m := range folderDateMonthRe.FindAllStringSubmatch(seg, -1) {
			ym := m[1] + "-" + m[2]
			if _, covered := fullPrefixes[ym]; covered {
				continue
			}
			y, err := strconv.Atoi(m[1])
			if err != nil {
				continue
			}
			addDate(ym, y)
		}
		for _, tok := range strings.FieldsFunc(seg, splitFn) {
			if len(tok) == 4 {
				if y, err := strconv.Atoi(tok); err == nil && y >= 1900 && y <= 2099 {
					if _, ok := yearSeen[y]; !ok {
						yearSeen[y] = struct{}{}
						clue.Years = append(clue.Years, y)
					}
					continue
				}
			}
			if len([]rune(tok)) >= 2 {
				if _, ok := tokSeen[tok]; !ok {
					tokSeen[tok] = struct{}{}
					clue.Tokens = append(clue.Tokens, tok)
				}
			}
		}
	}
	clue.HasDateClue = len(clue.Years) > 0 || len(clue.Dates) > 0
	return clue
}
