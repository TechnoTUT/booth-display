//! Configuration sent by the controller with the `configure` command. The field
//! names match `config.yaml` and the controller's JSON API.

use serde::{Deserialize, Serialize};

/// Full canvas width (3 displays x 1920 px), used when the configured width is
/// missing or invalid.
pub const DEFAULT_CANVAS_WIDTH: usize = 5760;
pub const DEFAULT_CANVAS_HEIGHT: usize = 540;
pub const DEFAULT_FPS: u32 = 30;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct CanvasConfig {
    pub width: i64,
    pub height: i64,
    pub fps: i64,
}

/// Canvas geometry with defaults applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub fps: u32,
}

impl Canvas {
    pub fn frame_size(&self) -> usize {
        self.width * self.height * 4
    }
}

impl CanvasConfig {
    pub fn resolve(&self) -> Canvas {
        Canvas {
            width: if self.width > 0 { self.width as usize } else { DEFAULT_CANVAS_WIDTH },
            height: if self.height > 0 { self.height as usize } else { DEFAULT_CANVAS_HEIGHT },
            fps: if self.fps > 0 { self.fps as u32 } else { DEFAULT_FPS },
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct DisplayConfig {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub port: u16,
    pub width: i64,
    pub height: i64,
    pub crop_x: i64,
    pub crop_y: i64,
    pub bezel_padding_right: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct PipelineConfig {
    /// "auto", "vaapi" (in-process), "vaapi-ffmpeg" or "software".
    pub encoder: String,
    pub vaapi_device: String,
    /// Pacing of each display's packets in Mbps: 0 for the default, negative
    /// for no pacing.
    pub send_rate_mbps: i64,
}

/// A text in the three scripts the train display cycles through. A script
/// left empty shows the kanji.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Localized {
    pub kanji: String,
    pub hiragana: String,
    pub english: String,
}

impl Localized {
    fn new(kanji: &str, hiragana: &str, english: &str) -> Self {
        Self { kanji: kanji.into(), hiragana: hiragana.into(), english: english.into() }
    }

    /// The text in script `lang`: 0 kanji, 1 hiragana, 2 English.
    pub fn get(&self, lang: usize) -> &str {
        let text = match lang {
            0 => &self.kanji,
            1 => &self.hiragana,
            _ => &self.english,
        };
        if text.is_empty() {
            &self.kanji
        } else {
            text
        }
    }
}

/// What the train display (`train` source) shows. The defaults are those of
/// the photo it is modeled on; `font_path` empty means a system Noto Sans CJK.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct TrainConfig {
    pub car: String,
    pub kind: Localized,
    pub destination: Localized,
    pub destination_suffix: Localized,
    /// A small text above the destination's number badge ("For").
    pub destination_prefix: Localized,
    /// The number badge of the destination; hidden when both are empty.
    pub destination_code: String,
    pub destination_number: String,
    pub next_label: Localized,
    pub station: Localized,
    pub station_code: String,
    pub station_number: String,
    /// Background of the service type badge and the top of the next station's
    /// number badge, as `#rrggbb`; empty or invalid uses the default.
    pub kind_color: String,
    pub station_color: String,
    /// The destination's number badge.
    pub destination_color: String,
    /// The car with the toilet; the pictogram is hidden when empty.
    pub toilet_car: String,
    pub ticker: String,
    /// Seconds each script stays on screen: kanji, hiragana, English, again.
    pub cycle_sec: f64,
    pub font_path: String,
}

impl Default for TrainConfig {
    fn default() -> Self {
        Self {
            car: "5".into(),
            kind: Localized::new("快速特急", "かいそくとっきゅう", "Rapid Limited Express"),
            destination: Localized::new("新鵜沼", "しんうぬま", "Shin Unuma"),
            destination_suffix: Localized::new("行", "ゆき", ""),
            destination_prefix: Localized::new("", "", "For"),
            destination_code: "IY".into(),
            destination_number: "17".into(),
            next_label: Localized::new("次は", "つぎは", "Next"),
            station: Localized::new("東岡崎", "ひがしおかざき", "Higashi Okazaki"),
            station_code: "NH".into(),
            station_number: "13".into(),
            kind_color: "#F3F3F6".into(),
            station_color: "#C8202A".into(),
            destination_color: "#07914B".into(),
            toilet_car: "3".into(),
            ticker: "Higashi Okazaki (NH13), Chiryu".into(),
            cycle_sec: 4.0,
            font_path: String::new(),
        }
    }
}

/// A text in Japanese and in English.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Bilingual {
    pub ja: String,
    pub en: String,
}

impl Bilingual {
    fn new(ja: &str, en: &str) -> Self {
        Self { ja: ja.into(), en: en.into() }
    }

