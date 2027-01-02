package core

import (
	"fmt"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"unicode"
)

// SearchCriterion represents a single filter or orienting hint (D213).
type SearchCriterion struct {
	ID    string `json:"id"`
	Field string `json:"field"` // "text" | "year" | "camera" | "origin" | "tag" | "uncertain_year"
	Value string `json:"value"`
	Mode  string `json:"mode"` // "strict" | "hint"
}

// SearchResult ranks a matching photograph and highlights hints or uncertain clues (D235).
type SearchResult struct {
	ShotID           int64    `json:"shot_id"`
	VersionID        int64    `json:"version_id"`
	ContentSHA256    string   `json:"content_sha256"`
	Score            int      `json:"score"`
	MatchedHints     []string `json:"matched_hints"`
	MatchedUncertain bool     `json:"matched_uncertain"`
}

// BlockingCriterion explains why a strict query returned 0 results (D244).
type BlockingCriterion struct {
	CriterionID    string `json:"criterion_id"`
	Field          string `json:"field"`
	Value          string `json:"value"`
	CountIfRelaxed int    `json:"count_if_relaxed"`
}

// SearchResponse returns matching results or explanatory blocking criteria when empty (D244).
type SearchResponse struct {
	Results          []SearchResult      `json:"results"`
	TotalCatalog     int                 `json:"total_catalog"`
	Criteria         []SearchCriterion   `json:"criteria"`
	BlockingCriteria []BlockingCriterion `json:"blocking_criteria"`
}

// UnmatchedTerm suggests existing catalog tokens without modifying the dictionary (D212).
type UnmatchedTerm struct {
	Term        string   `json:"term"`
	Suggestions []string `json:"suggestions"`
}

// QueryTranslation presents a natural-language query translated into confirmable criteria (D211).
type QueryTranslation struct {
	Phrase           string            `json:"phrase"`
	ProposedCriteria []SearchCriterion `json:"proposed_criteria"`
	UnmatchedTerms   []UnmatchedTerm   `json:"unmatched_terms"`
}

var (
	queryYearRe = regexp.MustCompile(`\b((?:19|20)\d{2})\b`)
	stopWords   = map[string]struct{}{
		"il": {}, "lo": {}, "la": {}, "le": {}, "gli": {}, "un": {}, "una": {}, "uno": {},
		"di": {}, "del": {}, "della": {}, "delle": {}, "dei": {}, "degli": {}, "in": {}, "nel": {},
		"nella": {}, "con": {}, "per": {}, "tra": {}, "fra": {}, "su": {}, "sul": {}, "sulla": {},
		"foto": {}, "fotografie": {}, "scatti": {}, "immagini": {}, "cerca": {}, "trova": {},
		"che": {}, "sono": {}, "forse": {}, "circa": {}, "o": {}, "e": {}, "da": {}, "al": {}, "alla": {},
	}
)

func foldLower(s string) string {
	var b strings.Builder
	b.Grow(len(s))
	for _, r := range strings.ToLower(s) {
		switch r {
		case 'à', 'á', 'â', 'ã', 'ä':
			b.WriteByte('a')
		case 'è', 'é', 'ê', 'ë':
			b.WriteByte('e')
		case 'ì', 'í', 'î', 'ï':
			b.WriteByte('i')
		case 'ò', 'ó', 'ô', 'õ', 'ö':
			b.WriteByte('o')
		case 'ù', 'ú', 'û', 'ü':
			b.WriteByte('u')
		default:
			b.WriteRune(r)
		}
	}
	return b.String()
}

func splitQueryWords(s string) []string {
	return strings.FieldsFunc(s, func(r rune) bool {
		return !unicode.IsLetter(r) && !unicode.IsDigit(r)
	})
}

func matchesCriterion(p ExplorePhotoRow, c SearchCriterion) (matched bool, uncertain bool) {
	val := foldLower(strings.TrimSpace(c.Value))
	if val == "" {
		return true, false
	}
	switch c.Field {
	case "year":
		yr, err := strconv.Atoi(val)
		if err != nil {
			return false, false
		}
		if strings.HasPrefix(p.CaptureDateExif, val) {
			return true, false
		}
		for _, fy := range p.FolderYears {
			if fy == yr {
				return true, true
			}
		}
		for _, n := range p.Notes {
			if strings.Contains(foldLower(n.Value), val) {
				return true, n.Certainty == "uncertain"
			}
		}
		return false, false
	case "uncertain_year":
		yr, err := strconv.Atoi(val)
		if err != nil {
			return false, false
		}
		for _, fy := range p.FolderYears {
			if fy == yr {
				return true, true
			}
		}
		for _, n := range p.Notes {
			if n.Certainty == "uncertain" && strings.Contains(foldLower(n.Value), val) {
				return true, true
			}
		}
		return false, false
	case "camera":
		return strings.Contains(foldLower(p.CameraModel), val), false
	case "origin":
		return strings.Contains(foldLower(p.OriginLabel), val) || strings.Contains(foldLower(p.OriginKind), val), false
	case "tag":
		for _, t := range p.XmpSubjects {
			if strings.Contains(foldLower(t), val) {
				return true, false
			}
		}
		for _, t := range p.FolderTokens {
			if strings.Contains(foldLower(t), val) {
				return true, true
			}
		}
		return false, false
	default: // "text"
		haystacks := []string{p.FileName, p.OriginLabel, p.CameraModel, p.FolderRelDir}
		for _, h := range haystacks {
			if strings.Contains(foldLower(h), val) {
				return true, false
			}
		}
		for _, t := range p.XmpSubjects {
			if strings.Contains(foldLower(t), val) {
				return true, false
			}
		}
		for _, t := range p.FolderTokens {
			if strings.Contains(foldLower(t), val) {
				return true, true
			}
		}
		for _, n := range p.Notes {
			if strings.Contains(foldLower(n.Value), val) {
				return true, n.Certainty == "uncertain"
			}
		}
		return false, false
	}
}

