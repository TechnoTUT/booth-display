//! Train interior display: a destination indicator in the style of a Japanese
//! commuter train (car number, service type and destination badges, the next
//! station, a scrolling English ticker). Where the train shows its speed, this
//! shows the BPM of the tempo master deck, which the controller reads from
//! plmux and hands over through a [`BpmHandle`].
//!
//! The canvas is laid out as three panel-wide groups so that no element
//! straddles a bezel: the car number and the no-smoking mark on the left, the
//! type, destination and next station in the middle, the BPM and the ticker on
//! the right. Everything static is drawn once; a frame only blits the BPM
//! digits (redrawn when the rounded value changes) and the scrolled ticker.

#![allow(clippy::too_many_arguments)] // drawing calls take their geometry and colors

use crate::config::{Canvas, TrainConfig};
use fontdue::{Font, FontSettings};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// The BPM to show, times 100. 0 means there is none (no master deck, or no
/// connection to plmux), shown as `---`.
pub type BpmHandle = Arc<AtomicU32>;

pub fn encode_bpm(bpm: f64) -> u32 {
    if bpm.is_finite() && bpm > 0.0 {
        (bpm * 100.0).round().min(u32::MAX as f64) as u32
    } else {
        0
    }
}

pub(crate) type Rgb = [u8; 3];

const NAVY: Rgb = [30, 44, 98];
pub(crate) const BLACK: Rgb = [8, 8, 10];
pub(crate) const WHITE: Rgb = [243, 243, 246];
pub(crate) const INK: Rgb = [24, 30, 56];
const GRAY: Rgb = [118, 122, 152];
const LED_BOX: Rgb = [38, 20, 18];
const LED_ON: Rgb = [255, 44, 28];
const LED_OFF: Rgb = [78, 30, 24];
const RED: Rgb = [200, 30, 36];
const LIME: Rgb = [150, 190, 60];
const TILE: Rgb = [170, 172, 178];
pub(crate) const PROHIBIT: Rgb = [200, 42, 54];
const CREAM: Rgb = [236, 233, 216];
const DEFAULT_KIND: Rgb = [243, 243, 246];
const DEFAULT_STATION: Rgb = [200, 32, 42];
const SUFFIX: Rgb = [62, 72, 160];
const DARK_TEXT: Rgb = [60, 60, 66];

/// Ticker speed in pixels per frame.
const TICKER_SPEED: i64 = 6;

/// A BGR0 canvas to draw on.
pub(crate) struct Surface<'a> {
    pub(crate) buf: &'a mut [u8],
    pub(crate) w: usize,
    pub(crate) h: usize,
}

impl Surface<'_> {
    pub(crate) fn blend(&mut self, x: i64, y: i64, c: Rgb, a: f64) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h || a <= 0.0 {
            return;
        }
        let i = (y as usize * self.w + x as usize) * 4;
        let a = a.min(1.0);
        for (k, ch) in [c[2], c[1], c[0]].into_iter().enumerate() {
            let d = self.buf[i + k] as f64;
            self.buf[i + k] = (d + (ch as f64 - d) * a).round() as u8;
        }
    }

    pub(crate) fn fill(&mut self, c: Rgb) {
        for px in self.buf.chunks_exact_mut(4) {
            px.copy_from_slice(&[c[2], c[1], c[0], 0]);
        }
    }

    /// An anti-aliased rounded rectangle.
    pub(crate) fn rrect(&mut self, x: f64, y: f64, w: f64, h: f64, r: f64, c: Rgb) {
        let r = r.min(w / 2.0).min(h / 2.0);
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        for py in (y.floor() as i64)..((y + h).ceil() as i64) {
            for px in (x.floor() as i64)..((x + w).ceil() as i64) {
                let dx = ((px as f64 + 0.5 - cx).abs() - (w / 2.0 - r)).max(0.0);
                let dy = ((py as f64 + 0.5 - cy).abs() - (h / 2.0 - r)).max(0.0);
                self.blend(px, py, c, 0.5 - (dx.hypot(dy) - r));
            }
        }
    }

    pub(crate) fn disc(&mut self, cx: f64, cy: f64, r: f64, c: Rgb) {
        for py in (cy - r - 1.0) as i64..=(cy + r + 1.0) as i64 {
            for px in (cx - r - 1.0) as i64..=(cx + r + 1.0) as i64 {
                let d = (px as f64 + 0.5 - cx).hypot(py as f64 + 0.5 - cy);
                self.blend(px, py, c, 0.5 - (d - r));
            }
        }
    }

    /// A filled polygon, anti-aliased with 3x3 samples per pixel.
    pub(crate) fn polygon(&mut self, pts: &[(f64, f64)], c: Rgb) {
        let (x0, x1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
        let (y0, y1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
        for py in y0.floor() as i64..=y1.ceil() as i64 {
            for px in x0.floor() as i64..=x1.ceil() as i64 {
                let hits = (0..9)
                    .filter(|k| point_in_poly(px as f64 + (k % 3) as f64 / 3.0 + 0.17, py as f64 + (k / 3) as f64 / 3.0 + 0.17, pts))
                    .count();
                self.blend(px, py, c, hits as f64 / 9.0);
            }
        }
    }

    pub(crate) fn ring(&mut self, cx: f64, cy: f64, radius: f64, thick: f64, c: Rgb) {
        let r = (radius + thick).ceil() as i64;
        for py in (cy as i64 - r)..=(cy as i64 + r) {
            for px in (cx as i64 - r)..=(cx as i64 + r) {
                let d = (px as f64 + 0.5 - cx).hypot(py as f64 + 0.5 - cy);
                self.blend(px, py, c, 0.5 - ((d - radius).abs() - thick / 2.0));
            }
        }
    }

    pub(crate) fn line(&mut self, (x0, y0): (f64, f64), (x1, y1): (f64, f64), thick: f64, c: Rgb) {
        let (len2, pad) = ((x1 - x0).powi(2) + (y1 - y0).powi(2), thick.ceil() as i64 + 1);
        for py in (y0.min(y1) as i64 - pad)..=(y0.max(y1) as i64 + pad) {
            for px in (x0.min(x1) as i64 - pad)..=(x0.max(x1) as i64 + pad) {
                let (qx, qy) = (px as f64 + 0.5, py as f64 + 0.5);
                let t = (((qx - x0) * (x1 - x0) + (qy - y0) * (y1 - y0)) / len2).clamp(0.0, 1.0);
                let d = (qx - (x0 + t * (x1 - x0))).hypot(qy - (y0 + t * (y1 - y0)));
                self.blend(px, py, c, 0.5 - (d - thick / 2.0));
            }
        }
    }
}

pub(crate) struct Glyph {
    pub(crate) xmin: i32,
    pub(crate) ymin: i32,
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) advance: f32,
    pub(crate) coverage: Vec<u8>,
}

