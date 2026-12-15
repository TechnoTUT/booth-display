package config

import (
	"fmt"
	"regexp"
)

// JR313Station is one stop of the trip shown by the 313 series display.
type JR313Station struct {
	JA   string `yaml:"ja" json:"ja"`
	EN   string `yaml:"en" json:"en"`
	Code string `yaml:"code" json:"code"` // the station number, "CA42"; may be empty
}

// JR313Config is what the 313 series display ("jr313" source) shows: the
// one-line LED above the doors of a JR Central 313 series train, announcing a
// trip along a route.
type JR313Config struct {
	Kind       Bilingual `yaml:"kind" json:"kind"`               // 普通列車 / local train
	StoppingEN string    `yaml:"stopping_en" json:"stopping_en"` // "stopping at all stations", "with limited stops"
	// Route is the stops in the order of the trip: the first is where the train
	// starts and the last is the destination.
	Route []JR313Station `yaml:"route" json:"route"`
	// Position is the index in Route of the station the display starts at.
	Position int `yaml:"position" json:"position"`
	// Advance goes on to the next station after each round, and starts again
	// at the end of the route.
	Advance     bool `yaml:"advance" json:"advance"`
	ShowNumbers bool `yaml:"show_numbers" json:"show_numbers"`
	// StoppedSec, NextSec and BpmSec are how long the station name, the next
	// station and the BPM stay.
	StoppedSec float64 `yaml:"stopped_sec" json:"stopped_sec"`
	NextSec    float64 `yaml:"next_sec" json:"next_sec"`
	BpmSec     float64 `yaml:"bpm_sec" json:"bpm_sec"`
	// ScrollColsPerSec is the speed of the scrolling text in dot columns.
	ScrollColsPerSec float64 `yaml:"scroll_cols_per_sec" json:"scroll_cols_per_sec"`
	Color            string  `yaml:"color" json:"color"`
	// Layout is "one": a single long display over all the displays, or "each":
	// one display on each of the three, with the same text.
	Layout string `yaml:"layout" json:"layout"`
	// FontPath is a Japanese font file; empty looks for a system Noto Sans CJK Regular.
	FontPath string `yaml:"font_path" json:"font_path"`
}

// DefaultJR313 is what a missing or empty file gets: a local train from
// Hamamatsu to Toyohashi, with the station numbers of JR Central's map.
func DefaultJR313() JR313Config {
	st := func(ja, en, code string) JR313Station { return JR313Station{ja, en, code} }
	return JR313Config{
		Kind:       Bilingual{"普通列車", "local train"},
		StoppingEN: "stopping at all stations",
		Route: []JR313Station{
			st("浜松", "Hamamatsu", "CA34"), st("高塚", "Takatsuka", "CA35"), st("舞阪", "Maisaka", "CA36"),
			st("弁天島", "Bentenjima", "CA37"), st("新居町", "Araimachi", "CA38"), st("鷲津", "Washizu", "CA39"),
			st("新所原", "Shinjohara", "CA40"), st("二川", "Futagawa", "CA41"), st("豊橋", "Toyohashi", "CA42"),
		},
		Advance:          true,
		ShowNumbers:      true,
		StoppedSec:       4,
		NextSec:          6,
		BpmSec:           5,
		ScrollColsPerSec: 60,
		Color:            "#FF6A1F",
		Layout:           "one",
	}
}

const (
	maxJR313Stops = 100
	maxJR313Text  = 32
)

var stationNumber = regexp.MustCompile(`^([A-Z]{2}[0-9]{2})?$`)

// Validate checks what a client sends.
func (c *JR313Config) Validate() error {
	if len(c.Route) < 2 || len(c.Route) > maxJR313Stops {
		return fmt.Errorf("the route needs between 2 and %d stations, it has %d", maxJR313Stops, len(c.Route))
	}
	if c.Position < 0 || c.Position >= len(c.Route) {
		return fmt.Errorf("position %d is not a station of the route", c.Position)
	}
	for i, s := range c.Route {
		for _, v := range []string{s.JA, s.EN} {
			if v == "" {
				return fmt.Errorf("station %d of the route has no name", i+1)
			}
			if n := len([]rune(v)); n > maxJR313Text {
				return fmt.Errorf("%q is too long (%d characters, at most %d)", v, n, maxJR313Text)
			}
		}
		if !stationNumber.MatchString(s.Code) {
			return fmt.Errorf("station number %q must be two capital letters and two digits, like CA42", s.Code)
		}
	}
	for _, v := range []string{c.Kind.JA, c.Kind.EN, c.StoppingEN} {
		if n := len([]rune(v)); n > 48 {
			return fmt.Errorf("%q is too long (%d characters, at most 48)", v, n)
		}
	}
	for name, v := range map[string]float64{"stopped_sec": c.StoppedSec, "next_sec": c.NextSec, "bpm_sec": c.BpmSec} {
		if v < 1 || v > 60 {
			return fmt.Errorf("%s must be between 1 and 60", name)
		}
	}
	if c.ScrollColsPerSec < 10 || c.ScrollColsPerSec > 300 {
		return fmt.Errorf("scroll_cols_per_sec must be between 10 and 300")
	}
	if !hexColor.MatchString(c.Color) {
		return fmt.Errorf("color must be like #ff6a1f")
	}
	if c.Layout != "one" && c.Layout != "each" {
		return fmt.Errorf("layout must be one or each")
	}
	return nil
}

func (c JR313Config) clone() JR313Config {
	c.Route = append([]JR313Station{}, c.Route...)
	return c
}

// UpdateJR313 replaces what the 313 series display shows. The font is not set
// from the web UI and is kept.
func (c *Config) UpdateJR313(j JR313Config) error {
	if err := j.Validate(); err != nil {
		return err
	}
	c.mu.Lock()
	j.FontPath = c.JR313.FontPath
	c.JR313 = j.clone()
	c.mu.Unlock()
	return c.Save()
}