func runSearchInMemory(photos []ExplorePhotoRow, criteria []SearchCriterion) []SearchResult {
	var results []SearchResult
	for _, p := range photos {
		ok := true
		score := 0
		var hints []string
		anyUncertain := false
		for _, c := range criteria {
			matched, uncertain := matchesCriterion(p, c)
			if c.Mode != "hint" {
				if !matched {
					ok = false
					break
				}
				score += 10
				if uncertain {
					anyUncertain = true
				}
			} else if matched {
				score += 4
				hints = append(hints, fmt.Sprintf("%s:%s", c.Field, c.Value))
				if uncertain {
					anyUncertain = true
				}
			}
		}
		if !ok {
			continue
		}
		if hints == nil {
			hints = []string{}
		}
		results = append(results, SearchResult{
			ShotID:           p.ShotID,
			VersionID:        p.VersionID,
			ContentSHA256:    p.ContentSHA256,
			Score:            score,
			MatchedHints:     hints,
			MatchedUncertain: anyUncertain,
		})
	}
	sort.Slice(results, func(i, j int) bool {
		if results[i].Score != results[j].Score {
			return results[i].Score > results[j].Score
		}
		return results[i].ShotID < results[j].ShotID
	})
	if results == nil {
		return []SearchResult{}
	}
	return results
}

// SearchCatalog evaluates strict criteria and orienting hints, explaining 0 results (D213, D235, D244).
func SearchCatalog(store *Store, criteria []SearchCriterion) (*SearchResponse, error) {
	photos, err := store.ListExplorePhotos()
	if err != nil {
		return nil, err
	}
	norm := make([]SearchCriterion, len(criteria))
	for i, c := range criteria {
		if c.ID == "" {
			c.ID = fmt.Sprintf("c%d", i+1)
		}
		if c.Mode != "hint" {
			c.Mode = "strict"
		}
		norm[i] = c
	}

	results := runSearchInMemory(photos, norm)
	var blockers []BlockingCriterion
	if len(results) == 0 {
		for i, c := range norm {
			if c.Mode != "strict" {
				continue
			}
			relaxed := make([]SearchCriterion, len(norm))
			copy(relaxed, norm)
			relaxed[i].Mode = "hint"
			alt := runSearchInMemory(photos, relaxed)
			if len(alt) > 0 {
				blockers = append(blockers, BlockingCriterion{
					CriterionID:    c.ID,
					Field:          c.Field,
					Value:          c.Value,
					CountIfRelaxed: len(alt),
				})
			}
		}
		// If relaxing a single criterion still yields 0, count each criterion's standalone match count.
		if len(blockers) == 0 {
			for _, c := range norm {
				if c.Mode != "strict" {
					continue
				}
				single := runSearchInMemory(photos, []SearchCriterion{c})
				if len(single) == 0 {
					blockers = append(blockers, BlockingCriterion{
						CriterionID:    c.ID,
						Field:          c.Field,
						Value:          c.Value,
						CountIfRelaxed: len(photos),
					})
				}
			}
		}
		sort.Slice(blockers, func(i, j int) bool {
			if blockers[i].CountIfRelaxed != blockers[j].CountIfRelaxed {
				return blockers[i].CountIfRelaxed > blockers[j].CountIfRelaxed
			}
			return blockers[i].CriterionID < blockers[j].CriterionID
		})
	}
	if blockers == nil {
		blockers = []BlockingCriterion{}
	}
	return &SearchResponse{
		Results:          results,
		TotalCatalog:     len(photos),
		Criteria:         norm,
		BlockingCriteria: blockers,
	}, nil
}

