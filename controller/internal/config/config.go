package config

import (
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sync"

	"gopkg.in/yaml.v3"
)

type ServerConfig struct {
	HTTPPort          int `yaml:"http_port" json:"http_port"`
	DefaultStreamPort int `yaml:"default_stream_port" json:"default_stream_port"`
	WSPingIntervalSec int `yaml:"ws_ping_interval_sec" json:"ws_ping_interval_sec"`
}

// DefaultCanvasWidth is the full canvas width (3 displays x 1920px). It is used
// when the configured canvas width is missing or invalid.
const DefaultCanvasWidth = 5760

type CanvasConfig struct {
	Width  int `yaml:"width" json:"width"`
	Height int `yaml:"height" json:"height"`
	FPS    int `yaml:"fps" json:"fps"`
}

type DisplayConfig struct {
	ID                string `yaml:"id" json:"id"`
	Name              string `yaml:"name" json:"name"`
	IP                string `yaml:"ip" json:"ip"`
	Port              int    `yaml:"port" json:"port"`
	Width             int    `yaml:"width" json:"width"`
	Height            int    `yaml:"height" json:"height"`
	CropX             int    `yaml:"crop_x" json:"crop_x"`
	CropY             int    `yaml:"crop_y" json:"crop_y"`
	BezelPaddingRight int    `yaml:"bezel_padding_right" json:"bezel_padding_right"`
}

type MediaConfig struct {
	DefaultMode string `yaml:"default_mode" json:"default_mode"` // "testpattern" or "video"
	VideoFile   string `yaml:"video_file" json:"video_file"`
}

type PipelineConfig struct {
	Encoder     string `yaml:"encoder" json:"encoder"`           // "auto", "vaapi", "vaapi-ffmpeg", "software"
	VAAPIDevice string `yaml:"vaapi_device" json:"vaapi_device"` // default: "/dev/dri/renderD128"
	// Pacing of each display's packets in Mbps: 0 for the default (80), -1 for none.
	SendRateMbps int `yaml:"send_rate_mbps" json:"send_rate_mbps"`
}

// Localized is a text in the three scripts the train display cycles through:
// kanji, hiragana and English. An empty script shows the kanji.
type Localized struct {
	Kanji    string `yaml:"kanji" json:"kanji"`
	Hiragana string `yaml:"hiragana" json:"hiragana"`
	English  string `yaml:"english" json:"english"`
}

// TrainConfig is what the train display ("train" source) shows. Empty fields
// get the defaults of the photo it is modeled on.
type TrainConfig struct {
	Car               string    `yaml:"car" json:"car"`
	Kind              Localized `yaml:"kind" json:"kind"`                             // service type
	Destination       Localized `yaml:"destination" json:"destination"`               // without the suffix
	DestinationSuffix Localized `yaml:"destination_suffix" json:"destination_suffix"` // "行", "ゆき"; may be empty in English
	// DestinationPrefix is a small text above the destination's number badge ("For").
	DestinationPrefix Localized `yaml:"destination_prefix" json:"destination_prefix"`
	// DestinationCode and DestinationNumber make the destination's number
	// badge; it is hidden when both are empty.
	DestinationCode   string    `yaml:"destination_code" json:"destination_code"`
	DestinationNumber string    `yaml:"destination_number" json:"destination_number"`
	NextLabel         Localized `yaml:"next_label" json:"next_label"`
	Station           Localized `yaml:"station" json:"station"` // the next station
	StationCode       string    `yaml:"station_code" json:"station_code"`
	StationNumber     string    `yaml:"station_number" json:"station_number"`
	// KindColor and StationColor are `#rrggbb`: the service type badge, and
	// the top of the number badges.
	KindColor    string `yaml:"kind_color" json:"kind_color"`
	StationColor string `yaml:"station_color" json:"station_color"`
	// DestinationColor is the destination's number badge.
	DestinationColor string `yaml:"destination_color" json:"destination_color"`
	// ToiletCar is the car with the toilet; its pictogram is hidden when empty.
	ToiletCar string `yaml:"toilet_car" json:"toilet_car"`
	Ticker    string `yaml:"ticker" json:"ticker"` // the scrolling English text
	// CycleSec is how long each script stays on screen.
	CycleSec float64 `yaml:"cycle_sec" json:"cycle_sec"`
	// FontPath is a Japanese font file; empty looks for a system Noto Sans CJK.
	FontPath string `yaml:"font_path" json:"font_path"`
	// PlmuxURL is the plmux server whose tempo master's BPM is shown, e.g.
	// "http://plmux:8080". Empty shows dashes.
	PlmuxURL string `yaml:"plmux_url" json:"plmux_url"`
}

