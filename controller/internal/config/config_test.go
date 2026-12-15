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