/// Text drawing with one font. Glyphs can be squeezed horizontally, as the
/// narrow letters of a train's LED sign are, to fit a badge.
pub(crate) struct Typeset {
    pub(crate) font: Arc<Font>,
    pub(crate) cache: HashMap<(char, u32), Arc<Glyph>>,
}

impl Typeset {
    pub(crate) fn glyph(&mut self, ch: char, size: f32) -> Arc<Glyph> {
        let font = &self.font;
        self.cache
            .entry((ch, size.round() as u32))
            .or_insert_with(|| {
                let (m, coverage) = font.rasterize(ch, size);
                Arc::new(Glyph { xmin: m.xmin, ymin: m.ymin, w: m.width, h: m.height, advance: m.advance_width, coverage })
            })
            .clone()
    }

    pub(crate) fn width(&mut self, text: &str, size: f32) -> f32 {
        text.chars().map(|c| self.glyph(c, size).advance).sum()
    }

    /// Draws `text` with its left edge at `x` and baseline at `base`.
    pub(crate) fn draw(&mut self, s: &mut Surface, text: &str, x: f64, base: f64, size: f32, xs: f64, c: Rgb) -> f64 {
        let mut pen = x;
        for ch in text.chars() {
            let g = self.glyph(ch, size);
            self.blit(s, &g, pen, base, xs, c);
            pen += g.advance as f64 * xs;
        }
        pen - x
    }

    /// Draws `text` with every glyph centered in a cell of fixed width.
    pub(crate) fn draw_mono(&mut self, s: &mut Surface, text: &str, x: f64, base: f64, size: f32, cell: f64, c: Rgb) {
        for (i, ch) in text.chars().enumerate() {
            let g = self.glyph(ch, size);
            let left = x + i as f64 * cell + (cell - g.advance as f64) / 2.0;
            self.blit(s, &g, left, base, 1.0, c);
        }
    }

    pub(crate) fn blit(&self, s: &mut Surface, g: &Glyph, pen: f64, base: f64, xs: f64, c: Rgb) {
        if g.w == 0 || g.h == 0 {
            return;
        }
        let left = pen + g.xmin as f64 * xs;
        let top = (base - g.ymin as f64 - g.h as f64).round() as i64;
        let dw = (g.w as f64 * xs).ceil().max(1.0) as i64;
        for dx in 0..dw {
            // Linear sampling at the squeezed position.
            let sx = ((dx as f64 + 0.5) / xs - 0.5).clamp(0.0, g.w as f64 - 1.0);
            let (i0, f) = (sx.floor() as usize, sx.fract());
            let i1 = (i0 + 1).min(g.w - 1);
            for row in 0..g.h {
                let v = g.coverage[row * g.w + i0] as f64 * (1.0 - f) + g.coverage[row * g.w + i1] as f64 * f;
                s.blend(left.round() as i64 + dx, top + row as i64, c, v / 255.0);
            }
        }
    }

