//! Virtual canvas mixer: renders canvas frames from the active source (test
//! pattern, logo, NDI, video file, ffmpeg testsrc), handles transitions (cut,
//! crossfade, dip to black) without restarting the encoder, and fans every
//! frame out to its subscribers by reference (no per-subscriber copy).

use crate::config::{Canvas, DisplayConfig, Jr313Config, ShinkansenConfig, TrainConfig};
use crate::ffsource::FfSource;
use crate::frame::{Frame, FramePool};
use crate::logo::Logo;
use crate::jr313::Jr313;
use crate::shinkansen::Shinkansen;
use crate::train::{BpmHandle, Train};
use std::collections::HashMap;
use crate::ndi_input::NdiInput;
use crate::scale::{blend_rows, scale_bytes};
use crate::testpattern::TestPattern;
use crossbeam_channel::{bounded, never, select, tick, Receiver, Sender, TrySendError};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transition {
    #[default]
    Cut,
    Fade,
    Black,
}

#[derive(Debug, Clone, Serialize)]
pub struct SceneStatus {
    pub active_source: String,
    pub active_target: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub next_source: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub next_target: String,
    pub transition: Transition,
    pub duration_ms: u64,
    pub in_transition: bool,
    pub progress: f64,
}

struct State {
    canvas: Canvas,
    test_pattern: TestPattern,
    logo: Logo,
    /// The signs built so far, by `sign_key`. Built when switched to (they
    /// load a font), see `build_sign`.
    signs: HashMap<String, Sign>,
    train_cfg: TrainConfig,
    shinkansen_cfg: ShinkansenConfig,
    jr313_cfg: Jr313Config,
    bpm: BpmHandle,
    ndi: Option<NdiInput>,
    ff: Option<FfSource>,

    last: Option<Frame>,
    prev: Vec<u8>,     // the frame on screen when the transition started
    next_buf: Vec<u8>, // incoming source frame during a transition

    active_source: String,
    active_target: String,
    next_source: String,
    next_target: String,
    transition: Transition,
    duration: Duration,
    trans_start: Instant,
    in_transition: bool,
}

/// A source drawn from text and the BPM of plmux.
enum Sign {
    Train(Train),
    Shinkansen(Shinkansen),
    Jr313(Jr313),
}

impl Sign {
    fn render(&mut self, dst: &mut [u8]) {
        match self {
            Sign::Train(t) => t.render(dst),
            Sign::Shinkansen(s) => s.render(dst),
            Sign::Jr313(s) => s.render(dst),
        }
    }
}

/// The Shinkansen patterns, which the source's target picks.
fn shinkansen_pattern(target: &str) -> &'static str {
    match target {
        "hikari" => "hikari",
        "kodama" => "kodama",
        _ => "nozomi",
    }
}

/// Where the sign of `source` with `target` is kept: the Shinkansen has one
/// per pattern.
fn sign_key(source: &str, target: &str) -> String {
    match source {
        "shinkansen" => format!("shinkansen:{}", shinkansen_pattern(target)),
        _ => source.to_string(),
    }
}

impl State {
    fn stop_external(&mut self) {
        self.ndi = None;
        self.ff = None;
    }

    /// Writes the next frame of `source` into dst.
    fn fetch(&mut self, source: &str, target: &str, dst: &mut [u8]) {
        let ok = match source {
            "ndi" => self.ndi.as_ref().is_some_and(|n| n.copy_latest(dst)),
            "video" | "rainbow" => self.ff.as_ref().is_some_and(|f| f.copy_latest(dst)),
            "logo" => {
                self.logo.render(dst);
                true
            }
            "train" | "shinkansen" | "jr313" => match self.signs.get_mut(&sign_key(source, target)) {
                Some(sign) => {
                    sign.render(dst);
                    true
                }
                None => false,
            },
            _ => {
                self.test_pattern.render(dst);
                true
            }
        };
        if !ok {
            dst.fill(0);
        }
    }

