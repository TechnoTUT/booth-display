//! Shinkansen display: the passenger information screen above the doors of an
//! N700S, traced from a photo of one. A top row (car number and seat type, the
//! train name and number, the destination and a no-smoking mark) over a lower
//! row that shows the stops, scrolling when they do not fit, and the BPM of the
//! tempo master of plmux in turn.
//!
//! The top row's three cells are one panel wide each, so the lines between
//! them fall on the seams between the displays. Everything static is drawn
//! once per language; a frame only draws the lower row.

use crate::config::{Canvas, ShinkansenConfig, ShinkansenTrain};
use crate::train::{load_font, parse_color, BpmHandle, Rgb, Surface, Typeset, BLACK, PROHIBIT, WHITE};
use std::collections::HashMap;
use std::sync::atomic::Ordering;

const SCREEN: Rgb = [10, 10, 12];
const LABEL_JA: [&str; 2] = ["停車駅：", "ただいま"];
const LABEL_EN: [&str; 2] = ["Stops: ", "Now"];

/// Where to look for a Japanese font when `font_path` is not set.
pub const DEFAULT_FONT_PATHS: &[&str] = &[
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Stops,
    Bpm,
}

/// One step of the cycle: the stop list or the BPM, in one language.
#[derive(Debug, Clone, Copy)]
struct Phase {
    kind: Kind,
    lang: usize,
    frames: i64,
}

/// The lower row's text as a bitmap: the stop list in one language.
struct Marquee {
    /// BGR0 on the screen color, `width` x `height`.
    bits: Vec<u8>,
    width: usize,
}

pub struct Shinkansen {
    w: usize,
    h: usize,
    /// The static picture in Japanese and in English.
    layers: [Vec<u8>; 2],
    ts: Typeset,
    marquees: [Marquee; 2],
    phases: Vec<Phase>,
    cycle_frames: i64,
    /// Where the lower row's content goes: left edge, width, top, height.
    area: (usize, usize, usize, usize),
    label_x: f64,
    base: f64,
    stops_color: Rgb,
    scroll_frames_per_px: f64,
    pause_frames: i64,
    bpm: BpmHandle,
    frame_idx: i64,
}

/// `217` as `２１７`: the sign sets the number in full-width digits.
fn fullwidth(number: &str) -> String {
    number.chars().map(|c| if c.is_ascii_digit() { char::from_u32(0xFF10 + c as u32 - '0' as u32).unwrap_or(c) } else { c }).collect()
}

