package config

import (
	"fmt"
	"slices"
)

// Bilingual is a text in Japanese and in English.
type Bilingual struct {
	JA string `yaml:"ja" json:"ja"`
	EN string `yaml:"en" json:"en"`
}

// ShinkansenTrain is one train of the Shinkansen display ("shinkansen" source):
// what its top row and its stop list say.
type ShinkansenTrain struct {
	Name        Bilingual   `yaml:"name" json:"name"`     // the service: のぞみ / NOZOMI
	Number      string      `yaml:"number" json:"number"` // without 号
	Car         string      `yaml:"car" json:"car"`
	Seat        string      `yaml:"seat" json:"seat"` // "reserved", "non_reserved" or "green"
	Destination Bilingual   `yaml:"destination" json:"destination"`
	Stops       []Bilingual `yaml:"stops" json:"stops"` // in order, not counting the starting station
}

// ShinkansenConfig is what the Shinkansen display shows. The source's target
// ("nozomi", "hikari" or "kodama") picks the train.
type ShinkansenConfig struct {
	Nozomi ShinkansenTrain `yaml:"nozomi" json:"nozomi"`
	Hikari ShinkansenTrain `yaml:"hikari" json:"hikari"`
	Kodama ShinkansenTrain `yaml:"kodama" json:"kodama"`
	// HoldSec is how long a stop list that fits stays, and BpmSec the BPM.
	HoldSec float64 `yaml:"hold_sec" json:"hold_sec"`
	BpmSec  float64 `yaml:"bpm_sec" json:"bpm_sec"`
	// ScrollPxPerSec is the speed of a stop list that does not fit.
	ScrollPxPerSec float64 `yaml:"scroll_px_per_sec" json:"scroll_px_per_sec"`
	// Colors are `#rrggbb`; empty uses the default.
	CarColor         string `yaml:"car_color" json:"car_color"`
	ReservedColor    string `yaml:"reserved_color" json:"reserved_color"`
	NonReservedColor string `yaml:"non_reserved_color" json:"non_reserved_color"`
	GreenColor       string `yaml:"green_color" json:"green_color"`
	StopsColor       string `yaml:"stops_color" json:"stops_color"`
	LineColor        string `yaml:"line_color" json:"line_color"`
	// FontPath is a Japanese font file; empty looks for a system Noto Sans CJK Regular.
	FontPath string `yaml:"font_path" json:"font_path"`
}

func stops(pairs ...string) []Bilingual {
	out := make([]Bilingual, 0, len(pairs)/2)
	for i := 0; i+1 < len(pairs); i += 2 {
		out = append(out, Bilingual{pairs[i], pairs[i+1]})
	}
	return out
}

func shinkansenTrain(ja, en, number string, list []Bilingual) ShinkansenTrain {
	return ShinkansenTrain{
		Name:        Bilingual{ja, en},
		Number:      number,
		Car:         "7",
		Seat:        "reserved",
		Destination: Bilingual{"新大阪", "Shin-Osaka"},
		Stops:       list,
	}
}

// DefaultShinkansen is the configuration a missing or empty file gets. The
// train numbers are examples inside the blocks the Tokaido Shinkansen uses,
// and the stops are one pattern of each service from Tokyo to Shin-Osaka.
func DefaultShinkansen() ShinkansenConfig {
	return ShinkansenConfig{
		Nozomi: shinkansenTrain("のぞみ", "NOZOMI", "233", stops(
			"品川", "Shinagawa", "新横浜", "Shin-Yokohama", "名古屋", "Nagoya", "京都", "Kyoto", "新大阪", "Shin-Osaka")),
		Hikari: shinkansenTrain("ひかり", "HIKARI", "633", stops(
			"品川", "Shinagawa", "新横浜", "Shin-Yokohama", "豊橋", "Toyohashi", "名古屋", "Nagoya",
			"岐阜羽島", "Gifu-Hashima", "米原", "Maibara", "京都", "Kyoto", "新大阪", "Shin-Osaka")),
		Kodama: shinkansenTrain("こだま", "KODAMA", "813", stops(
			"品川", "Shinagawa", "新横浜", "Shin-Yokohama", "小田原", "Odawara", "熱海", "Atami", "三島", "Mishima",
			"新富士", "Shin-Fuji", "静岡", "Shizuoka", "掛川", "Kakegawa", "浜松", "Hamamatsu", "豊橋", "Toyohashi",
			"三河安城", "Mikawa-Anjo", "名古屋", "Nagoya", "岐阜羽島", "Gifu-Hashima", "米原", "Maibara",
			"京都", "Kyoto", "新大阪", "Shin-Osaka")),
		HoldSec:          6,
		BpmSec:           5,
		ScrollPxPerSec:   360,
		CarColor:         "#3F6FE0",
		ReservedColor:    "#9BE8B4",
		NonReservedColor: "#FFD65A",
		GreenColor:       "#6FDC78",
		StopsColor:       "#F0594A",
		LineColor:        "#5B8CF0",
	}
}

