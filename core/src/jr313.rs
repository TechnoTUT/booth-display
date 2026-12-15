//! 313 series display: the one-line LED display above the doors of a JR Central
//! 313 series train. It is a dot matrix of single-color LEDs in a black bezel; its
//! text is either fixed (the station the train is at, "次は ..." for the next one)
//! or scrolls from the right (the announcement of the type and the destination in
//! Japanese and then in English, and the arrival at a station).
//!
//! A train has such a display above every door. The matrix is one long display over
//! all the displays (the text goes across the bezels), or, as `layout: each`, one on
//! each of them with the same text. The text is rasterized at the height of the
//! matrix (16 dots) and thresholded into dots.
//!
//! The behavior is traced from videos of the display (the order of the messages,
//! the English sentences, the numbers after the station names), and what is not
//! in them (a BPM message) follows the Shinkansen display.

use crate::config::{Canvas, Jr313Config, RouteStation};
use crate::train::{load_font, parse_color, BpmHandle, Rgb, Typeset};
use std::collections::HashMap;
use std::sync::atomic::Ordering;

/// Rows of the matrix, and rows the text occupies (centered in them).
const ROWS: usize = 22;
const TEXT_ROWS: usize = 16;
const TEXT_TOP: usize = (ROWS - TEXT_ROWS) / 2;
/// Where the baseline of the text is, counted from the top of the text rows.
const BASELINE: i32 = 13;
/// Coverage from which a dot is lit.
const THRESHOLD: u8 = 72;

const WALL: Rgb = [58, 58, 62];
const BEZEL: Rgb = [10, 10, 12];
const GLASS: Rgb = [6, 3, 3];

pub const DEFAULT_FONT_PATHS: &[&str] = &[
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
];

/// Text as dots: `w` columns of `TEXT_ROWS` rows, row-major.
#[derive(Clone)]
struct Dots {
    w: usize,
    bits: Vec<u8>,
}

impl Dots {
    fn lit(&self, row: usize, col: usize) -> bool {
        self.bits[row * self.w + col] != 0
    }
}

enum Step {
    /// Centered and still.
    Fixed(Dots),
    /// From the right edge to the left, the whole text.
    Scroll(Dots),
    Blank,
    /// "ただいま 128 BPM", drawn from the current BPM.
    Bpm,
}

struct Timed {
    step: Step,
    frames: i64,
}

pub struct Jr313 {
    w: usize,
    h: usize,
    /// The wall, the bezels and the unlit dots.
    base: Vec<u8>,
    ts: Typeset,
    cfg: Jr313Config,
    /// Dot pitch in pixels, columns per display, and the top left of each display's matrix.
    pitch: usize,
    cols: usize,
    origins: Vec<(usize, usize)>,
    /// Coverage of a lit dot, `pitch` x `pitch`, and its color.
    sprite: Vec<u8>,
    color: Rgb,
    fps: f64,
    bpm: BpmHandle,
    /// Where the train is, the steps of this round and the one running.
    position: usize,
    steps: Vec<Timed>,
    step: usize,
    step_frame: i64,
    bpm_dots: Option<(u32, Dots)>,
}

/// 2-character names are set apart, as the display does for "舞　阪".
fn spaced_name(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() == 2 {
        format!("{}　{}", chars[0], chars[1])
    } else {
        name.to_string()
    }
}

/// "CA42" as "(CA-42)", or nothing when there is no number to show.
fn number_tag(station: &RouteStation, show: bool) -> String {
    let code = &station.code;
    if !show || code.len() < 3 || !code.is_char_boundary(2) {
        return String::new();
    }
    format!("({}-{})", &code[..2], &code[2..])
}

/// A dot-width for a character: the full-width ones take 16 columns.
fn is_wide(c: char) -> bool {
    !c.is_ascii() && !('\u{ff61}'..='\u{ff9f}').contains(&c)
}

