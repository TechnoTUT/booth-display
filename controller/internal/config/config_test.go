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