    /// Frame arrivals of the external source on screen (or coming in by a
    /// transition), None when every source on screen is drawn here. Only one
    /// external source runs at a time.
    fn source_notifier(&self) -> Option<Receiver<()>> {
        let shown = |s: &str| self.active_source == s || self.next_source == s;
        if let Some(n) = self.ndi.as_ref().filter(|_| shown("ndi")) {
            return Some(n.notifier());
        }
        self.ff.as_ref().filter(|_| shown("video") || shown("rainbow")).map(|f| f.notifier())
    }

    fn finish_transition(&mut self) {
        self.active_source = std::mem::take(&mut self.next_source);
        self.active_target = std::mem::take(&mut self.next_target);
        self.in_transition = false;
    }

    fn render(&mut self, out: &mut [u8]) {
        if !self.in_transition {
            let (src, target) = (self.active_source.clone(), self.active_target.clone());
            return self.fetch(&src, &target, out);
        }
        let progress = self.trans_start.elapsed().as_secs_f64() / self.duration.as_secs_f64();
        if progress >= 1.0 || self.transition == Transition::Cut {
            self.finish_transition();
            let (src, target) = (self.active_source.clone(), self.active_target.clone());
            return self.fetch(&src, &target, out);
        }
        let mut next = std::mem::take(&mut self.next_buf);
        let (src, target) = (self.next_source.clone(), self.next_target.clone());
        self.fetch(&src, &target, &mut next);
        // Weights are fixed-point with 8 fractional bits (0..256).
        match self.transition {
            Transition::Fade => blend_rows(out, &self.prev, &next, (progress * 256.0) as u16),
            Transition::Black if progress < 0.5 => scale_bytes(out, &self.prev, ((0.5 - progress) * 512.0) as u16),
            Transition::Black => scale_bytes(out, &next, ((progress - 0.5) * 512.0) as u16),
            Transition::Cut => unreachable!(),
        }
        self.next_buf = next;
    }
}

struct Inner {
    pool: FramePool,
    fps: u32,
    state: Mutex<State>,
    subs: Mutex<Vec<Sender<Frame>>>,
}