// Limits on what the web UI may set: the text is drawn into bitmaps sized by it.
const (
	maxShinkansenText  = 32
	maxShinkansenStops = 40
)

func (t *ShinkansenTrain) validate(name string) error {
	if n := len([]rune(t.Car)); n > 8 {
		return fmt.Errorf("%s: car is too long (%d characters, at most 8)", name, n)
	}
	if n := len([]rune(t.Number)); n > 8 {
		return fmt.Errorf("%s: number is too long (%d characters, at most 8)", name, n)
	}
	if !slices.Contains([]string{"reserved", "non_reserved", "green"}, t.Seat) {
		return fmt.Errorf("%s: seat must be reserved, non_reserved or green", name)
	}
	if len(t.Stops) > maxShinkansenStops {
		return fmt.Errorf("%s: too many stops (%d, at most %d)", name, len(t.Stops), maxShinkansenStops)
	}
	texts := []string{t.Name.JA, t.Name.EN, t.Destination.JA, t.Destination.EN}
	for _, s := range t.Stops {
		texts = append(texts, s.JA, s.EN)
	}
	for _, v := range texts {
		if n := len([]rune(v)); n > maxShinkansenText {
			return fmt.Errorf("%s: %q is too long (%d characters, at most %d)", name, v, n, maxShinkansenText)
		}
	}
	return nil
}

// Validate checks what a client sends.
func (c *ShinkansenConfig) Validate() error {
	for name, t := range map[string]*ShinkansenTrain{"nozomi": &c.Nozomi, "hikari": &c.Hikari, "kodama": &c.Kodama} {
		if err := t.validate(name); err != nil {
			return err
		}
	}
	for name, v := range map[string]float64{"hold_sec": c.HoldSec, "bpm_sec": c.BpmSec} {
		if v < 1 || v > 60 {
			return fmt.Errorf("%s must be between 1 and 60", name)
		}
	}
	if c.ScrollPxPerSec < 30 || c.ScrollPxPerSec > 3000 {
		return fmt.Errorf("scroll_px_per_sec must be between 30 and 3000")
	}
	for name, v := range map[string]string{
		"car_color": c.CarColor, "reserved_color": c.ReservedColor, "non_reserved_color": c.NonReservedColor,
		"green_color": c.GreenColor, "stops_color": c.StopsColor, "line_color": c.LineColor,
	} {
		if v != "" && !hexColor.MatchString(v) {
			return fmt.Errorf("%s must be a color like #3f6fe0", name)
		}
	}
	return nil
}

// clone copies the stop lists, which a snapshot must not share. A list is
// never nil, so that it is sent as [] and not null.
func (c ShinkansenConfig) clone() ShinkansenConfig {
	c.Nozomi.Stops = append([]Bilingual{}, c.Nozomi.Stops...)
	c.Hikari.Stops = append([]Bilingual{}, c.Hikari.Stops...)
	c.Kodama.Stops = append([]Bilingual{}, c.Kodama.Stops...)
	return c
}

// UpdateShinkansen replaces the trains and timing of the Shinkansen display.
// The font is not set from the web UI and is kept.
func (c *Config) UpdateShinkansen(s ShinkansenConfig) error {
	if err := s.Validate(); err != nil {
		return err
	}
	c.mu.Lock()
	s.FontPath = c.Shinkansen.FontPath
	c.Shinkansen = s.clone()
	c.mu.Unlock()
	return c.Save()
}