impl Jr313 {
    pub fn new(canvas: Canvas, cfg: &Jr313Config, bpm: BpmHandle) -> anyhow::Result<Self> {
        anyhow::ensure!(cfg.route.len() >= 2, "the route of the 313 series display needs at least two stations");
        let font_path = if cfg.font_path.is_empty() {
            DEFAULT_FONT_PATHS
                .iter()
                .find(|p| std::path::Path::new(p).exists())
                .map(|p| p.to_string())
                .ok_or_else(|| anyhow::anyhow!("no Japanese font found: install fonts-noto-cjk or set jr313.font_path in config.yaml"))?
        } else {
            cfg.font_path.clone()
        };
        let ts = Typeset { font: load_font(&font_path)?, cache: HashMap::new() };
        let (w, h) = (canvas.width, canvas.height);

        // One long matrix over all the displays, or one matrix on each of the three,
        // `cols` x `ROWS` dots in a bezel.
        let one = cfg.layout != "each";
        let (count, pw) = if one { (1, w) } else { (3, w / 3) };
        let pitch = ((h as f64 / if one { 27.5 } else { 41.5 }).round() as usize).max(2);
        let cols = (pw.saturating_sub(5 * pitch)) / pitch;
        let (mw, mh) = (cols * pitch, ROWS * pitch);
        let y0 = h.saturating_sub(mh) / 2;
        let origins: Vec<(usize, usize)> = (0..count).map(|i| (i * pw + (pw - mw) / 2, y0)).collect();

        let color = parse_color(&cfg.color, [255, 106, 31]);
        let mut base = vec![0u8; w * h * 4];
        let off = color.map(|v| (v as f64 * 0.11) as u8);
        {
            let mut s = crate::train::Surface { buf: &mut base, w, h };
            s.fill(WALL);
            let pad = pitch as f64 * 1.4;
            for &(ox, oy) in &origins {
                let (x, y) = (ox as f64 - pad, oy as f64 - pad);
                s.rrect(x, y, mw as f64 + 2.0 * pad, mh as f64 + 2.0 * pad, pitch as f64 * 1.2, BEZEL);
                s.rrect(ox as f64 - pitch as f64 * 0.4, oy as f64 - pitch as f64 * 0.4, mw as f64 + pitch as f64 * 0.8, mh as f64 + pitch as f64 * 0.8, pitch as f64 * 0.3, GLASS);
                // The small sensor hole at the left end of the bezel.
                s.disc(x + pad * 0.5, oy as f64 + mh as f64 / 2.0, pitch as f64 * 0.28, [22, 22, 26]);
                for r in 0..ROWS {
                    for c in 0..cols {
                        s.disc(ox as f64 + (c as f64 + 0.5) * pitch as f64, oy as f64 + (r as f64 + 0.5) * pitch as f64, pitch as f64 * 0.36, off);
                    }
                }
            }
        }

        // A lit dot: a disc with a faint halo.
        let mut sprite = vec![0u8; pitch * pitch];
        let c = pitch as f64 / 2.0;
        for y in 0..pitch {
            for x in 0..pitch {
                let d = (x as f64 + 0.5 - c).hypot(y as f64 + 0.5 - c) / pitch as f64;
                let core = (0.5 - (d - 0.37) * pitch as f64).clamp(0.0, 1.0);
                let halo = (1.0 - (d - 0.37) / 0.13).clamp(0.0, 1.0) * 0.22;
                sprite[y * pitch + x] = (core.max(halo) * 255.0) as u8;
            }
        }

        let position = cfg.position.min(cfg.route.len() - 1);
        let mut me = Self {
            w,
            h,
            base,
            ts,
            cfg: cfg.clone(),
            pitch,
            cols,
            origins,
            sprite,
            color,
            fps: canvas.fps as f64,
            bpm,
            position,
            steps: Vec::new(),
            step: 0,
            step_frame: 0,
            bpm_dots: None,
        };
        me.steps = me.round(position);
        Ok(me)
    }

    /// The text as dots.
    fn dots(&mut self, text: &str) -> Dots {
        let size = TEXT_ROWS as f32;
        let mut glyphs = Vec::new();
        let mut width = 0usize;
        for ch in text.chars() {
            let g = self.ts.glyph(ch, size);
            let adv = if ch == ' ' {
                6
            } else if is_wide(ch) {
                TEXT_ROWS
            } else {
                (g.advance.round() as usize).max(1)
            };
            glyphs.push((g, width, adv));
            width += adv;
        }
        let mut bits = vec![0u8; width.max(1) * TEXT_ROWS];
        for (g, x0, adv) in &glyphs {
            // Center a full-width glyph in its cell, keep the others at their pen.
            let shift = if *adv == TEXT_ROWS { (TEXT_ROWS as i32 - g.w as i32 - 2 * g.xmin) / 2 } else { 0 };
            for gy in 0..g.h {
                let row = BASELINE - g.ymin - g.h as i32 + gy as i32;
                if !(0..TEXT_ROWS as i32).contains(&row) {
                    continue;
                }
                for gx in 0..g.w {
                    let col = *x0 as i32 + g.xmin + shift + gx as i32;
                    if col >= 0 && (col as usize) < width && g.coverage[gy * g.w + gx] >= THRESHOLD {
                        bits[row as usize * width + col as usize] = 1;
                    }
                }
            }
        }
        Dots { w: width.max(1), bits }
    }