pub struct Mixer {
    inner: Arc<Inner>,
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Mixer {
    pub fn start(canvas: Canvas, displays: &[DisplayConfig]) -> anyhow::Result<Self> {
        let size = canvas.frame_size();
        let inner = Arc::new(Inner {
            pool: FramePool::new(size),
            fps: canvas.fps,
            state: Mutex::new(State {
                canvas,
                test_pattern: TestPattern::new(canvas, displays),
                // Rasterized here, not on first use: it takes ~25 ms, which
                // would stall the render loop.
                logo: Logo::new(canvas),
                signs: HashMap::new(),
                train_cfg: TrainConfig::default(),
                shinkansen_cfg: ShinkansenConfig::default(),
                jr313_cfg: Jr313Config::default(),
                bpm: BpmHandle::default(),
                ndi: None,
                ff: None,
                last: None,
                prev: vec![0; size],
                next_buf: vec![0; size],
                active_source: "testpattern".into(),
                active_target: String::new(),
                next_source: String::new(),
                next_target: String::new(),
                transition: Transition::Cut,
                duration: Duration::from_millis(500),
                trans_start: Instant::now(),
                in_transition: false,
            }),
            subs: Mutex::default(),
        });
        let (stop_tx, stop_rx) = bounded::<()>(0);
        let i = inner.clone();
        let thread = std::thread::Builder::new().name("mixer".into()).spawn(move || run(&i, stop_rx))?;
        Ok(Self { inner, stop: Some(stop_tx), thread: Some(thread) })
    }

    /// A stream of canvas frames. Frames are dropped for a subscriber that
    /// falls two frames behind; dropping the receiver unsubscribes.
    pub fn subscribe(&self) -> Receiver<Frame> {
        let (tx, rx) = bounded(2);
        self.inner.subs.lock().unwrap().push(tx);
        rx
    }

    /// Redraws the test pattern's display boundaries.
    pub fn set_displays(&self, displays: &[DisplayConfig]) {
        let mut st = self.inner.state.lock().unwrap();
        st.test_pattern = TestPattern::new(st.canvas, displays);
    }

    /// Builds the sign of `source` ("train" or "shinkansen" with `target`) for
    /// the current settings, outside the state lock: loading the font takes up
    /// to a second, which would stall every frame. None when there is one
    /// already, unless `force`.
    fn build_sign(&self, source: &str, target: &str, force: bool) -> anyhow::Result<Option<Sign>> {
        let (canvas, train_cfg, shinkansen_cfg, jr313_cfg, bpm) = {
            let st = self.inner.state.lock().unwrap();
            if st.signs.contains_key(&sign_key(source, target)) && !force {
                return Ok(None);
            }
            (st.canvas, st.train_cfg.clone(), st.shinkansen_cfg.clone(), st.jr313_cfg.clone(), st.bpm.clone())
        };
        Ok(Some(match source {
            "shinkansen" => Sign::Shinkansen(Shinkansen::new(canvas, &shinkansen_cfg, shinkansen_pattern(target), bpm)?),
            "jr313" => Sign::Jr313(Jr313::new(canvas, &jr313_cfg, bpm)?),
            _ => Sign::Train(Train::new(canvas, &train_cfg, bpm)?),
        }))
    }

    /// Sets what the train and Shinkansen displays show and where their BPM
    /// comes from. Ones on screen are rebuilt, and kept as they are when that
    /// fails; the others are dropped and built again when next switched to.
    pub fn set_signs(&self, train: TrainConfig, shinkansen: ShinkansenConfig, jr313: Jr313Config, bpm: BpmHandle) {
        let shown: Vec<(String, String)> = {
            let mut st = self.inner.state.lock().unwrap();
            st.train_cfg = train;
            st.shinkansen_cfg = shinkansen;
            st.jr313_cfg = jr313;
            st.bpm = bpm;
            let mut shown = vec![(st.active_source.clone(), st.active_target.clone())];
            if !st.next_source.is_empty() {
                shown.push((st.next_source.clone(), st.next_target.clone()));
            }
            shown.retain(|(source, _)| matches!(source.as_str(), "train" | "shinkansen" | "jr313"));
            let keep: Vec<String> = shown.iter().map(|(s, t)| sign_key(s, t)).collect();
            st.signs.retain(|key, _| keep.contains(key));
            shown
        };
        for (source, target) in shown {
            // The old display stays on screen until the new one is ready.
            match self.build_sign(&source, &target, true) {
                Ok(Some(sign)) => {
                    self.inner.state.lock().unwrap().signs.insert(sign_key(&source, &target), sign);
                }
                Ok(None) => {}
                Err(e) => eprintln!("[mixer] {source} display not updated: {e:#}"),
            }
        }
    }

    /// Starts a transition to a new source.
    pub fn switch_source(&self, source_type: &str, target: &str, trans: Transition, duration_ms: u64) -> anyhow::Result<()> {
        let sign = if matches!(source_type, "train" | "shinkansen" | "jr313") { self.build_sign(source_type, target, false)? } else { None };
        let mut st = self.inner.state.lock().unwrap();
        let duration_ms = if duration_ms == 0 { 500 } else { duration_ms };

        // The frame on screen now is where a crossfade starts from.
        let last = st.last.clone();
        match last {
            Some(f) => st.prev.copy_from_slice(&f),
            None => st.prev.fill(0),
        }

        let canvas = st.canvas;
        let (source, target) = match source_type {
            "ndi" => {
                anyhow::ensure!(!target.is_empty(), "no NDI source name specified");
                let same = st.ndi.as_ref().is_some_and(|n| n.source_name == target);
                if !same {
                    st.stop_external();
                    st.ndi = Some(NdiInput::start(target, canvas).map_err(|e| anyhow::anyhow!("failed to start NDI: {e}"))?);
                }
                ("ndi", target)
            }
            "video" => {
                anyhow::ensure!(!target.is_empty(), "no video file path specified");
                st.stop_external();
                st.ff = Some(FfSource::video(target, canvas)?);
                ("video", target)
            }
            "rainbow" => {
                st.stop_external();
                st.ff = Some(FfSource::testsrc(canvas)?);
                ("rainbow", "testsrc")
            }
            "testpattern" if target == "rainbow" => {
                st.stop_external();
                st.ff = Some(FfSource::testsrc(canvas)?);
                ("rainbow", "testsrc")
            }
            "logo" => {
                st.stop_external();
                ("logo", "technotut")
            }
            "train" | "shinkansen" | "jr313" => {
                let key = sign_key(source_type, target);
                if let Some(sign) = sign {
                    st.signs.insert(key.clone(), sign);
                }
                anyhow::ensure!(st.signs.contains_key(&key), "the {source_type} display was dropped while switching to it");
                st.stop_external();
                match source_type {
                    "train" => ("train", "plmux"),
                    "jr313" => ("jr313", "plmux"),
                    _ => ("shinkansen", shinkansen_pattern(target)),
                }
            }
            _ => {
                st.stop_external();
                ("testpattern", "bars") // SMPTE color bars
            }
        };

        if trans == Transition::Cut || duration_ms < 50 {
            st.active_source = source.into();
            st.active_target = target.into();
            st.next_source.clear();
            st.next_target.clear();
            st.in_transition = false;
        } else {
            st.next_source = source.into();
            st.next_target = target.into();
            st.transition = trans;
            st.duration = Duration::from_millis(duration_ms);
            st.trans_start = Instant::now();
            st.in_transition = true;
        }
        Ok(())
    }

    pub fn status(&self) -> SceneStatus {
        let st = self.inner.state.lock().unwrap();
        let progress = if st.in_transition {
            (st.trans_start.elapsed().as_secs_f64() / st.duration.as_secs_f64()).min(1.0)
        } else {
            0.0
        };
        SceneStatus {
            active_source: st.active_source.clone(),
            active_target: st.active_target.clone(),
            next_source: st.next_source.clone(),
            next_target: st.next_target.clone(),
            transition: st.transition,
            duration_ms: st.duration.as_millis() as u64,
            in_transition: st.in_transition,
            progress,
        }
    }

    /// Why the active NDI input is not working, if it is not.
    pub fn source_err(&self) -> Option<String> {
        self.inner.state.lock().unwrap().ndi.as_ref().and_then(|n| n.err())
    }
}

impl Drop for Mixer {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        let mut st = self.inner.state.lock().unwrap();
        st.stop_external();
        st.last = None;
        // Closing the subscriber channels ends the consumers' loops.
        self.inner.subs.lock().unwrap().clear();
    }
}