    /// Draws `text` centered in a box, squeezed to fit when it is too wide.
    pub(crate) fn draw_fit(&mut self, s: &mut Surface, text: &str, rect: (f64, f64, f64, f64), size: f32, c: Rgb) {
        self.draw_fit_aligned(s, text, rect, size, c, true);
    }

    /// Like `draw_fit`, at the left edge of the box when `center` is false.
    pub(crate) fn draw_fit_aligned(&mut self, s: &mut Surface, text: &str, (x, y, w, h): (f64, f64, f64, f64), size: f32, c: Rgb, center: bool) -> f64 {
        let mut size = size;
        let mut natural = self.width(text, size) as f64;
        let mut xs = 1.0;
        if natural > w {
            // Squeeze the letters, as the narrow type of a train's sign is,
            // down to 60%; beyond that make them smaller.
            let ratio = w / natural;
            if ratio >= 0.6 {
                xs = ratio;
            } else {
                xs = 0.6;
                size *= (ratio / 0.6) as f32;
                natural = self.width(text, size) as f64;
            }
        }
        let shown = natural * xs;
        // Kana and kanji sit about 0.38 em above the baseline at their center.
        let base = y + h / 2.0 + size as f64 * 0.38;
        self.draw(s, text, if center { x + (w - shown) / 2.0 } else { x }, base, size, xs, c);
        shown
    }
}

/// The shape of each digit, as segments a (top), b, c (right, top to bottom),
/// d (bottom), e, f (left, bottom to top), g (middle) in bits 0 to 6.
const SEGMENTS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
const DASH: u8 = 0x40;

/// The three digit cells for a BPM: the rounded value without leading zeros,
/// or dashes when there is none.
fn digit_cells(bpm_x100: u32) -> [u8; 3] {
    if bpm_x100 == 0 {
        return [DASH; 3];
    }
    let v = ((bpm_x100 + 50) / 100).min(999);
    let digits = [v / 100, v / 10 % 10, v % 10];
    let lead = if v >= 100 { 0 } else if v >= 10 { 1 } else { 2 };
    std::array::from_fn(|i| if i < lead { 0 } else { SEGMENTS[digits[i] as usize] })
}

pub(crate) fn point_in_poly(px: f64, py: f64, poly: &[(f64, f64)]) -> bool {
    let mut inside = false;
    for i in 0..poly.len() {
        let (p1, p2) = (poly[i], poly[(i + 1) % poly.len()]);
        if (p1.1 > py) != (p2.1 > py) && px < (p2.0 - p1.0) * (py - p1.1) / (p2.1 - p1.1) + p1.0 {
            inside = !inside;
        }
    }
    inside
}

/// The polygon of segment `n` (0 = a .. 6 = g) in a digit cell of `w` x `h`
/// with segments `t` thick.
fn segment(n: usize, w: f64, h: f64, t: f64) -> Vec<(f64, f64)> {
    let (m, hh) = (t * 0.5, t * 0.5);
    let bar_h = |y: f64| vec![(m, y), (m + hh, y - hh), (w - m - hh, y - hh), (w - m, y), (w - m - hh, y + hh), (m + hh, y + hh)];
    let bar_v = |x: f64, y0: f64, y1: f64| vec![(x, y0), (x + hh, y0 + hh), (x + hh, y1 - hh), (x, y1), (x - hh, y1 - hh), (x - hh, y0 + hh)];
    let (top, mid, bot) = (t, h / 2.0, h - t);
    match n {
        0 => bar_h(top),
        1 => bar_v(w - t, top + 2.0, mid - 2.0),
        2 => bar_v(w - t, mid + 2.0, bot - 2.0),
        3 => bar_h(bot),
        4 => bar_v(t, mid + 2.0, bot - 2.0),
        5 => bar_v(t, top + 2.0, mid - 2.0),
        _ => bar_h(mid),
    }
}

struct Digits {
    x: usize,
    y: usize,
    box_w: usize,
    box_h: usize,
    cell_w: f64,
    cell_h: f64,
    pad: f64,
    gap: f64,
    thick: f64,
}

impl Digits {
    /// Renders the digit box for `cells` (BGR0, `box_w` x `box_h`).
    fn render(&self, cells: [u8; 3]) -> Vec<u8> {
        let mut buf = vec![0u8; self.box_w * self.box_h * 4];
        let mut s = Surface { buf: &mut buf, w: self.box_w, h: self.box_h };
        s.fill(LED_BOX);
        for (i, lit) in cells.into_iter().enumerate() {
            let ox = self.pad + i as f64 * (self.cell_w + self.gap);
            let oy = (self.box_h as f64 - self.cell_h) / 2.0;
            for n in 0..7 {
                let poly = segment(n, self.cell_w, self.cell_h, self.thick);
                let on = lit >> n & 1 == 1;
                let c = if on { LED_ON } else { LED_OFF };
                let (x0, x1) = (ox as i64, (ox + self.cell_w).ceil() as i64);
                let (y0, y1) = (oy as i64, (oy + self.cell_h).ceil() as i64);
                for py in y0..y1 {
                    for px in x0..x1 {
                        // 3x3 samples per pixel.
                        let hits = (0..9)
                            .filter(|k| {
                                let (qx, qy) = (px as f64 - ox + (k % 3) as f64 / 3.0 + 0.17, py as f64 - oy + (k / 3) as f64 / 3.0 + 0.17);
                                point_in_poly(qx, qy, &poly)
                            })
                            .count();
                        s.blend(px, py, c, hits as f64 / 9.0);
                    }
                }
            }
        }
        buf
    }
}