    fn scroll_frames(&self, d: &Dots) -> i64 {
        (((self.cols + d.w) as f64 / self.cfg.scroll_cols_per_sec.max(10.0)) * self.fps).ceil() as i64
    }

    /// The messages of one round: the train at route[at] stands, leaves for the
    /// next station and arrives there.
    fn round(&mut self, at: usize) -> Vec<Timed> {
        let fps = self.fps;
        let route = self.cfg.route.clone();
        let here = &route[at];
        let mut out = Vec::new();
        let hold = |sec: f64| (sec.max(0.5) * fps) as i64;

        // A text that does not fit on the display scrolls instead of standing still.
        let fixed = |me: &mut Self, text: &str, sec: f64, out: &mut Vec<Timed>| {
            let d = me.dots(text);
            if d.w > me.cols {
                let frames = me.scroll_frames(&d).max(hold(sec));
                out.push(Timed { step: Step::Scroll(d), frames });
            } else {
                out.push(Timed { step: Step::Fixed(d), frames: hold(sec) });
            }
        };
        fixed(self, &spaced_name(&here.ja), self.cfg.stopped_sec, &mut out);
        let Some(next) = route.get(at + 1) else { return out };
        let dest = route.last().expect("route has stations");
        let show = self.cfg.show_numbers;
        let (dest_tag, next_tag) = (number_tag(dest, show), number_tag(next, show));
        let scroll = |me: &mut Self, text: &str, out: &mut Vec<Timed>| {
            let d = me.dots(text);
            let frames = me.scroll_frames(&d);
            out.push(Timed { step: Step::Scroll(d), frames });
        };

        scroll(self, &format!("この列車は、{} {} 行きです。 次は {} です。", self.cfg.kind.ja, dest.ja, next.ja), &mut out);
        out.push(Timed { step: Step::Blank, frames: hold(1.2) });
        scroll(
            self,
            &format!("This is the {} bound for {}{} {}. The next stop is {}{}.", self.cfg.kind.en, dest.en, dest_tag, self.cfg.stopping_en, next.en, next_tag),
            &mut out,
        );
        fixed(self, &format!("次は　{}", next.ja), self.cfg.next_sec, &mut out);
        out.push(Timed { step: Step::Bpm, frames: hold(self.cfg.bpm_sec) });
        scroll(self, &format!("まもなく、 {} です。 Arriving at {}{}.", next.ja, next.en, next_tag), &mut out);
        out
    }

    /// The BPM message, rebuilt when the value changes.
    fn bpm_message(&mut self) -> &Dots {
        let v = self.bpm.load(Ordering::Relaxed);
        if self.bpm_dots.as_ref().map(|(b, _)| *b) != Some(v) {
            let number = if v == 0 { "---".to_string() } else { (((v + 50) / 100).min(999)).to_string() };
            let d = self.dots(&format!("ただいま {number} BPM"));
            self.bpm_dots = Some((v, d));
        }
        &self.bpm_dots.as_ref().expect("just set").1
    }