/// The seat type's text in both languages and its default color.
fn seat(cfg: &ShinkansenConfig, kind: &str) -> ([&'static str; 2], Rgb) {
    match kind {
        "non_reserved" => (["自由席", "Non-reserved"], parse_color(&cfg.non_reserved_color, [255, 214, 90])),
        "green" => (["グリーン車", "Green Car"], parse_color(&cfg.green_color, [111, 220, 120])),
        _ => (["指定席", "Reserved"], parse_color(&cfg.reserved_color, [155, 232, 180])),
    }
}

/// Draws `text` in the red of the stop list: a lit edge on the upper left and
/// a shade on the lower right give the letters the relief of the sign.
fn red_text(ts: &mut Typeset, s: &mut Surface, text: &str, x: f64, base: f64, size: f32, color: Rgb) {
    let shade = color.map(|v| v / 4);
    let lit = color.map(|v| v.saturating_add(70));
    let d = (size as f64 / 70.0).max(1.0);
    ts.draw(s, text, x + d, base + d, size, 1.0, shade);
    ts.draw(s, text, x - d * 0.6, base - d * 0.6, size, 1.0, lit);
    ts.draw(s, text, x, base, size, 1.0, color);
}

/// Draws `text` with `extra` pixels between the letters; returns the width.
fn spaced(ts: &mut Typeset, s: &mut Surface, text: &str, x: f64, base: f64, size: f32, extra: f64, color: Rgb) -> f64 {
    let mut pen = x;
    for ch in text.chars() {
        let mut buf = [0u8; 4];
        pen += ts.draw(s, ch.encode_utf8(&mut buf), pen, base, size, 1.0, color) + extra;
    }
    pen - x - extra
}

fn spaced_width(ts: &mut Typeset, text: &str, size: f32, extra: f64) -> f64 {
    let n = text.chars().count() as f64;
    ts.width(text, size) as f64 + extra * (n - 1.0).max(0.0)
}

/// The no-smoking mark of the sign: a white disc with a black cigarette
/// under a red ring and slash.
fn no_smoking(s: &mut Surface, cx: f64, cy: f64, r: f64) {
    s.disc(cx, cy, r, WHITE);
    s.line((cx - r * 0.55, cy + r * 0.12), (cx + r * 0.42, cy + r * 0.05), r * 0.13, BLACK);
    s.ring(cx, cy, r * 0.88, r * 0.17, PROHIBIT);
    let d = r * 0.62;
    s.line((cx - d, cy - d), (cx + d, cy + d), r * 0.17, PROHIBIT);
}

/// The top row and the lines of the sign, in language `lang`.
fn draw_scene(ts: &mut Typeset, s: &mut Surface, train: &ShinkansenTrain, cfg: &ShinkansenConfig, lang: usize) {
    let (w, h) = (s.w as f64, s.h as f64);
    s.fill(SCREEN);
    let pw = w / 3.0;
    let k = h / 180.0;
    let row1 = 76.0 * k;
    let line = parse_color(&cfg.line_color, [91, 140, 240]);
    let line_w = 2.0 * k;
    s.rrect(0.0, row1, w, line_w, 0.0, line);
    for x in [pw, 2.0 * pw] {
        s.rrect(x - line_w / 2.0, 0.0, line_w, row1, 0.0, line);
    }
    let size = (34.0 * k) as f32;
    let mid = row1 / 2.0 + size as f64 * 0.36;

    // Cell 1: the car and its seat type.
    let (label, color) = seat(cfg, &train.seat);
    let label = label[lang];
    let (box_w, box_h) = (62.0 * k, 60.0 * k);
    let label_size = if lang == 0 { size } else { size * 0.8 };
    let label_w = ts.width(label, label_size) as f64;
    let gap = 18.0 * k;
    let x0 = (pw - (box_w + gap + label_w)) / 2.0;
    s.rrect(x0, (row1 - box_h) / 2.0, box_w, box_h, 6.0 * k, parse_color(&cfg.car_color, [63, 111, 224]));
    ts.draw_fit(s, &train.car, (x0, (row1 - box_h) / 2.0, box_w, box_h), (46.0 * k) as f32, WHITE);
    ts.draw(s, label, x0 + box_w + gap, row1 / 2.0 + label_size as f64 * 0.36, label_size, 1.0, color);

    // Cell 2: the train name and number.
    let name = if lang == 0 {
        format!("{} {}号", train.name.ja, fullwidth(&train.number))
    } else {
        format!("{} No.{}", train.name.en_or_ja(), train.number)
    };
    let extra = if lang == 0 { size as f64 * 0.12 } else { 0.0 };
    let avail = pw - 80.0 * k;
    let tw = spaced_width(ts, &name, size, extra);
    let scale = (avail / tw).min(1.0) as f32;
    let (size2, extra2) = (size * scale, extra * scale as f64);
    let tw = spaced_width(ts, &name, size2, extra2);
    spaced(ts, s, &name, pw + (pw - tw) / 2.0, mid, size2, extra2, WHITE);

    // Cell 3: the destination and the no-smoking mark.
    let icon = 44.0 * k;
    let (cx, cy) = (3.0 * pw - 60.0 * k - icon / 2.0, row1 / 2.0);
    no_smoking(s, cx, cy, icon / 2.0);
    let (text, suffix) = if lang == 0 { (train.destination.ja.clone(), "行") } else { (format!("For {}", train.destination.en_or_ja()), "") };
    let suffix_size = size * 0.62;
    let suffix_w = if suffix.is_empty() { 0.0 } else { ts.width(suffix, suffix_size) as f64 + 8.0 * k };
    let avail = pw - 60.0 * k - icon - 50.0 * k - 40.0 * k;
    let tw = ts.width(&text, size) as f64 + suffix_w;
    let scale = (avail / tw).min(1.0) as f32;
    let size3 = size * scale;
    let tw = ts.width(&text, size3) as f64 + suffix_w * scale as f64;
    let left = 2.0 * pw + 40.0 * k + (avail - tw) / 2.0;
    let shown = ts.draw(s, &text, left, mid, size3, 1.0, WHITE);
    if !suffix.is_empty() {
        ts.draw(s, suffix, left + shown + 8.0 * k * scale as f64, mid, suffix_size * scale, 1.0, WHITE);
    }
}

impl Shinkansen {
    /// `pattern` is "nozomi", "hikari" or "kodama".
    pub fn new(canvas: Canvas, cfg: &ShinkansenConfig, pattern: &str, bpm: BpmHandle) -> anyhow::Result<Self> {
        let font_path = if cfg.font_path.is_empty() {
            DEFAULT_FONT_PATHS
                .iter()
                .find(|p| std::path::Path::new(p).exists())
                .map(|p| p.to_string())
                .ok_or_else(|| anyhow::anyhow!("no Japanese font found: install fonts-noto-cjk or set shinkansen.font_path in config.yaml"))?
        } else {
            cfg.font_path.clone()
        };
        let mut ts = Typeset { font: load_font(&font_path)?, cache: HashMap::new() };
        let train = cfg.train(pattern);
        let (w, h) = (canvas.width, canvas.height);

        let mut layers = [vec![0u8; w * h * 4], vec![0u8; w * h * 4]];
        for (lang, layer) in layers.iter_mut().enumerate() {
            let mut s = Surface { buf: layer, w, h };
            draw_scene(&mut ts, &mut s, train, cfg, lang);
        }

        // The lower row: a label on the left, the content to its right.
        let k = h as f64 / 180.0;
        let (ry, rh) = ((80.0 * k) as usize, h - (80.0 * k) as usize);
        let label_size = (46.0 * k) as f32;
        let label_x = 24.0 * k;
        let widest = [LABEL_JA[0], LABEL_JA[1], LABEL_EN[0], LABEL_EN[1]].iter().map(|l| ts.width(l, label_size) as f64).fold(0.0, f64::max);
        let ax = (label_x + widest + 16.0 * k) as usize;
        let aw = w.saturating_sub(ax + (12.0 * k) as usize);
        let base = ry as f64 + rh as f64 / 2.0 + label_size as f64 * 0.36;
        let stops_color = parse_color(&cfg.stops_color, [240, 89, 74]);

        let stops_size = (52.0 * k) as f32;
        let mut marquees = Vec::new();
        for lang in 0..2 {
            let sep = if lang == 0 { "、" } else { ", " };
            let text = train.stops.iter().map(|b| b.get(lang)).collect::<Vec<_>>().join(sep);
            let width = (ts.width(&text, stops_size).ceil() as usize + (6.0 * k) as usize).max(1);
            let mut bits = vec![0u8; width * rh * 4];
            let mut s = Surface { buf: &mut bits, w: width, h: rh };
            s.fill(SCREEN);
            red_text(&mut ts, &mut s, &text, 0.0, rh as f64 / 2.0 + stops_size as f64 * 0.36, stops_size, stops_color);
            marquees.push(Marquee { bits, width });
        }
        let marquees: [Marquee; 2] = marquees.try_into().map_err(|_| anyhow::anyhow!("two languages"))?;

        let fps = canvas.fps as f64;
        let speed = cfg.scroll_px_per_sec.max(30.0);
        let pause_frames = (1.5 * fps) as i64;
        let mut phases = Vec::new();
        for lang in 0..2 {
            let overflow = marquees[lang].width.saturating_sub(aw) as f64;
            let frames = if overflow <= 0.0 { cfg.hold_sec.max(1.0) * fps } else { 2.0 * pause_frames as f64 + overflow / speed * fps };
            phases.push(Phase { kind: Kind::Stops, lang, frames: frames.ceil() as i64 });
            phases.push(Phase { kind: Kind::Bpm, lang, frames: (cfg.bpm_sec.max(1.0) * fps) as i64 });
        }
        let cycle_frames = phases.iter().map(|p| p.frames).sum();

        Ok(Self {
            w,
            h,
            layers,
            ts,
            marquees,
            phases,
            cycle_frames,
            area: (ax, aw, ry, rh),
            label_x,
            base,
            stops_color,
            scroll_frames_per_px: fps / speed,
            pause_frames,
            bpm,
            frame_idx: 0,
        })
    }

    /// The phase at `frame` and the frames into it.
    fn phase_at(&self, frame: i64) -> (Phase, i64) {
        let mut t = frame % self.cycle_frames;
        for p in &self.phases {
            if t < p.frames {
                return (*p, t);
            }
            t -= p.frames;
        }
        (self.phases[0], 0)
    }

    /// Writes the next frame into `frame` (width*height*4 bytes).
    pub fn render(&mut self, frame: &mut [u8]) {
        let (phase, t) = self.phase_at(self.frame_idx);
        self.frame_idx += 1;
        let layer = &self.layers[phase.lang];
        if frame.len() < layer.len() {
            return;
        }
        frame[..layer.len()].copy_from_slice(layer);

        let (ax, aw, ry, rh) = self.area;
        let label_size = (46.0 * self.h as f64 / 180.0) as f32;
        let labels = if phase.lang == 0 { LABEL_JA } else { LABEL_EN };
        let mut s = Surface { buf: frame, w: self.w, h: self.h };
        match phase.kind {
            Kind::Stops => {
                self.ts.draw(&mut s, labels[0], self.label_x, self.base, label_size, 1.0, WHITE);
                let m = &self.marquees[phase.lang];
                let overflow = m.width.saturating_sub(aw);
                let offset = if overflow == 0 {
                    0
                } else {
                    (((t - self.pause_frames).max(0) as f64 / self.scroll_frames_per_px) as usize).min(overflow)
                };
                let take = aw.min(m.width - offset);
                for row in 0..rh.min(self.h.saturating_sub(ry)) {
                    let dst = ((ry + row) * self.w + ax) * 4;
                    let src = (row * m.width + offset) * 4;
                    s.buf[dst..dst + take * 4].copy_from_slice(&m.bits[src..src + take * 4]);
                }
            }
            Kind::Bpm => {
                self.ts.draw(&mut s, labels[1], self.label_x, self.base, label_size, 1.0, WHITE);
                let v = self.bpm.load(Ordering::Relaxed);
                let digits = if v == 0 { "---".to_string() } else { (((v + 50) / 100).min(999)).to_string() };
                let size = (80.0 * self.h as f64 / 180.0) as f32;
                let base = ry as f64 + rh as f64 / 2.0 + size as f64 * 0.36;
                let width = self.ts.width(&digits, size) as f64;
                red_text(&mut self.ts, &mut s, &digits, ax as f64, base, size, self.stops_color);
                self.ts.draw(&mut s, "BPM", ax as f64 + width + 24.0, base, size * 0.7, 1.0, WHITE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_full_width() {
        assert_eq!(fullwidth("217"), "２１７");
        assert_eq!(fullwidth("9A"), "９A");
    }

    #[test]
    fn seat_types() {
        let cfg = ShinkansenConfig::default();
        assert_eq!(seat(&cfg, "non_reserved").0, ["自由席", "Non-reserved"]);
        assert_eq!(seat(&cfg, "green").0[0], "グリーン車");
        assert_eq!(seat(&cfg, "anything else").0[0], "指定席");
    }

    #[test]
    fn patterns_are_picked_by_name() {
        let cfg = ShinkansenConfig::default();
        assert_eq!(cfg.train("hikari").name.ja, "ひかり");
        assert_eq!(cfg.train("kodama").name.en, "KODAMA");
        assert_eq!(cfg.train("unknown").name.ja, "のぞみ");
        assert!(cfg.kodama.stops.len() > cfg.hikari.stops.len() && cfg.hikari.stops.len() > cfg.nozomi.stops.len());
    }

    fn test_font() -> Option<String> {
        if let Ok(p) = std::env::var("SHINKANSEN_TEST_FONT") {
            return Some(p);
        }
        DEFAULT_FONT_PATHS.iter().find(|p| std::path::Path::new(p).exists()).map(|p| p.to_string())
    }

    fn cfg_with(font: &str) -> ShinkansenConfig {
        ShinkansenConfig { font_path: font.into(), ..Default::default() }
    }

    #[test]
    fn missing_font_is_an_error() {
        let canvas = Canvas { width: 960, height: 90, fps: 30 };
        let err = Shinkansen::new(canvas, &cfg_with("/nonexistent/font.ttf"), "nozomi", BpmHandle::default()).err().expect("no font");
        assert!(err.to_string().contains("/nonexistent/font.ttf"), "{err}");
    }

    #[test]
    fn cycles_through_stops_and_bpm_in_both_languages() {
        let Some(font) = test_font() else {
            eprintln!("skipping: no Japanese font (set SHINKANSEN_TEST_FONT)");
            return;
        };
        let canvas = Canvas { width: 5760, height: 540, fps: 30 };
        let bpm = BpmHandle::default();
        let started = std::time::Instant::now();
        let mut sk = Shinkansen::new(canvas, &cfg_with(&font), "kodama", bpm.clone()).unwrap();
        eprintln!("Shinkansen::new took {:?} with {font}", started.elapsed());
        let kinds: Vec<(Kind, usize)> = sk.phases.iter().map(|p| (p.kind, p.lang)).collect();
        assert_eq!(kinds, [(Kind::Stops, 0), (Kind::Bpm, 0), (Kind::Stops, 1), (Kind::Bpm, 1)]);
        assert_ne!(sk.layers[0], sk.layers[1], "the top row changes with the language");

        let mut a = vec![0u8; canvas.frame_size()];
        let mut b = a.clone();
        // The stop list scrolls when it does not fit: the picture changes.
        let scrolling = sk.phases.iter().find(|p| p.kind == Kind::Stops && p.frames > 400).copied();
        bpm.store(crate::train::encode_bpm(128.0), Ordering::Relaxed);
        let mut shown = Vec::new();
        let mut at = 0;
        for p in sk.phases.clone() {
            let mid = at + p.frames / 2;
            sk.frame_idx = mid;
            sk.render(&mut a);
            shown.push(a.clone());
            at += p.frames;
        }
        if let Some(p) = scrolling {
            let start = sk.phases.iter().take_while(|q| q.frames != p.frames || q.lang != p.lang).map(|q| q.frames).sum::<i64>();
            sk.frame_idx = start + sk.pause_frames + 5;
            sk.render(&mut a);
            sk.frame_idx = start + sk.pause_frames + 60;
            sk.render(&mut b);
            assert_ne!(a, b, "a long stop list scrolls");
        }

        // The BPM phase follows the BPM.
        let bpm_phase = (sk.phases[0].frames + sk.phases[1].frames / 2) as i64;
        bpm.store(0, Ordering::Relaxed);
        sk.frame_idx = bpm_phase;
        sk.render(&mut a);
        bpm.store(crate::train::encode_bpm(128.0), Ordering::Relaxed);
        sk.frame_idx = bpm_phase;
        sk.render(&mut b);
        assert_ne!(a, b, "the BPM is drawn");

        if let Ok(path) = std::env::var("SHINKANSEN_PREVIEW_OUT") {
            for (n, frame) in shown.iter().enumerate() {
                let mut jpg = Vec::new();
                let rgb: Vec<u8> = frame.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
                jpeg_encoder::Encoder::new(&mut jpg, 90).encode(&rgb, 5760, 540, jpeg_encoder::ColorType::Rgb).unwrap();
                std::fs::write(format!("{path}.{n}.jpg"), jpg).unwrap();
            }
        }
    }
}