struct Ticker {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    text_w: usize,
    /// The whole text on the ticker's background (BGR0, `text_w` x `h`).
    bits: Vec<u8>,
}

pub struct Train {
    w: usize,
    h: usize,
    /// The static picture in each script: kanji, hiragana, English.
    layers: Vec<Vec<u8>>,
    cycle_frames: i64,
    digits: Digits,
    digit_cells: [u8; 3],
    digit_layer: Vec<u8>,
    ticker: Ticker,
    bpm: BpmHandle,
    frame_idx: i64,
}

/// Where to look for a Japanese font when `font_path` is not set.
pub const DEFAULT_FONT_PATHS: &[&str] = &[
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Bold.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
    "/usr/share/fonts/truetype/fonts-japanese-gothic.ttf",
];

/// The last font loaded: parsing a full CJK font takes most of a second, and
/// the display is rebuilt whenever the configuration is applied.
static FONT_CACHE: Mutex<Option<(String, Arc<Font>)>> = Mutex::new(None);

pub(crate) fn load_font(path: &str) -> anyhow::Result<Arc<Font>> {
    let path = if path.is_empty() {
        DEFAULT_FONT_PATHS.iter().find(|p| std::path::Path::new(p).exists()).copied().ok_or_else(|| {
            anyhow::anyhow!("no Japanese font found: install fonts-noto-cjk or set train.font_path in config.yaml")
        })?
    } else {
        path
    };
    if let Some((cached, font)) = FONT_CACHE.lock().unwrap().as_ref() {
        if cached == path {
            return Ok(font.clone());
        }
    }
    let data = std::fs::read(path).map_err(|e| anyhow::anyhow!("cannot read the train display font {path}: {e}"))?;
    let font = Font::from_bytes(data, FontSettings::default())
        .map_err(|e| anyhow::anyhow!("cannot parse the train display font {path}: {e}"))?;
    let font = Arc::new(font);
    *FONT_CACHE.lock().unwrap() = Some((path.to_string(), font.clone()));
    Ok(font)
}

/// Where the ticker text runs, and how it is set.
struct TickerPlace {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    size: f32,
    cell: f64,
}

/// The scripts the display cycles through.
const SCRIPTS: usize = 3;

/// `#rrggbb` to a color; anything else is `default`.
pub(crate) fn parse_color(text: &str, default: Rgb) -> Rgb {
    let hex = text.trim().trim_start_matches('#');
    match (hex.len(), u32::from_str_radix(hex, 16)) {
        (6, Ok(v)) => [(v >> 16) as u8, (v >> 8) as u8, v as u8],
        _ => default,
    }
}

/// White text on a dark background, dark text on a light one.
pub(crate) fn text_on(bg: Rgb) -> Rgb {
    let luma = 0.299 * bg[0] as f64 + 0.587 * bg[1] as f64 + 0.114 * bg[2] as f64;
    if luma > 150.0 {
        INK
    } else {
        WHITE
    }
}

pub(crate) fn lighten(c: Rgb, by: u8) -> Rgb {
    c.map(|v| v.saturating_add(by))
}

/// The no-smoking mark on a gray tile: a black cigarette and wisps of smoke
/// under a red ring and slash. `k` is canvas pixels per reference pixel.
fn no_smoking(s: &mut Surface, x: f64, y: f64, w: f64, h: f64, k: f64) {
    s.rrect(x, y, w, h, 4.0 * k, TILE);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    // Smoke: two thin wisps that sway and widen as they rise from the tip.
    for (start, sway, height, thick) in [(10.0, 4.0, 24.0, 1.8), (14.0, 3.0, 17.0, 1.4)] {
        let point = |t: f64| (cx + (start + sway * t * (t * 7.0).sin()) * k, cy + (1.0 - height * t) * k);
        let mut prev = point(0.0);
        for i in 1..=24 {
            let next = point(i as f64 / 24.0);
            s.line(prev, next, thick * k, [112, 108, 112]);
            prev = next;
        }
    }
    // The cigarette, in black only.
    s.line((cx - 19.0 * k, cy + 5.0 * k), (cx + 12.0 * k, cy + 2.0 * k), 3.4 * k, [30, 28, 30]);
    s.ring(cx, cy, 33.0 * k, 3.6 * k, PROHIBIT);
    s.line((cx - 22.0 * k, cy - 22.0 * k), (cx + 22.0 * k, cy + 22.0 * k), 3.6 * k, PROHIBIT);
}