    /// The English text, or the Japanese when there is none.
    pub fn en_or_ja(&self) -> &str {
        self.get(1)
    }

    /// The text in script `lang`: 0 Japanese, 1 English (the Japanese when
    /// there is no English).
    pub fn get(&self, lang: usize) -> &str {
        if lang == 1 && !self.en.is_empty() {
            &self.en
        } else {
            &self.ja
        }
    }
}

/// One train of the Shinkansen display: what the top row and the stop list say.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct ShinkansenTrain {
    /// The service: "のぞみ" / "NOZOMI".
    pub name: Bilingual,
    /// The train number without the 号: "217".
    pub number: String,
    pub car: String,
    /// "reserved", "non_reserved" or "green".
    pub seat: String,
    pub destination: Bilingual,
    /// The stops in order, not counting the starting station.
    #[serde(deserialize_with = "null_as_default")]
    pub stops: Vec<Bilingual>,
}

/// A JSON null (a list that was never set) as the default.
fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

fn stops(list: &[(&str, &str)]) -> Vec<Bilingual> {
    list.iter().map(|(ja, en)| Bilingual::new(ja, en)).collect()
}

impl ShinkansenTrain {
    fn new(name: (&str, &str), number: &str, list: &[(&str, &str)]) -> Self {
        Self {
            name: Bilingual::new(name.0, name.1),
            number: number.into(),
            car: "7".into(),
            seat: "reserved".into(),
            destination: Bilingual::new("新大阪", "Shin-Osaka"),
            stops: stops(list),
        }
    }
}

impl Default for ShinkansenTrain {
    fn default() -> Self {
        Self::new(("のぞみ", "NOZOMI"), "233", &[("品川", "Shinagawa"), ("新横浜", "Shin-Yokohama"), ("名古屋", "Nagoya"), ("京都", "Kyoto"), ("新大阪", "Shin-Osaka")])
    }
}

/// What the Shinkansen display (`shinkansen` source) shows. The pattern is
/// chosen with the source's target: "nozomi", "hikari" or "kodama".
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct ShinkansenConfig {
    pub nozomi: ShinkansenTrain,
    pub hikari: ShinkansenTrain,
    pub kodama: ShinkansenTrain,
    /// Seconds the stop list stays when it fits on the display, and the BPM.
    pub hold_sec: f64,
    pub bpm_sec: f64,
    /// Scroll speed of a stop list that does not fit, in pixels per second.
    pub scroll_px_per_sec: f64,
    /// Colors as `#rrggbb`; empty or invalid uses the default.
    pub car_color: String,
    pub reserved_color: String,
    pub non_reserved_color: String,
    pub green_color: String,
    pub stops_color: String,
    pub line_color: String,
    /// A Japanese font file; empty uses Noto Sans CJK Regular.
    pub font_path: String,
}

impl ShinkansenConfig {
    /// The train of pattern `name` ("nozomi" when unknown).
    pub fn train(&self, name: &str) -> &ShinkansenTrain {
        match name {
            "hikari" => &self.hikari,
            "kodama" => &self.kodama,
            _ => &self.nozomi,
        }
    }
}