    fn put(&self, frame: &mut [u8], d: &Dots, x_off: i32) {
        let p = self.pitch;
        let (lo, hi) = (x_off.max(0) as usize, ((x_off + d.w as i32).max(0) as usize).min(self.cols));
        let bgr = [self.color[2] as u32, self.color[1] as u32, self.color[0] as u32];
        for &(ox, oy) in &self.origins {
            for c in lo..hi {
                let col = (c as i32 - x_off) as usize;
                for r in 0..TEXT_ROWS {
                    if !d.lit(r, col) {
                        continue;
                    }
                    let (px, py) = (ox + c * p, oy + (r + TEXT_TOP) * p);
                    for y in 0..p {
                        let row = (py + y) * self.w + px;
                        for x in 0..p {
                            let a = self.sprite[y * p + x] as u32;
                            if a == 0 {
                                continue;
                            }
                            let i = (row + x) * 4;
                            for k in 0..3 {
                                let dst = frame[i + k] as u32;
                                frame[i + k] = (dst + ((bgr[k] as i32 - dst as i32) * a as i32 / 255) as u32) as u8;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Writes the next frame into `frame` (width*height*4 bytes).
    pub fn render(&mut self, frame: &mut [u8]) {
        if frame.len() < self.base.len() {
            return;
        }
        frame[..self.base.len()].copy_from_slice(&self.base);

        if self.step_frame >= self.steps[self.step].frames {
            self.step_frame = 0;
            self.step += 1;
            if self.step >= self.steps.len() {
                let last = self.cfg.route.len() - 1;
                if self.cfg.advance {
                    self.position = if self.position >= last { 0 } else { self.position + 1 };
                }
                self.steps = self.round(self.position);
                self.step = 0;
            }
        }
        let t = self.step_frame;
        self.step_frame += 1;

        // Take what is needed out of the step, so the dots can be drawn from `self`.
        enum View {
            Fixed(Dots),
            Scroll(Dots, i64, i64),
            Nothing,
            Bpm(i64, i64),
        }
        let view = match &self.steps[self.step] {
            Timed { step: Step::Fixed(d), .. } => View::Fixed(d.clone()),
            Timed { step: Step::Scroll(d), frames } => View::Scroll(d.clone(), t, *frames),
            Timed { step: Step::Blank, .. } => View::Nothing,
            Timed { step: Step::Bpm, frames } => View::Bpm(t, *frames),
        };
        match view {
            View::Fixed(d) => self.put(frame, &d, (self.cols as i32 - d.w as i32) / 2),
            View::Scroll(d, t, frames) => {
                let travel = (self.cols + d.w) as f64;
                let x = self.cols as f64 - travel * (t as f64 / frames.max(1) as f64);
                self.put(frame, &d, x.round() as i32)
            }
            View::Bpm(t, frames) => {
                let d = self.bpm_message().clone();
                if d.w > self.cols {
                    let x = self.cols as f64 - (self.cols + d.w) as f64 * (t as f64 / frames.max(1) as f64);
                    self.put(frame, &d, x.round() as i32)
                } else {
                    self.put(frame, &d, (self.cols as i32 - d.w as i32) / 2)
                }
            }
            View::Nothing => {}
        }
        let _ = self.h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_character_names_are_set_apart() {
        assert_eq!(spaced_name("舞阪"), "舞　阪");
        assert_eq!(spaced_name("原"), "原");
        assert_eq!(spaced_name("西岡崎"), "西岡崎");
    }

    #[test]
    fn station_numbers_follow_the_english_name() {
        let st = |code: &str| RouteStation { ja: "豊橋".into(), en: "Toyohashi".into(), code: code.into() };
        assert_eq!(number_tag(&st("CA42"), true), "(CA-42)");
        assert_eq!(number_tag(&st("CA42"), false), "");
        assert_eq!(number_tag(&st(""), true), "");
    }

    fn test_font() -> Option<String> {
        if let Ok(p) = std::env::var("JR313_TEST_FONT") {
            return Some(p);
        }
        DEFAULT_FONT_PATHS.iter().find(|p| std::path::Path::new(p).exists()).map(|p| p.to_string())
    }

    fn config(font: &str) -> Jr313Config {
        Jr313Config { font_path: font.into(), ..Default::default() }
    }

    #[test]
    fn a_route_needs_two_stations() {
        let canvas = Canvas { width: 960, height: 90, fps: 30 };
        let mut cfg = config("/nonexistent/font.ttf");
        cfg.route.truncate(1);
        let err = Jr313::new(canvas, &cfg, BpmHandle::default()).err().expect("one station");
        assert!(err.to_string().contains("two stations"), "{err}");
    }

    #[test]
    fn missing_font_is_an_error() {
        let canvas = Canvas { width: 960, height: 90, fps: 30 };
        let err = Jr313::new(canvas, &config("/nonexistent/font.ttf"), BpmHandle::default()).err().expect("no font");
        assert!(err.to_string().contains("/nonexistent/font.ttf"), "{err}");
    }

    #[test]
    fn announces_the_trip_in_the_order_of_the_display() {
        let Some(font) = test_font() else {
            eprintln!("skipping: no Japanese font (set JR313_TEST_FONT)");
            return;
        };
        let canvas = Canvas { width: 5760, height: 540, fps: 30 };
        let bpm = BpmHandle::default();
        let mut j = Jr313::new(canvas, &config(&font), bpm.clone()).unwrap();
        let kinds: Vec<&str> = j
            .steps
            .iter()
            .map(|s| match s.step {
                Step::Fixed(_) => "fixed",
                Step::Scroll(_) => "scroll",
                Step::Blank => "blank",
                Step::Bpm => "bpm",
            })
            .collect();
        assert_eq!(kinds, ["fixed", "scroll", "blank", "scroll", "fixed", "bpm", "scroll"]);

        // The round of the station at the end of the route is its name only.
        j.position = j.cfg.route.len() - 1;
        assert_eq!(j.round(j.position).len(), 1);

        // Each round goes on to the next station; the end goes back to the start.
        let mut j = Jr313::new(canvas, &config(&font), bpm.clone()).unwrap();
        let mut frame = vec![0u8; canvas.frame_size()];
        let first_round: i64 = j.steps.iter().map(|s| s.frames).sum();
        for _ in 0..first_round + 2 {
            j.render(&mut frame);
        }
        assert_eq!(j.position, 1, "the second round is for the next station");

        // The dots are on the frame, in the color of the LEDs. Over all the displays
        // there is one long matrix; with `layout: each`, one on each display.
        let lit = |f: &[u8], x0: usize, x1: usize| -> usize {
            (0..540usize).flat_map(|y| (x0..x1).map(move |x| (y, x))).filter(|&(y, x)| f[(y * 5760 + x) * 4 + 2] > 200).count()
        };
        let mut one = Jr313::new(canvas, &config(&font), bpm.clone()).unwrap();
        assert_eq!(one.origins.len(), 1);
        assert!(one.cols > 250, "one display of {} columns spans the canvas", one.cols);
        one.render(&mut frame); // the station name is fixed and centered
        assert!(lit(&frame, 2000, 3800) > 300, "the name is in the middle of the canvas");
        assert_eq!(lit(&frame, 0, 1000), 0, "and not at the left end");

        let each_cfg = Jr313Config { layout: "each".into(), ..config(&font) };
        let mut each = Jr313::new(canvas, &each_cfg, bpm.clone()).unwrap();
        assert_eq!(each.origins.len(), 3);
        each.render(&mut frame);
        for panel in 0..3 {
            assert!(lit(&frame, panel * 1920, (panel + 1) * 1920) > 300, "display {panel} shows the name");
        }
        let mut j = Jr313::new(canvas, &config(&font), bpm.clone()).unwrap();

        // "ただいま 128 BPM" and "ただいま --- BPM" fit on the display, so they stand still.
        for v in [0, crate::train::encode_bpm(128.0), crate::train::encode_bpm(999.0)] {
            bpm.store(v, Ordering::Relaxed);
            let w = j.bpm_message().w;
            assert!(w <= j.cols, "the BPM message is {w} columns, the display {}", j.cols);
        }

        // The BPM message follows the BPM.
        let bpm_step = j.steps.iter().position(|s| matches!(s.step, Step::Bpm)).unwrap();
        let start: i64 = j.steps[..bpm_step].iter().map(|s| s.frames).sum();
        let mut a = vec![0u8; canvas.frame_size()];
        let mut b = a.clone();
        j.frame_jump(start + 2);
        j.render(&mut a);
        bpm.store(crate::train::encode_bpm(128.0), Ordering::Relaxed);
        j.frame_jump(start + 2);
        j.render(&mut b);
        assert_ne!(a, b, "the BPM is shown");

        if let Ok(path) = std::env::var("JR313_PREVIEW_OUT") {
            let mut j = Jr313::new(canvas, &config(&font), bpm.clone()).unwrap();
            let mut at = 0;
            let mut n = 0;
            for (i, s) in j.steps.iter().map(|s| s.frames).collect::<Vec<_>>().into_iter().enumerate() {
                let mid = at + s / 2;
                j.frame_jump(mid);
                j.render(&mut frame);
                let mut jpg = Vec::new();
                let rgb: Vec<u8> = frame.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
                jpeg_encoder::Encoder::new(&mut jpg, 90).encode(&rgb, 5760, 540, jpeg_encoder::ColorType::Rgb).unwrap();
                std::fs::write(format!("{path}.{i}.jpg"), jpg).unwrap();
                at += s;
                n += 1;
            }
            eprintln!("wrote {n} previews");
        }
    }
}

#[cfg(test)]
impl Jr313 {
    /// Puts the display `frame` frames into the round it is in.
    fn frame_jump(&mut self, frame: i64) {
        let mut left = frame;
        self.step = 0;
        while self.step + 1 < self.steps.len() && left >= self.steps[self.step].frames {
            left -= self.steps[self.step].frames;
            self.step += 1;
        }
        self.step_frame = left;
    }
}