/// The toilet pictogram: a woman and a man on a gray tile.
fn toilet(s: &mut Surface, x: f64, y: f64, w: f64, h: f64, k: f64) {
    s.rrect(x, y, w, h, 4.0 * k, TILE);
    let red = [214, 44, 58];
    let slate = [46, 58, 96];
    let (wx, mx, top) = (x + 17.0 * k, x + 45.0 * k, y + 5.0 * k);
    // The woman: head, dress, arms, legs.
    s.disc(wx, top + 7.0 * k, 5.2 * k, red);
    s.polygon(&[(wx - 4.5 * k, top + 15.0 * k), (wx + 4.5 * k, top + 15.0 * k), (wx + 10.0 * k, top + 37.0 * k), (wx - 10.0 * k, top + 37.0 * k)], red);
    s.line((wx - 5.0 * k, top + 16.0 * k), (wx - 8.0 * k, top + 30.0 * k), 2.6 * k, red);
    s.line((wx + 5.0 * k, top + 16.0 * k), (wx + 8.0 * k, top + 30.0 * k), 2.6 * k, red);
    s.line((wx - 2.8 * k, top + 37.0 * k), (wx - 2.8 * k, top + 52.0 * k), 3.6 * k, red);
    s.line((wx + 2.8 * k, top + 37.0 * k), (wx + 2.8 * k, top + 52.0 * k), 3.6 * k, red);
    // The man.
    s.disc(mx, top + 7.0 * k, 5.2 * k, slate);
    s.polygon(&[(mx - 6.5 * k, top + 15.0 * k), (mx + 6.5 * k, top + 15.0 * k), (mx + 6.5 * k, top + 34.0 * k), (mx - 6.5 * k, top + 34.0 * k)], slate);
    s.line((mx - 8.8 * k, top + 16.0 * k), (mx - 8.8 * k, top + 33.0 * k), 2.8 * k, slate);
    s.line((mx + 8.8 * k, top + 16.0 * k), (mx + 8.8 * k, top + 33.0 * k), 2.8 * k, slate);
    s.line((mx - 2.8 * k, top + 34.0 * k), (mx - 2.8 * k, top + 52.0 * k), 3.8 * k, slate);
    s.line((mx + 2.8 * k, top + 34.0 * k), (mx + 2.8 * k, top + 52.0 * k), 3.8 * k, slate);
}

