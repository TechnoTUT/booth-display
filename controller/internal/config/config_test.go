package config

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestTrainDefaultsAndUpdate(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "config.yaml")
	if err := os.WriteFile(path, []byte("train:\n  plmux_url: http://plmux:8080\n  font_path: /f.ttc\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	cfg, err := LoadConfig(path)
	if err != nil {
		t.Fatal(err)
	}
	if got := cfg.Train.Destination.Hiragana; got != "しんうぬま" {
		t.Errorf("default hiragana destination = %q", got)
	}
	if got := cfg.Train.DestinationSuffix.English; got != "" {
		t.Errorf("the English suffix is empty by default, got %q", got)
	}
	if cfg.Train.DestinationPrefix.English != "For" || cfg.Train.ToiletCar != "" || cfg.Train.StationColor != "#C8202A" {
		t.Errorf("defaults = %+v", cfg.Train)
	}
	if cfg.Train.DestinationCode != "IY" || cfg.Train.DestinationNumber != "17" || cfg.Train.DestinationColor != "#07914B" {
		t.Errorf("destination badge = %q %q %q, want IY 17 in green", cfg.Train.DestinationCode, cfg.Train.DestinationNumber, cfg.Train.DestinationColor)
	}
	if cfg.Train.CycleSec != 4 {
		t.Errorf("cycle_sec = %v, want 4", cfg.Train.CycleSec)
	}

	upd := cfg.GetSnapshot().Train
	upd.DestinationCode, upd.DestinationNumber = "", "" // hides the badge
	upd.Station = Localized{"名古屋", "なごや", "Nagoya"}
	upd.DestinationSuffix.English = ""
	upd.PlmuxURL, upd.FontPath = "http://evil", "/evil.ttf" // not settable from the web UI
	if err := cfg.UpdateTrain(upd); err != nil {
		t.Fatal(err)
	}
	got := cfg.GetSnapshot().Train
	if got.Station.English != "Nagoya" || got.PlmuxURL != "http://plmux:8080" || got.FontPath != "/f.ttc" {
		t.Errorf("update = %+v", got)
	}
	if got.DestinationCode != "" || got.DestinationNumber != "" {
		t.Errorf("a cleared destination badge stays cleared: %q %q", got.DestinationCode, got.DestinationNumber)
	}
	reloaded, err := LoadConfig(path)
	if err != nil || reloaded.Train.Station.Kanji != "名古屋" {
		t.Errorf("not saved: %+v, %v", reloaded.Train.Station, err)
	}

	bad := got
	bad.KindColor = "red"
	if cfg.UpdateTrain(bad) == nil {
		t.Error("a color that is not #rrggbb is rejected")
	}
	bad = got
	bad.Ticker = strings.Repeat("x", maxTrainTicker+1)
	if cfg.UpdateTrain(bad) == nil {
		t.Error("a ticker over the limit is rejected")
	}
	bad = got
	bad.CycleSec = 0
	if cfg.UpdateTrain(bad) == nil {
		t.Error("a cycle of 0 seconds is rejected")
	}
}

func TestShinkansenDefaultsAndUpdate(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "config.yaml")
	if err := os.WriteFile(path, []byte("shinkansen:\n  font_path: /f.ttc\n  hikari:\n    number: \"635\"\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	cfg, err := LoadConfig(path)
	if err != nil {
		t.Fatal(err)
	}
	s := cfg.GetSnapshot().Shinkansen
	if s.Hikari.Number != "635" || s.Hikari.Name.JA != "ひかり" || len(s.Hikari.Stops) != 8 {
		t.Errorf("a file that sets one field keeps the other defaults: %+v", s.Hikari)
	}
	if got := len(s.Kodama.Stops); got != 16 {
		t.Errorf("kodama stops at every station from Shinagawa: %d stops", got)
	}

	// A snapshot does not share the stop lists with the configuration.
	s.Nozomi.Stops[0].JA = "changed"
	if cfg.GetSnapshot().Shinkansen.Nozomi.Stops[0].JA != "品川" {
		t.Error("the snapshot shares the stops with the configuration")
	}

	upd := cfg.GetSnapshot().Shinkansen
	upd.Nozomi.Seat = "green"
	upd.Nozomi.Stops = append(upd.Nozomi.Stops[:1], Bilingual{"名古屋", "Nagoya"})
	upd.FontPath = "/evil.ttf" // not settable from the web UI
	if err := cfg.UpdateShinkansen(upd); err != nil {
		t.Fatal(err)
	}
	got := cfg.GetSnapshot().Shinkansen
	if got.Nozomi.Seat != "green" || len(got.Nozomi.Stops) != 2 || got.FontPath != "/f.ttc" {
		t.Errorf("update = %+v", got)
	}
	reloaded, err := LoadConfig(path)
	if err != nil || len(reloaded.Shinkansen.Nozomi.Stops) != 2 {
		t.Errorf("not saved: %v", err)
	}

	for name, mutate := range map[string]func(*ShinkansenConfig){
		"seat":     func(c *ShinkansenConfig) { c.Kodama.Seat = "standing" },
		"color":    func(c *ShinkansenConfig) { c.StopsColor = "red" },
		"hold":     func(c *ShinkansenConfig) { c.HoldSec = 0 },
		"speed":    func(c *ShinkansenConfig) { c.ScrollPxPerSec = 5 },
		"long":     func(c *ShinkansenConfig) { c.Hikari.Destination.EN = strings.Repeat("x", 33) },
		"too many": func(c *ShinkansenConfig) { c.Hikari.Stops = make([]Bilingual, maxShinkansenStops+1) },
	} {
		bad := cfg.GetSnapshot().Shinkansen
		mutate(&bad)
		if cfg.UpdateShinkansen(bad) == nil {
			t.Errorf("%s: an invalid update is rejected", name)
		}
	}
}

func TestJR313DefaultsAndUpdate(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "config.yaml")
	if err := os.WriteFile(path, []byte("jr313:\n  font_path: /f.ttc\n  stopped_sec: 2\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	cfg, err := LoadConfig(path)
	if err != nil {
		t.Fatal(err)
	}
	j := cfg.GetSnapshot().JR313
	if j.StoppedSec != 2 || len(j.Route) != 9 || !j.Advance || !j.ShowNumbers || j.Color != "#FF6A1F" || j.Layout != "one" {
		t.Errorf("a file that sets one field keeps the defaults: %+v", j)
	}

	// The snapshot does not share the route with the configuration.
	j.Route[0].JA = "changed"
	if cfg.GetSnapshot().JR313.Route[0].JA != "浜松" {
		t.Error("the snapshot shares the route with the configuration")
	}

	upd := cfg.GetSnapshot().JR313
	upd.Route = []JR313Station{{"岐阜", "Gifu", "CA74"}, {"西岐阜", "Nishi-Gifu", "CA75"}, {"大垣", "Ogaki", "CA77"}}
	upd.Kind = Bilingual{"新快速", "new rapid train"}
	upd.StoppingEN = "with limited stops"
	upd.Advance = false
	upd.FontPath = "/evil.ttf" // not settable from the web UI
	if err := cfg.UpdateJR313(upd); err != nil {
		t.Fatal(err)
	}
	got := cfg.GetSnapshot().JR313
	if len(got.Route) != 3 || got.Advance || got.Kind.JA != "新快速" || got.FontPath != "/f.ttc" {
		t.Errorf("update = %+v", got)
	}
	reloaded, err := LoadConfig(path)
	if err != nil || len(reloaded.JR313.Route) != 3 || reloaded.JR313.Advance {
		t.Errorf("not saved: %v %+v", err, reloaded.JR313)
	}

	for name, mutate := range map[string]func(*JR313Config){
		"one station":    func(c *JR313Config) { c.Route = c.Route[:1] },
		"position":       func(c *JR313Config) { c.Position = 5 },
		"no name":        func(c *JR313Config) { c.Route[1].EN = "" },
		"station number": func(c *JR313Config) { c.Route[1].Code = "ca-75" },
		"seconds":        func(c *JR313Config) { c.NextSec = 0 },
		"speed":          func(c *JR313Config) { c.ScrollColsPerSec = 1000 },
		"color":          func(c *JR313Config) { c.Color = "orange" },
		"layout":         func(c *JR313Config) { c.Layout = "three" },
		"too long":       func(c *JR313Config) { c.StoppingEN = strings.Repeat("x", 49) },
	} {
		bad := cfg.GetSnapshot().JR313
		mutate(&bad)
		if cfg.UpdateJR313(bad) == nil {
			t.Errorf("%s: an invalid update is rejected", name)
		}
	}
}