impl Default for ShinkansenConfig {
    fn default() -> Self {
        Self {
            nozomi: ShinkansenTrain::default(),
            hikari: ShinkansenTrain::new(
                ("ひかり", "HIKARI"),
                "633",
                &[
                    ("品川", "Shinagawa"),
                    ("新横浜", "Shin-Yokohama"),
                    ("豊橋", "Toyohashi"),
                    ("名古屋", "Nagoya"),
                    ("岐阜羽島", "Gifu-Hashima"),
                    ("米原", "Maibara"),
                    ("京都", "Kyoto"),
                    ("新大阪", "Shin-Osaka"),
                ],
            ),
            kodama: ShinkansenTrain::new(
                ("こだま", "KODAMA"),
                "813",
                &[
                    ("品川", "Shinagawa"),
                    ("新横浜", "Shin-Yokohama"),
                    ("小田原", "Odawara"),
                    ("熱海", "Atami"),
                    ("三島", "Mishima"),
                    ("新富士", "Shin-Fuji"),
                    ("静岡", "Shizuoka"),
                    ("掛川", "Kakegawa"),
                    ("浜松", "Hamamatsu"),
                    ("豊橋", "Toyohashi"),
                    ("三河安城", "Mikawa-Anjo"),
                    ("名古屋", "Nagoya"),
                    ("岐阜羽島", "Gifu-Hashima"),
                    ("米原", "Maibara"),
                    ("京都", "Kyoto"),
                    ("新大阪", "Shin-Osaka"),
                ],
            ),
            hold_sec: 6.0,
            bpm_sec: 5.0,
            scroll_px_per_sec: 360.0,
            car_color: "#3F6FE0".into(),
            reserved_color: "#9BE8B4".into(),
            non_reserved_color: "#FFD65A".into(),
            green_color: "#6FDC78".into(),
            stops_color: "#F0594A".into(),
            line_color: "#5B8CF0".into(),
            font_path: String::new(),
        }
    }
}

/// One station of a route of the 313 series display.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct RouteStation {
    pub ja: String,
    pub en: String,
    /// The station number, "CA42": shown as "CA-42" after the English name.
    pub code: String,
}

/// What the 313 series display (`jr313` source) shows: the one-line LED above
/// the doors of a JR Central 313 series train, announcing a trip along a route.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Jr313Config {
    /// The type of the train: "普通列車" / "local train".
    pub kind: Bilingual,
    /// "stopping at all stations" or "with limited stops", after the destination.
    pub stopping_en: String,
    /// The stops in the order of the trip; the first is where the train starts and
    /// the last is the destination.
    #[serde(deserialize_with = "null_as_default")]
    pub route: Vec<RouteStation>,
    /// The index in `route` of the station the train is at when the display starts.
    pub position: usize,
    /// Go on to the next station after each round, and start again at the end.
    pub advance: bool,
    /// Show the station numbers after the English names.
    pub show_numbers: bool,
    /// Seconds the station name stays, the next station stays, the BPM stays.
    pub stopped_sec: f64,
    pub next_sec: f64,
    pub bpm_sec: f64,
    /// Scroll speed in dot columns per second.
    pub scroll_cols_per_sec: f64,
    /// The color of the LEDs, `#rrggbb`.
    pub color: String,
    /// "one": a single long display over all the displays; "each": one display on
    /// each of the three, with the same text.
    pub layout: String,
    /// A Japanese font file; empty uses Noto Sans CJK Regular.
    pub font_path: String,
}

impl Default for Jr313Config {
    fn default() -> Self {
        let st = |ja: &str, en: &str, code: &str| RouteStation { ja: ja.into(), en: en.into(), code: code.into() };
        Self {
            kind: Bilingual::new("普通列車", "local train"),
            stopping_en: "stopping at all stations".into(),
            route: vec![st("浜松", "Hamamatsu", "CA34"), st("高塚", "Takatsuka", "CA35"), st("舞阪", "Maisaka", "CA36"), st("弁天島", "Bentenjima", "CA37"), st("新居町", "Araimachi", "CA38"), st("鷲津", "Washizu", "CA39"), st("新所原", "Shinjohara", "CA40"), st("二川", "Futagawa", "CA41"), st("豊橋", "Toyohashi", "CA42")],
            position: 0,
            advance: true,
            show_numbers: true,
            stopped_sec: 4.0,
            next_sec: 6.0,
            bpm_sec: 5.0,
            scroll_cols_per_sec: 60.0,
            color: "#FF6A1F".into(),
            layout: "one".into(),
            font_path: String::new(),
        }
    }
}