/// Draws everything that does not move, in script `lang`, and returns where
/// the BPM digits and the ticker go. The layout traces the reference photo, in
/// which the sign is 172 pixels high (k canvas pixels per such pixel), in
/// three panel-wide groups.
fn draw_scene(ts: &mut Typeset, s: &mut Surface, cfg: &TrainConfig, lang: usize) -> (Digits, TickerPlace) {
    let (w, h) = (s.w, s.h);
    s.fill(NAVY);
    let k = h as f64 / 172.0;
    let pw = w as f64 / 3.0;
    let margin = pw * 0.05;
    let kind_color = parse_color(&cfg.kind_color, DEFAULT_KIND);
    let station_color = parse_color(&cfg.station_color, DEFAULT_STATION);
    let destination_color = parse_color(&cfg.destination_color, DEFAULT_STATION);

    // Left: the car number, the no-smoking mark and the toilet pictogram.
    {
        let toilet_car = !cfg.toilet_car.is_empty();
        let group = if toilet_car { 321.0 } else { 217.0 } * k;
        let x0 = (pw - group) / 2.0;
        let (car_w, car_h) = (60.0 * k, 82.0 * k);
        s.rrect(x0, 44.0 * k, car_w, car_h, 2.0 * k, CREAM);
        ts.draw_fit(s, &cfg.car, (x0, 44.0 * k, car_w, car_h), (66.0 * k / 0.73) as f32, [58, 54, 50]);
        ts.draw(s, "号車", x0 + 63.0 * k, 149.0 * k, (27.0 * k) as f32, 1.0, LIME);
        no_smoking(s, x0 + 125.0 * k, 44.0 * k, 91.5 * k, 87.0 * k, k);
        if toilet_car {
            let tx = x0 + 258.0 * k;
            s.rrect(tx, 28.0 * k, 30.0 * k, 30.0 * k, 2.0 * k, CREAM);
            ts.draw_fit(s, &cfg.toilet_car, (tx, 28.0 * k, 30.0 * k, 30.0 * k), (24.0 * k) as f32, [58, 54, 50]);
            ts.draw(s, "号車", tx + 32.0 * k, 46.0 * k, (9.0 * k) as f32, 1.0, LIME);
            toilet(s, tx, 64.0 * k, 62.0 * k, 65.0 * k, k);
            s.rrect(tx + 18.0 * k, 137.0 * k, 25.0 * k, 9.0 * k, 4.0 * k, BLACK);
        }
    }

    // Middle: service type, destination, next station. The shapes run on to
    // the right-hand column; the text stays within the middle panel.
    let rx = 2.0 * pw + margin;
    let text_end = 2.0 * pw - margin;
    {
        let x0 = pw + margin;
        let (row1, row1_h) = (35.0 * k, 46.0 * k);
        let type_w = 139.0 * k;
        let (fill, text) = (kind_color, text_on(kind_color));
        if text == WHITE {
            s.rrect(x0, row1, type_w, row1_h, 5.0 * k, lighten(fill, 45));
            s.rrect(x0 + 1.5 * k, row1 + 1.5 * k, type_w - 3.0 * k, row1_h - 3.0 * k, 4.0 * k, fill);
        } else {
            s.rrect(x0, row1, type_w, row1_h, 5.0 * k, fill);
        }
        ts.draw_fit(s, cfg.kind.get(lang), (x0 + 4.0 * k, row1, type_w - 8.0 * k, row1_h), (30.0 * k) as f32, text);

        let dx = x0 + type_w + 3.0 * k;
        s.rrect(dx, row1, rx - dx, row1_h, 5.0 * k, WHITE);
        let prefix = if lang == 2 { cfg.destination_prefix.english.as_str() } else { cfg.destination_prefix.get(lang) };
        let has_code = !(cfg.destination_code.is_empty() && cfg.destination_number.is_empty());
        let zone = if has_code || !prefix.is_empty() { 36.0 * k } else { 8.0 * k };
        if !prefix.is_empty() {
            ts.draw(s, prefix, dx + 6.0 * k, row1 + 13.0 * k, (9.0 * k) as f32, 1.0, [120, 120, 134]);
        }
        if has_code {
            let (bx, by, bw, bh) = (dx + 4.0 * k, row1 + 16.0 * k, 28.0 * k, 26.0 * k);
            s.rrect(bx, by, bw, bh, 3.0 * k, destination_color);
            s.rrect(bx + 1.0 * k, by + bh / 2.0, bw - 2.0 * k, bh / 2.0 - 1.0 * k, 2.0 * k, WHITE);
            ts.draw_fit(s, &cfg.destination_code, (bx, by, bw, bh / 2.0), (8.0 * k) as f32, WHITE);
            ts.draw_fit(s, &cfg.destination_number, (bx, by + bh / 2.0, bw, bh / 2.0), (9.0 * k) as f32, INK);
        }
        // English has no suffix, so it must not fall back to the kanji one.
        let suffix = if lang == 2 { cfg.destination_suffix.english.as_str() } else { cfg.destination_suffix.get(lang) };
        let suffix_w = if suffix.is_empty() { 0.0 } else { ts.width(suffix, (22.0 * k) as f32) as f64 + 8.0 * k };
        let tx = dx + zone;
        let shown = ts.draw_fit_aligned(s, cfg.destination.get(lang), (tx, row1, text_end - tx - suffix_w, row1_h), (38.0 * k) as f32, INK, false);
        if suffix_w > 0.0 {
            ts.draw(s, suffix, tx + shown + 8.0 * k, row1 + row1_h - 10.0 * k, (22.0 * k) as f32, 1.0, SUFFIX);
        }

        // The next station, on the black strip of the sign.
        let (strip, strip_h) = (82.0 * k, 68.0 * k);
        s.rrect(x0 - 5.0 * k, strip, rx - x0 + 5.0 * k, strip_h, 0.0, BLACK);
        let label = cfg.next_label.get(lang);
        let label_size = (32.0 * k) as f32;
        let label_w = ts.width(label, label_size) as f64;
        ts.draw(s, label, x0, strip + strip_h / 2.0 + label_size as f64 * 0.36, label_size, 1.0, WHITE);
        let bx = x0 + label_w + 6.0 * k;
        let (by, bw, bh) = (95.0 * k, 40.0 * k, 39.0 * k);
        s.rrect(bx, by, bw, bh, 4.0 * k, [226, 228, 226]);
        s.rrect(bx, by, bw, bh * 0.52, 4.0 * k, station_color);
        s.rrect(bx, by + bh * 0.26, bw, bh * 0.26, 0.0, station_color);
        ts.draw_fit(s, &cfg.station_code, (bx, by, bw, bh * 0.52), (15.0 * k) as f32, WHITE);
        ts.draw_fit(s, &cfg.station_number, (bx, by + bh * 0.52, bw, bh * 0.48), (16.0 * k) as f32, INK);
        let sx = bx + bw + 6.0 * k;
        ts.draw_fit_aligned(s, cfg.station.get(lang), (sx, strip, text_end - sx, strip_h), (52.0 * k) as f32, WHITE, false);
    }

    // Right: the BPM where the speed would be, and the ticker.
    let rw = pw - 2.0 * margin;
    let (head_y, head_h) = (39.0 * k, 26.0 * k);
    s.rrect(rx, head_y, rw, head_h, 3.0 * k, GRAY);
    ts.draw(s, "ただいま", rx + 8.0 * k, head_y + head_h * 0.74, (15.0 * k) as f32, 1.0, WHITE);
    let unit_size = (16.0 * k) as f32;
    let unit_w = ts.width("BPM", unit_size) as f64;
    ts.draw(s, "BPM", rx + rw - unit_w - 8.0 * k, head_y + head_h * 0.76, unit_size, 1.0, WHITE);
    let box_h = head_h - 3.0 * k;
    let (cell_w, cell_h) = (box_h * 0.5, box_h * 0.8);
    let (pad, gap) = (box_h * 0.15, box_h * 0.1);
    let box_w = pad * 2.0 + cell_w * 3.0 + gap * 2.0;
    let digits = Digits {
        x: (rx + rw - unit_w - 16.0 * k - box_w) as usize,
        y: (head_y + 1.5 * k) as usize,
        box_w: box_w as usize,
        box_h: box_h as usize,
        cell_w,
        cell_h,
        pad,
        gap,
        thick: cell_w * 0.2,
    };

    let (tick_y, tick_h) = (66.0 * k, 87.0 * k);
    s.rrect(rx, tick_y, rw, tick_h, 2.0 * k, [250, 250, 252]);
    let inset = 3.0 * k;
    let place = TickerPlace {
        x: (rx + inset) as usize,
        y: (tick_y + inset) as usize,
        w: (rw - 2.0 * inset) as usize,
        h: (tick_h - 2.0 * inset) as usize,
        size: (tick_h * 0.7) as f32,
        cell: tick_h * 0.44,
    };
    (digits, place)
}