type Config struct {
	Server   ServerConfig    `yaml:"server" json:"server"`
	Canvas   CanvasConfig    `yaml:"canvas" json:"canvas"`
	Displays []DisplayConfig `yaml:"displays" json:"displays"`
	Media    MediaConfig     `yaml:"media" json:"media"`
	Pipeline PipelineConfig  `yaml:"pipeline" json:"pipeline"`
	Train    TrainConfig     `yaml:"train" json:"train"`
	// Shinkansen is the N700S display.
	Shinkansen ShinkansenConfig `yaml:"shinkansen" json:"shinkansen"`
	// JR313 is the 313 series LED display.
	JR313 JR313Config `yaml:"jr313" json:"jr313"`

	filePath string       `yaml:"-" json:"-"`
	mu       sync.RWMutex `yaml:"-" json:"-"`
}

// LoadConfig reads and parses the YAML config from path.
func LoadConfig(path string) (*Config, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("failed to read config file: %w", err)
	}

	// The destination's number badge is IY 17 (Shin Unuma, Inuyama Line green)
	// unless the file says otherwise; clearing it hides the badge, so it is
	// not a default that applyDefaults fills in again.
	cfg := &Config{
		filePath:   path,
		Train:      TrainConfig{DestinationCode: "IY", DestinationNumber: "17", DestinationColor: "#07914B"},
		Shinkansen: DefaultShinkansen(),
		JR313:      DefaultJR313(),
	}
	if err := yaml.Unmarshal(data, cfg); err != nil {
		return nil, fmt.Errorf("failed to parse yaml config: %w", err)
	}

	// Defaults if missing
	if cfg.Server.HTTPPort == 0 {
		cfg.Server.HTTPPort = 8080
	}
	if cfg.Server.DefaultStreamPort == 0 {
		cfg.Server.DefaultStreamPort = 8554
	}
	if cfg.Canvas.FPS == 0 {
		cfg.Canvas.FPS = 30
	}
	if cfg.Media.DefaultMode == "" {
		cfg.Media.DefaultMode = "testpattern"
	}
	if cfg.Pipeline.Encoder == "" {
		cfg.Pipeline.Encoder = "auto"
	}
	if cfg.Pipeline.VAAPIDevice == "" {
		cfg.Pipeline.VAAPIDevice = "/dev/dri/renderD128"
	}

	cfg.Train.applyDefaults()

	return cfg, nil
}

var hexColor = regexp.MustCompile(`^#[0-9a-fA-F]{6}$`)

// Limits on what the web UI may set: the text is drawn into bitmaps sized by it.
const (
	maxTrainText   = 64
	maxTrainTicker = 200
	minCycleSec    = 1
	maxCycleSec    = 60
)

func (t *TrainConfig) applyDefaults() {
	def := func(field *string, v string) {
		if *field == "" {
			*field = v
		}
	}
	def(&t.Car, "5")
	def(&t.StationCode, "NH")
	def(&t.StationNumber, "13")
	def(&t.KindColor, "#F3F3F6")
	def(&t.StationColor, "#C8202A")
	def(&t.DestinationColor, "#C8202A")
	def(&t.Ticker, "Higashi Okazaki (NH13), Chiryu")
	for _, l := range []struct {
		l                *Localized
		kanji, hira, eng string
	}{
		{&t.Kind, "快速特急", "かいそくとっきゅう", "Rapid Limited Express"},
		{&t.Destination, "新鵜沼", "しんうぬま", "Shin Unuma"},
		{&t.NextLabel, "次は", "つぎは", "Next"},
		{&t.Station, "東岡崎", "ひがしおかざき", "Higashi Okazaki"},
	} {
		if *l.l == (Localized{}) {
			*l.l = Localized{l.kanji, l.hira, l.eng}
		}
	}
	// The English suffix is empty on purpose ("For Shin Unuma"), so only an
	// entirely empty one gets the default.
	if t.DestinationSuffix == (Localized{}) {
		t.DestinationSuffix = Localized{"行", "ゆき", ""}
	}
	if t.DestinationPrefix == (Localized{}) {
		t.DestinationPrefix = Localized{"", "", "For"}
	}
	if t.CycleSec <= 0 {
		t.CycleSec = 4
	}
}