/// Renders a frame whenever an external source (NDI, or the ffmpeg process
/// behind a video file or the rainbow test source) delivers one, so a frame
/// goes to the encoder the moment it arrives. The ticker paces the generator
/// sources drawn here and stands in when external frames stop.
///
/// The ticker must not compete with arrivals. A source runs on a clock of its
/// own; sampling its latest frame on a second clock of (nearly) the same rate
/// beats: for seconds at a time the two are in phase, and jitter then makes a
/// tick take the same frame twice and miss the next one (measured with
/// rainbow at 30 fps: 14 repeated frames in 20 s, in bursts). So while
/// external frames keep coming, ticks are skipped.
fn run(inner: &Inner, stop: Receiver<()>) {
    let interval = Duration::from_secs(1) / inner.fps;
    // An arriving frame is rendered once 60% of an interval has passed since
    // the last render: absorbs arrival jitter of a source at the canvas rate
    // while thinning a faster source to about the canvas rate.
    let min_gap = interval * 6 / 10;
    // Ticks are skipped while the last arrival is more recent than this.
    let source_live = interval * 3 / 2;
    let ticker = tick(interval);
    let none = never();
    let (mut last_render, mut last_arrival) = (Instant::now() - interval, Instant::now() - interval);

    let render = |last_render: &mut Instant| {
        let mut buf = inner.pool.get();
        let frame: Frame = {
            let mut st = inner.state.lock().unwrap();
            st.render(buf.as_mut_slice());
            let f = Arc::new(buf);
            st.last = Some(f.clone());
            f
        };
        inner.subs.lock().unwrap().retain(|s| !matches!(s.try_send(frame.clone()), Err(TrySendError::Disconnected(_))));
        *last_render = Instant::now();
    };

    loop {
        let arrivals = inner.state.lock().unwrap().source_notifier();
        let external = arrivals.is_some();
        select! {
            recv(stop) -> _ => return,
            recv(arrivals.as_ref().unwrap_or(&none)) -> _ => {
                last_arrival = Instant::now();
                if last_render.elapsed() >= min_gap {
                    render(&mut last_render);
                }
            }
            recv(ticker) -> _ => {
                if !(external && last_arrival.elapsed() < source_live) {
                    render(&mut last_render);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas() -> Canvas {
        Canvas { width: 1920, height: 540, fps: 30 }
    }

    #[test]
    fn train_needs_a_font_and_follows_the_bpm() {
        use std::sync::atomic::Ordering;
        let m = Mixer::start(canvas(), &[]).unwrap();
        let cfg = |font: &str| TrainConfig { font_path: font.into(), ..Default::default() };

        m.set_signs(cfg("/nonexistent/font.ttf"), ShinkansenConfig::default(), Jr313Config::default(), BpmHandle::default());
        let err = m.switch_source("train", "", Transition::Cut, 0).unwrap_err();
        assert!(err.to_string().contains("/nonexistent/font.ttf"), "{err}");
        assert_eq!(m.status().active_source, "testpattern", "a failed switch changes nothing");

        let Some(font) = std::env::var("TRAIN_TEST_FONT")
            .ok()
            .or_else(|| crate::train::DEFAULT_FONT_PATHS.iter().find(|p| std::path::Path::new(p).exists()).map(|p| p.to_string()))
        else {
            eprintln!("skipping: no Japanese font (set TRAIN_TEST_FONT)");
            return;
        };
        let bpm = BpmHandle::default();
        m.set_signs(cfg(&font), ShinkansenConfig::default(), Jr313Config::default(), bpm.clone());
        m.switch_source("train", "", Transition::Cut, 0).unwrap();
        assert_eq!(m.status().active_source, "train");
        bpm.store(crate::train::encode_bpm(128.0), Ordering::Relaxed);
        let rx = m.subscribe();
        assert!(rx.recv_timeout(Duration::from_secs(2)).is_ok(), "the train display produces frames");
    }

    #[test]
    fn transitions_complete() {
        let m = Mixer::start(canvas(), &[]).unwrap();
        let rx = m.subscribe();
        assert_eq!(m.status().active_source, "testpattern");
        m.switch_source("testpattern", "", Transition::Cut, 0).unwrap();
        m.switch_source("logo", "", Transition::Fade, 100).unwrap();
        assert!(m.status().in_transition);
        assert_eq!(m.status().next_source, "logo");
        std::thread::sleep(Duration::from_millis(200));
        let st = m.status();
        assert!(!st.in_transition, "transition must finish after its duration");
        assert_eq!(st.active_source, "logo");
        m.switch_source("testpattern", "", Transition::Black, 100).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(m.status().active_source, "testpattern");
        let f = rx.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(f.len(), canvas().frame_size());
    }

    #[test]
    fn renders_at_canvas_rate() {
        let m = Mixer::start(canvas(), &[]).unwrap();
        let rx = m.subscribe();
        let start = Instant::now();
        let mut n = 0;
        while start.elapsed() < Duration::from_millis(500) {
            if rx.recv_timeout(Duration::from_millis(100)).is_ok() {
                n += 1;
            }
        }
        assert!((12..=18).contains(&n), "got {n} frames in 0.5 s at 30 fps");
    }

    /// The mixer wakes on the frames of the external source on screen, also
    /// while a transition brings it in, and on its ticker otherwise. Needs ffmpeg.
    #[test]
    fn renders_on_ffmpeg_frame_arrival() {
        let m = Mixer::start(canvas(), &[]).unwrap();
        let notifier = || m.inner.state.lock().unwrap().source_notifier().is_some();
        assert!(!notifier(), "the test pattern is drawn on the ticker");
        m.switch_source("rainbow", "", Transition::Fade, 10_000).unwrap();
        assert!(notifier(), "a transition to rainbow follows its frames");
        m.switch_source("rainbow", "", Transition::Cut, 0).unwrap();
        assert!(notifier());
        m.switch_source("logo", "", Transition::Cut, 0).unwrap();
        assert!(!notifier());
    }

    /// Every frame ffmpeg delivers goes out exactly once. testsrc changes
    /// every frame, so an output equal to the previous one is a repeat. The
    /// old ticker-driven rendering repeated frames only while its clock and
    /// ffmpeg's were in phase, so this catches that only in some runs;
    /// renders_on_ffmpeg_frame_arrival checks the wiring. Needs ffmpeg.
    #[test]
    fn ffmpeg_source_frames_are_not_repeated() {
        let c = Canvas { width: 320, height: 180, fps: 30 };
        let m = Mixer::start(c, &[]).unwrap();
        m.switch_source("rainbow", "", Transition::Cut, 0).unwrap();
        let rx = m.subscribe();
        // Skip startup, until ffmpeg delivers frames.
        let first = rx.iter().find(|f| f.iter().any(|&b| b != 0)).unwrap();
        let (mut prev, mut frames, mut repeats) = (first, 0, 0);
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            let f = rx.recv_timeout(Duration::from_secs(1)).unwrap();
            if f[..] == prev[..] {
                repeats += 1;
            }
            prev = f;
            frames += 1;
        }
        assert!(frames >= 140, "only {frames} frames in 5 s at 30 fps");
        assert_eq!(repeats, 0, "{repeats} of {frames} frames repeated the previous one");
    }

    #[test]
    fn crossfade_is_between_frames() {
        let mut prev = vec![200u8; 8];
        let next = vec![100u8; 8];
        let mut out = vec![0u8; 8];
        blend_rows(&mut out, &prev, &next, 128);
        assert!(out.iter().all(|&v| v == 150));
        prev.fill(255);
        scale_bytes(&mut out, &prev, 256);
        assert!(out.iter().all(|&v| v == 255));
    }

    /// Time from an NDI sender stamping a frame until the frame leaves the
    /// mixer (the point where it goes to the encoder). Opt-in; needs a
    /// stamping sender on the same host (same clock). From the repo root:
    ///
    ///     make ndi-stamp-sender
    ///     tools/ndi-stamp-sender/ndi-stamp-sender booth-latency-test &
    ///     NDI_LATENCY_SOURCE=booth-latency-test cargo test --release --manifest-path core/Cargo.toml ndi_latency -- --nocapture
    ///
    /// The sender sends 1920x1080 frames with a row of 48 black/white
    /// 40x60 blocks at rows 510-569: block i (white = 1) is bit i of wall-clock
    /// milliseconds mod 2^32. With the 5760x540 canvas and center crop, block i
    /// lands at x = 120*i+60, y = 270.
    #[test]
    fn ndi_latency() {
        let Ok(source) = std::env::var("NDI_LATENCY_SOURCE") else {
            eprintln!("set NDI_LATENCY_SOURCE to a stamping NDI sender to run");
            return;
        };
        let c = Canvas { width: 5760, height: 540, fps: 30 };
        let m = Mixer::start(c, &[]).unwrap();
        let rx = m.subscribe();
        m.switch_source("ndi", &source, Transition::Cut, 0).unwrap();
        let mut lat = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut last = 0u32;
        while lat.len() < 300 && Instant::now() < deadline {
            let Ok(f) = rx.recv_timeout(Duration::from_secs(1)) else { continue };
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u32;
            let v = (0..32).fold(0u32, |v, i| if f[(270 * c.width + 120 * i + 60) * 4] > 128 { v | 1 << i } else { v });
            if v == 0 || v == last {
                continue; // no NDI frame yet, or a repeated frame
            }
            last = v;
            let d = now.wrapping_sub(v) as i32;
            if (0..=2000).contains(&d) {
                lat.push(d as f64);
            }
        }
        assert!(m.source_err().is_none(), "{:?}", m.source_err());
        assert!(lat.len() >= 30, "only {} stamped frames received", lat.len());
        let mut lat = lat.split_off(lat.len() / 10); // skip connection warm-up
        lat.sort_by(|a, b| a.partial_cmp(b).unwrap());
        eprintln!(
            "NDI send -> mixer output: {} frames, median {:.0} ms, p90 {:.0} ms, max {:.0} ms",
            lat.len(),
            lat[lat.len() / 2],
            lat[lat.len() * 9 / 10],
            lat[lat.len() - 1]
        );
    }

    #[test]
    fn ndi_needs_a_name() {
        let m = Mixer::start(canvas(), &[]).unwrap();
        assert!(m.switch_source("ndi", "", Transition::Cut, 0).is_err());
    }
}