impl Train {
    pub fn new(canvas: Canvas, cfg: &TrainConfig, bpm: BpmHandle) -> anyhow::Result<Self> {
        let font = load_font(&cfg.font_path)?;
        let mut ts = Typeset { font, cache: HashMap::new() };
        let (w, h) = (canvas.width, canvas.height);

        let mut layers = Vec::with_capacity(SCRIPTS);
        let mut geometry = None;
        for lang in 0..SCRIPTS {
            let mut base = vec![0u8; w * h * 4];
            let mut s = Surface { buf: &mut base, w, h };
            let g = draw_scene(&mut ts, &mut s, cfg, lang);
            geometry.get_or_insert(g);
            layers.push(base);
        }
        let (digits, place) = geometry.expect("at least one script");

        let text_w = (place.cell * cfg.ticker.chars().count() as f64).ceil() as usize;
        let (tw, th) = (text_w.max(1), place.h);
        let mut bits = vec![0u8; tw * th * 4];
        {
            let mut t = Surface { buf: &mut bits, w: tw, h: th };
            t.fill([250, 250, 252]);
            ts.draw_mono(&mut t, &cfg.ticker, 0.0, th as f64 * 0.74, place.size, place.cell, DARK_TEXT);
        }
        let ticker = Ticker { x: place.x, y: place.y, w: place.w, h: th, text_w: tw, bits };

        let cells = digit_cells(bpm.load(Ordering::Relaxed));
        let digit_layer = digits.render(cells);
        let cycle_frames = ((cfg.cycle_sec.max(0.5) * canvas.fps as f64) as i64).max(1);
        Ok(Self { w, h, layers, cycle_frames, digits, digit_cells: cells, digit_layer, ticker, bpm, frame_idx: 0 })
    }