// Validate checks the text a client sends.
func (t *TrainConfig) Validate() error {
	for name, v := range map[string]string{
		"car": t.Car, "station_code": t.StationCode, "station_number": t.StationNumber,
		"destination_code": t.DestinationCode, "destination_number": t.DestinationNumber, "toilet_car": t.ToiletCar,
	} {
		if n := len([]rune(v)); n > 8 {
			return fmt.Errorf("%s is too long (%d characters, at most 8)", name, n)
		}
	}
	for name, l := range map[string]Localized{
		"kind": t.Kind, "destination": t.Destination, "destination_suffix": t.DestinationSuffix,
		"destination_prefix": t.DestinationPrefix, "next_label": t.NextLabel, "station": t.Station,
	} {
		for _, v := range []string{l.Kanji, l.Hiragana, l.English} {
			if n := len([]rune(v)); n > maxTrainText {
				return fmt.Errorf("%s is too long (%d characters, at most %d)", name, n, maxTrainText)
			}
		}
	}
	for name, v := range map[string]string{"kind_color": t.KindColor, "station_color": t.StationColor, "destination_color": t.DestinationColor} {
		if !hexColor.MatchString(v) {
			return fmt.Errorf("%s must be a color like #c8202a", name)
		}
	}
	if n := len([]rune(t.Ticker)); n > maxTrainTicker {
		return fmt.Errorf("ticker is too long (%d characters, at most %d)", n, maxTrainTicker)
	}
	if t.CycleSec < minCycleSec || t.CycleSec > maxCycleSec {
		return fmt.Errorf("cycle_sec must be between %d and %d", minCycleSec, maxCycleSec)
	}
	return nil
}

// GetSnapshot returns a thread-safe copy of the configuration.
func (c *Config) GetSnapshot() Config {
	c.mu.RLock()
	defer c.mu.RUnlock()

	displays := make([]DisplayConfig, len(c.Displays))
	copy(displays, c.Displays)

	return Config{
		Server:     c.Server,
		Canvas:     c.Canvas,
		Displays:   displays,
		Media:      c.Media,
		Pipeline:   c.Pipeline,
		Train:      c.Train,
		Shinkansen: c.Shinkansen.clone(),
		JR313:      c.JR313.clone(),
		filePath:   c.filePath,
	}
}

// Save persists the current configuration back to disk.
func (c *Config) Save() error {
	c.mu.RLock()
	data, err := yaml.Marshal(c)
	filePath := c.filePath
	c.mu.RUnlock()

	if err != nil {
		return fmt.Errorf("failed to marshal config: %w", err)
	}
	if filePath == "" {
		return fmt.Errorf("no file path configured for config")
	}

	return writeFileAtomic(filePath, data, 0644)
}

// writeFileAtomic writes data to a temporary file in the same directory and renames it
// over path, so a crash mid-write leaves either the old or the new file, never a partial one.
func writeFileAtomic(path string, data []byte, perm os.FileMode) error {
	tmp, err := os.CreateTemp(filepath.Dir(path), filepath.Base(path)+".*.tmp")
	if err != nil {
		return fmt.Errorf("failed to create temp config file: %w", err)
	}
	tmpName := tmp.Name()
	defer os.Remove(tmpName) // no-op once the rename below has succeeded

	if _, err := tmp.Write(data); err != nil {
		tmp.Close()
		return fmt.Errorf("failed to write temp config file: %w", err)
	}
	if err := tmp.Sync(); err != nil {
		tmp.Close()
		return fmt.Errorf("failed to sync temp config file: %w", err)
	}
	if err := tmp.Close(); err != nil {
		return fmt.Errorf("failed to close temp config file: %w", err)
	}
	if err := os.Chmod(tmpName, perm); err != nil {
		return fmt.Errorf("failed to set config file mode: %w", err)
	}
	if err := os.Rename(tmpName, path); err != nil {
		return fmt.Errorf("failed to replace config file: %w", err)
	}
	return nil
}

// UpdateDisplays updates the displays layout safely.
func (c *Config) UpdateDisplays(displays []DisplayConfig) error {
	c.mu.Lock()
	c.Displays = displays
	c.mu.Unlock()
	return c.Save()
}

// UpdateMedia updates media playback configuration.
func (c *Config) UpdateMedia(mode, videoFile string) error {
	c.mu.Lock()
	if mode != "" {
		c.Media.DefaultMode = mode
	}
	if videoFile != "" {
		c.Media.VideoFile = videoFile
	}
	c.mu.Unlock()
	return c.Save()
}

// UpdateTrain replaces the text and timing of the train display. The font and
// the plmux URL are not set from the web UI and are kept.
func (c *Config) UpdateTrain(t TrainConfig) error {
	if err := t.Validate(); err != nil {
		return err
	}
	c.mu.Lock()
	t.FontPath, t.PlmuxURL = c.Train.FontPath, c.Train.PlmuxURL
	t.applyDefaults()
	c.Train = t
	c.mu.Unlock()
	return c.Save()
}