/// Default pacing: a little under a 100BASE-TX display link.
pub const DEFAULT_SEND_RATE_MBPS: i64 = 80;

pub const DEFAULT_VAAPI_DEVICE: &str = "/dev/dri/renderD128";

/// Which encoder to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncoderMode {
    /// VA-API driven directly from booth-core, on this render node.
    Vaapi(String),
    /// VA-API through ffmpeg's h264_vaapi (the previous encoder; for comparison).
    FfmpegVaapi(String),
    /// libx264 through ffmpeg.
    Software,
}

impl PipelineConfig {
    /// The pacing rate for each display, None when pacing is off.
    pub fn send_rate(&self) -> Option<f64> {
        match self.send_rate_mbps {
            0 => Some(DEFAULT_SEND_RATE_MBPS as f64),
            r if r < 0 => None,
            r => Some(r as f64),
        }
    }

    /// The encoder to try first. "auto" uses VA-API when the render node exists.
    pub fn mode(&self) -> EncoderMode {
        let device = if self.vaapi_device.is_empty() {
            DEFAULT_VAAPI_DEVICE.to_string()
        } else {
            self.vaapi_device.clone()
        };
        match self.encoder.to_ascii_lowercase().as_str() {
            "software" | "x264" | "libx264" | "cpu" => EncoderMode::Software,
            "vaapi-ffmpeg" | "ffmpeg-vaapi" => EncoderMode::FfmpegVaapi(device),
            "vaapi" | "hw" | "gpu" => EncoderMode::Vaapi(device),
            _ if std::path::Path::new(&device).exists() => EncoderMode::Vaapi(device),
            _ => EncoderMode::Software,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoder_modes() {
        let m = |e: &str| PipelineConfig { encoder: e.into(), vaapi_device: "/dev/null".into(), ..Default::default() }.mode();
        assert_eq!(m("software"), EncoderMode::Software);
        assert_eq!(m("vaapi"), EncoderMode::Vaapi("/dev/null".into()));
        assert_eq!(m("vaapi-ffmpeg"), EncoderMode::FfmpegVaapi("/dev/null".into()));
        assert_eq!(m("auto"), EncoderMode::Vaapi("/dev/null".into()));
        let missing = PipelineConfig { encoder: "auto".into(), vaapi_device: "/nonexistent".into(), ..Default::default() };
        assert_eq!(missing.mode(), EncoderMode::Software);
    }

    #[test]
    fn a_null_list_of_stops_is_empty() {
        let cfg: ShinkansenConfig = serde_json::from_str(r#"{"nozomi":{"stops":null},"kodama":{"stops":[{"ja":"京都","en":"Kyoto"}]}}"#).unwrap();
        assert!(cfg.nozomi.stops.is_empty());
        assert_eq!(cfg.kodama.stops.len(), 1);
        assert_eq!(cfg.hikari, ShinkansenConfig::default().hikari, "what is missing keeps its default");
    }

    #[test]
    fn a_null_route_is_empty_and_a_sparse_one_keeps_the_defaults() {
        let cfg: Jr313Config = serde_json::from_str(r#"{"route":null,"advance":false}"#).unwrap();
        assert!(cfg.route.is_empty() && !cfg.advance);
        let cfg: Jr313Config = serde_json::from_str(r#"{"stopped_sec":2}"#).unwrap();
        assert_eq!(cfg.route.len(), Jr313Config::default().route.len());
        assert_eq!(cfg.stopped_sec, 2.0);
    }

    #[test]
    fn send_rate() {
        let r = |send_rate_mbps| PipelineConfig { send_rate_mbps, ..Default::default() }.send_rate();
        assert_eq!(r(0), Some(DEFAULT_SEND_RATE_MBPS as f64));
        assert_eq!(r(50), Some(50.0));
        assert_eq!(r(-1), None);
    }
}
