package controller_test

import (
	"encoding/json"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"testing"
)

// The line presets of the Web GUI are data files: every station of a line, in
// order, with its reading, its English name and its station number.

type lineStation struct {
	Kanji    string `json:"kanji"`
	Hiragana string `json:"hiragana"`
	English  string `json:"english"`
	Code     string `json:"code"`
	Number   string `json:"number"`
}

type lineRoute struct {
	ID       string        `json:"id"`
	Name     string        `json:"name"`
	Stations []lineStation `json:"stations"`
}

type lineFile struct {
	Source string      `json:"source"`
	Routes []lineRoute `json:"routes"`
}

func loadLines(t *testing.T, name string) lineFile {
	t.Helper()
	data, err := os.ReadFile(filepath.Join("..", "frontend", "src", "data", name))
	if err != nil {
		t.Fatal(err)
	}
	var f lineFile
	if err := json.Unmarshal(data, &f); err != nil {
		t.Fatalf("%s: %v", name, err)
	}
	if f.Source == "" || len(f.Routes) == 0 {
		t.Fatalf("%s: no source or no routes", name)
	}
	return f
}

var englishName = regexp.MustCompile(`^[A-Za-z]+([ ・-][A-Za-z]+)*$`)

// checkRoutes holds for every file: names are complete, a station has a code
// and a number or neither, and no station number is used twice in a route.
func checkRoutes(t *testing.T, f lineFile) {
	t.Helper()
	for _, r := range f.Routes {
		if r.ID == "" || r.Name == "" || len(r.Stations) < 2 {
			t.Errorf("route %+v is incomplete", r.ID)
		}
		used := map[string]string{}
		for _, s := range r.Stations {
			if s.Kanji == "" || s.Hiragana == "" || s.English == "" {
				t.Errorf("%s: %+v lacks a name", r.ID, s)
			}
			for _, v := range []string{s.Kanji, s.Hiragana, s.English} {
				if v != strings.TrimSpace(v) {
					t.Errorf("%s: %q has spaces or a tab around it", r.ID, v)
				}
			}
			if !englishName.MatchString(s.English) {
				t.Errorf("%s: English name %q has characters a sign cannot show", r.ID, s.English)
			}
			if (s.Code == "") != (s.Number == "") {
				t.Errorf("%s: %s has a code or a number but not both", r.ID, s.Kanji)
			}
			if s.Code == "" {
				continue
			}
			key := s.Code + s.Number
			if other, ok := used[key]; ok {
				t.Errorf("%s: %s is used by %s and %s", r.ID, key, other, s.Kanji)
			}
			used[key] = s.Kanji
		}
	}
}

// checkSequence asserts that the stations of one symbol in a route are numbered
// first..last without gaps, in the order of the route.
func checkSequence(t *testing.T, f lineFile, route, symbol string, first, last int) {
	t.Helper()
	for _, r := range f.Routes {
		if r.ID != route {
			continue
		}
		var got []int
		for _, s := range r.Stations {
			if s.Code == symbol {
				n, err := strconv.Atoi(s.Number)
				if err != nil {
					t.Fatalf("%s: number %q", route, s.Number)
				}
				got = append(got, n)
			}
		}
		if len(got) != last-first+1 {
			t.Errorf("%s %s: %d stations, want %d (%d to %d): %v", route, symbol, len(got), last-first+1, first, last, got)
			return
		}
		for i, n := range got {
			if n != first+i {
				t.Errorf("%s %s: number %d at position %d, want %d: %v", route, symbol, n, i, first+i, got)
				return
			}
		}
		return
	}
	t.Errorf("no route %q", route)
}

func TestMeitetsuLines(t *testing.T) {
	f := loadLines(t, "meitetsu-lines.json")
	checkRoutes(t, f)
	// The routes of the 1200 series in regular service.
	if len(f.Routes) != 5 {
		t.Errorf("%d routes, want the 5 routes of the 1200 series", len(f.Routes))
	}
	checkSequence(t, f, "line01", "NH", 1, 60) // Nagoya Main Line: Toyohashi to Meitetsu Gifu
	checkSequence(t, f, "line07", "TA", 1, 9)  // Tokoname Line: Jingu-mae to Ota-gawa
	checkSequence(t, f, "line09", "KC", 1, 24) // Kowa Line and Chita-shin Line, to Utsumi
	checkSequence(t, f, "line12", "IY", 1, 17) // Inuyama Line: Shin-Unuma is IY 17
	checkSequence(t, f, "line10", "TB", 1, 9)  // Sukaguchi to Saya
	hyphen := regexp.MustCompile(`-[A-Z]`)
	for _, r := range f.Routes {
		for _, s := range r.Stations {
			if s.Code == "" {
				t.Errorf("%s: %s has no station number", r.ID, s.Kanji)
			}
			// Meitetsu's English site writes what follows a hyphen in lower case.
			if hyphen.MatchString(s.English) {
				t.Errorf("%s: %q has a capital after a hyphen", r.ID, s.English)
			}
		}
	}
}

func TestTokaidoShinkansenLines(t *testing.T) {
	f := loadLines(t, "shinkansen-lines.json")
	checkRoutes(t, f)
	if len(f.Routes) != 1 || f.Routes[0].ID != "tokaido" {
		t.Fatalf("routes = %+v", f.Routes)
	}
	st := f.Routes[0].Stations
	if len(st) != 17 || st[0].Kanji != "東京" || st[16].Kanji != "新大阪" {
		t.Errorf("want the 17 stations from Tokyo to Shin-Osaka, got %d: %s to %s", len(st), st[0].Kanji, st[len(st)-1].Kanji)
	}
	data, _ := os.ReadFile(filepath.Join("..", "frontend", "src", "data", "shinkansen-lines.json"))
	var withKm struct {
		Routes []struct {
			Stations []struct {
				Km float64 `json:"km"`
			} `json:"stations"`
		} `json:"routes"`
	}
	if err := json.Unmarshal(data, &withKm); err != nil {
		t.Fatal(err)
	}
	prev := -1.0
	for i, s := range withKm.Routes[0].Stations {
		if s.Km <= prev {
			t.Errorf("station %d is at %.1f km, not past %.1f km", i, s.Km, prev)
		}
		prev = s.Km
	}
	if prev < 552 || prev > 553 {
		t.Errorf("Shin-Osaka is at %.1f km, want 552.6", prev)
	}
}

func TestJRCentralTokaidoLine(t *testing.T) {
	f := loadLines(t, "jrc-lines.json")
	checkRoutes(t, f)
	checkSequence(t, f, "tokaido", "CA", 0, 83) // Atami to Maibara, 84 stations
	st := f.Routes[0].Stations
	if st[0].Kanji != "熱海" || st[34].Kanji != "浜松" || st[42].Kanji != "豊橋" || st[68].Kanji != "名古屋" || st[83].Kanji != "米原" {
		t.Errorf("Atami, Hamamatsu (CA34), Toyohashi (CA42), Nagoya (CA68) and Maibara (CA83) are not where JR Central numbers them")
	}
}