// TranslateNaturalQuery parses a natural phrase into confirmable strict criteria and unmatched terms (D211, D212).
func TranslateNaturalQuery(store *Store, phrase string) (*QueryTranslation, error) {
	photos, err := store.ListExplorePhotos()
	if err != nil {
		return nil, err
	}
	vocab := make(map[string]string) // folded -> display
	cameras := make(map[string]string)
	origins := make(map[string]string)
	tags := make(map[string]string)

	for _, p := range photos {
		if p.CameraModel != "" {
			cameras[foldLower(p.CameraModel)] = p.CameraModel
		}
		if p.OriginLabel != "" {
			origins[foldLower(p.OriginLabel)] = p.OriginLabel
		}
		for _, t := range p.XmpSubjects {
			tags[foldLower(t)] = t
			vocab[foldLower(t)] = t
		}
		for _, t := range p.FolderTokens {
			vocab[foldLower(t)] = t
		}
		for _, n := range p.Notes {
			for _, w := range splitQueryWords(n.Value) {
				if len([]rune(w)) >= 3 {
					vocab[foldLower(w)] = w
				}
			}
		}
	}

	var proposed []SearchCriterion
	var unmatched []UnmatchedTerm
	seen := make(map[string]struct{})
	nextID := 1
	addCrit := func(field, value string) {
		key := field + "|" + foldLower(value)
		if _, ok := seen[key]; ok {
			return
		}
		seen[key] = struct{}{}
		proposed = append(proposed, SearchCriterion{
			ID:    fmt.Sprintf("c%d", nextID),
			Field: field,
			Value: value,
			Mode:  "strict",
		})
		nextID++
	}

	yearTokens := make(map[string]struct{})
	for _, m := range queryYearRe.FindAllStringSubmatch(phrase, -1) {
		yearTokens[m[1]] = struct{}{}
		addCrit("year", m[1])
	}

	for _, w := range splitQueryWords(phrase) {
		fw := foldLower(w)
		if len([]rune(fw)) < 2 {
			continue
		}
		if _, isYear := yearTokens[fw]; isYear {
			continue
		}
		if _, isStop := stopWords[fw]; isStop {
			continue
		}
		switch {
		case matchSubstringMap(cameras, fw) != "":
			addCrit("camera", w)
		case matchSubstringMap(origins, fw) != "":
			addCrit("origin", w)
		case matchSubstringMap(tags, fw) != "":
			addCrit("tag", matchSubstringMap(tags, fw))
		case matchSubstringMap(vocab, fw) != "":
			addCrit("text", w)
		default:
			unmatched = append(unmatched, UnmatchedTerm{
				Term:        w,
				Suggestions: suggestClosest(vocab, fw, 3),
			})
		}
	}

	if proposed == nil {
		proposed = []SearchCriterion{}
	}
	if unmatched == nil {
		unmatched = []UnmatchedTerm{}
	}
	return &QueryTranslation{
		Phrase:           phrase,
		ProposedCriteria: proposed,
		UnmatchedTerms:   unmatched,
	}, nil
}

func matchSubstringMap(m map[string]string, foldedQuery string) string {
	for k, v := range m {
		if k == foldedQuery {
			return v
		}
	}
	for k, v := range m {
		if strings.Contains(k, foldedQuery) || (len(foldedQuery) >= 4 && strings.Contains(foldedQuery, k)) {
			return v
		}
	}
	return ""
}

func suggestClosest(vocab map[string]string, term string, limit int) []string {
	type cand struct {
		val  string
		dist int
	}
	var cands []cand
	prefix := term
	if len([]rune(prefix)) > 3 {
		prefix = string([]rune(prefix)[:3])
	}
	for k, v := range vocab {
		d := levenshtein(term, k)
		if d <= 2 || strings.HasPrefix(k, prefix) {
			cands = append(cands, cand{val: v, dist: d})
		}
	}
	sort.Slice(cands, func(i, j int) bool {
		if cands[i].dist != cands[j].dist {
			return cands[i].dist < cands[j].dist
		}
		return cands[i].val < cands[j].val
	})
	out := make([]string, 0, min(limit, len(cands)))
	seen := make(map[string]struct{})
	for _, c := range cands {
		if _, ok := seen[c.val]; ok {
			continue
		}
		seen[c.val] = struct{}{}
		out = append(out, c.val)
		if len(out) >= limit {
			break
		}
	}
	return out
}

func levenshtein(a, b string) int {
	ra := []rune(a)
	rb := []rune(b)
	if len(ra) == 0 {
		return len(rb)
	}
	if len(rb) == 0 {
		return len(ra)
	}
	prev := make([]int, len(rb)+1)
	for j := range prev {
		prev[j] = j
	}
	for i := 1; i <= len(ra); i++ {
		cur := make([]int, len(rb)+1)
		cur[0] = i
		for j := 1; j <= len(rb); j++ {
			cost := 1
			if ra[i-1] == rb[j-1] {
				cost = 0
			}
			cur[j] = min(cur[j-1]+1, min(prev[j]+1, prev[j-1]+cost))
		}
		prev = cur
	}
	return prev[len(rb)]
}