    /// Writes the next frame into `frame` (width*height*4 bytes).
    pub fn render(&mut self, frame: &mut [u8]) {
        let phase = (self.frame_idx / self.cycle_frames) as usize % SCRIPTS;
        let base = &self.layers[phase];
        if frame.len() < base.len() {
            return;
        }
        frame[..base.len()].copy_from_slice(base);

        let cells = digit_cells(self.bpm.load(Ordering::Relaxed));
        if cells != self.digit_cells {
            self.digit_cells = cells;
            self.digit_layer = self.digits.render(cells);
        }
        let d = &self.digits;
        for row in 0..d.box_h.min(self.h.saturating_sub(d.y)) {
            let dst = ((d.y + row) * self.w + d.x) * 4;
            frame[dst..dst + d.box_w * 4].copy_from_slice(&self.digit_layer[row * d.box_w * 4..(row + 1) * d.box_w * 4]);
        }

        // The text enters from the right edge and leaves at the left.
        let t = &self.ticker;
        let cycle = (t.w + t.text_w) as i64;
        let offset = (self.frame_idx * TICKER_SPEED) % cycle;
        self.frame_idx += 1;
        for row in 0..t.h.min(self.h.saturating_sub(t.y)) {
            for x in 0..t.w {
                let src = x as i64 + offset - t.w as i64;
                if src < 0 || src >= t.text_w as i64 {
                    continue;
                }
                let (s, dst) = ((row * t.text_w + src as usize) * 4, ((t.y + row) * self.w + t.x + x) * 4);
                frame[dst..dst + 4].copy_from_slice(&t.bits[s..s + 4]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_show_the_rounded_bpm_without_leading_zeros() {
        let seg = |d: usize| SEGMENTS[d];
        assert_eq!(digit_cells(17_600), [seg(1), seg(7), seg(6)]);
        assert_eq!(digit_cells(12_849), [seg(1), seg(2), seg(8)]);
        assert_eq!(digit_cells(12_850), [seg(1), seg(2), seg(9)]);
        assert_eq!(digit_cells(900), [0, 0, seg(9)]);
        assert_eq!(digit_cells(9_000), [0, seg(9), seg(0)]);
        assert_eq!(digit_cells(4_500), [0, seg(4), seg(5)]);
        assert_eq!(digit_cells(1_234_500), [seg(9), seg(9), seg(9)]);
        assert_eq!(digit_cells(0), [DASH; 3], "no BPM shows dashes");
    }

    #[test]
    fn bpm_is_encoded_in_hundredths() {
        assert_eq!(encode_bpm(128.0), 12_800);
        assert_eq!(encode_bpm(127.995), 12_800);
        assert_eq!(encode_bpm(0.0), 0);
        assert_eq!(encode_bpm(-3.0), 0);
        assert_eq!(encode_bpm(f64::NAN), 0);
    }

    /// A Japanese font for the render tests: TRAIN_TEST_FONT, or the system's.
    fn test_font() -> Option<String> {
        if let Ok(p) = std::env::var("TRAIN_TEST_FONT") {
            return Some(p);
        }
        DEFAULT_FONT_PATHS.iter().find(|p| std::path::Path::new(p).exists()).map(|p| p.to_string())
    }

    fn config(font: &str) -> TrainConfig {
        TrainConfig { font_path: font.into(), ..Default::default() }
    }

    #[test]
    fn missing_font_is_an_error() {
        let canvas = Canvas { width: 960, height: 90, fps: 30 };
        let cfg = config("/nonexistent/font.ttf");
        let err = Train::new(canvas, &cfg, BpmHandle::default()).err().expect("no font");
        assert!(err.to_string().contains("/nonexistent/font.ttf"), "{err}");
    }

    #[test]
    fn renders_the_bpm_and_scrolls_the_ticker() {
        let Some(font) = test_font() else {
            eprintln!("skipping: no Japanese font (set TRAIN_TEST_FONT)");
            return;
        };
        let canvas = Canvas { width: 5760, height: 540, fps: 30 };
        let bpm = BpmHandle::default();
        let started = std::time::Instant::now();
        let mut train = Train::new(canvas, &config(&font), bpm.clone()).unwrap();
        eprintln!("Train::new took {:?} with {font}", started.elapsed());
        let mut a = vec![0u8; canvas.frame_size()];
        let mut b = a.clone();

        train.render(&mut a);
        train.render(&mut b);
        let ticker = &train.ticker;
        let region = |f: &[u8]| -> Vec<u8> {
            (ticker.y..ticker.y + ticker.h).flat_map(|y| f[(y * 5760 + ticker.x) * 4..(y * 5760 + ticker.x + ticker.w) * 4].to_vec()).collect()
        };
        assert_ne!(region(&a), region(&b), "the ticker scrolls");

        let (dx, dy, dw, dh) = (train.digits.x, train.digits.y, train.digits.box_w, train.digits.box_h);
        let digits = |f: &[u8]| -> Vec<u8> { (dy..dy + dh).flat_map(|y| f[(y * 5760 + dx) * 4..(y * 5760 + dx + dw) * 4].to_vec()).collect() };
        let dashes = digits(&b);
        bpm.store(encode_bpm(128.0), Ordering::Relaxed);
        train.render(&mut b);
        assert_ne!(digits(&b), dashes, "the digits follow the BPM");
        let lit = digits(&b).chunks_exact(4).filter(|p| p[2] == LED_ON[0] && p[1] == LED_ON[1]).count();
        assert!(lit > 500, "lit segments are drawn ({lit} px)");

        // The display cycles through kanji, hiragana and English.
        assert_ne!(train.layers[0], train.layers[1]);
        assert_ne!(train.layers[1], train.layers[2]);
        let mut shown = Vec::new();
        for script in 0..SCRIPTS * 2 {
            train.frame_idx = train.cycle_frames * script as i64;
            train.render(&mut b);
            shown.push(b[..canvas.frame_size()].to_vec());
            assert_eq!(shown.last().map(|f| f[1000]), Some(train.layers[script % SCRIPTS][1000]));
        }

        if let Ok(path) = std::env::var("TRAIN_PREVIEW_OUT") {
            for (n, frame) in shown.iter().take(SCRIPTS).enumerate() {
                let mut jpg = Vec::new();
                let rgb: Vec<u8> = frame.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
                jpeg_encoder::Encoder::new(&mut jpg, 90).encode(&rgb, 5760, 540, jpeg_encoder::ColorType::Rgb).unwrap();
                std::fs::write(format!("{path}.{n}.jpg"), jpg).unwrap();
            }
        }
    }
}
