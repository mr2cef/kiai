//! Plays the resolved cues and the heartbeat, on every system through the
//! same audio library instead of the web view (ADR 0013).
//!
//! A thread owns the audio device, because opening and decoding may block.
//! Everything else sends it messages.

use coach::{Cue, HeartbeatCue, STONE_TAKES};
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::cpal::{self, BufferSize, ErrorKind};
use rodio::{ChannelCount, Decoder, DeviceSinkBuilder, MixerDeviceSink, SampleRate, Source};
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// `BUILTIN: &[(&str, &[u8])]`, every file of `sounds/` (see build.rs).
include!(concat!(env!("OUT_DIR"), "/sounds.rs"));

/// Plays instead of a user file that cannot be played.
const FALLBACK: &str = "goban_excellent";
/// Largest user file.
const MAX_FILE: u64 = 5 * 1024 * 1024;
/// Frames per buffer: about 20 ms, so a stone clicks when it lands.
const BUFFER_FRAMES: u32 = 1024;
/// Fraction of the gap to the target bpm closed on each beat.
const BPM_GLIDE: f32 = 0.25;
/// How far ahead beats are scheduled, and how often that is checked.
const LOOKAHEAD: Duration = Duration::from_millis(300);
const TICK: Duration = Duration::from_millis(100);

type Report = Box<dyn Fn(String) + Send>;

/// The test sound: heard on small speakers too, whatever the settings are.
const TEST_SOUND: &str = "goban_brilliant";
const TEST_VOLUME: f32 = 0.7;
const TEST_TIMEOUT: Duration = Duration::from_secs(5);

/// The audio device, for the diagnostics.
#[derive(Debug, Clone, Default)]
pub struct SoundState {
    /// Name and format of the device in use; `None` before the first sound.
    pub device: Option<String>,
    pub last_error: Option<String>,
}

enum Msg {
    /// `vary` (0 to 1) adds a little random variation, for the stone sound.
    Play {
        cue: Cue,
        vary: f32,
    },
    Heartbeat(Option<HeartbeatCue>),
    /// Plays the test sound and answers whether that worked.
    Test(Sender<Result<(), String>>),
}

/// Handle to the sound thread.
pub struct Sound {
    tx: Mutex<Sender<Msg>>,
    state: Arc<Mutex<SoundState>>,
}

impl Sound {
    /// `report` shows a problem to the user.
    pub fn start(report: impl Fn(String) + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let report: Report = Box::new(report);
        let state = Arc::new(Mutex::new(SoundState::default()));
        let shared = state.clone();
        if let Err(e) = std::thread::Builder::new()
            .name("sound".into())
            .spawn(move || Player::new(report, shared).run(&rx))
        {
            log::error!("could not start the sound thread: {e}");
        }
        Self {
            tx: Mutex::new(tx),
            state,
        }
    }

    pub fn play(&self, cue: Cue, vary: f32) {
        self.send(Msg::Play { cue, vary });
    }

    /// Starts, retunes or stops (`None`) the heartbeat.
    pub fn heartbeat(&self, cue: Option<HeartbeatCue>) {
        self.send(Msg::Heartbeat(cue));
    }

    /// Plays the test sound, opening the device again. Blocks until it plays.
    pub fn test(&self) -> Result<(), String> {
        let (tx, rx) = channel();
        self.send(Msg::Test(tx));
        rx.recv_timeout(TEST_TIMEOUT)
            .unwrap_or_else(|_| Err("The audio device does not answer.".into()))
    }

    pub fn state(&self) -> SoundState {
        self.state.lock().unwrap().clone()
    }

    fn send(&self, msg: Msg) {
        // Fails only without a sound thread; that is logged at the start.
        let _ = self.tx.lock().unwrap().send(msg);
    }
}

/// A decoded sound.
#[derive(Clone)]
struct Clip {
    channels: ChannelCount,
    rate: SampleRate,
    samples: Arc<[f32]>,
}

impl Clip {
    fn decode(bytes: Vec<u8>) -> Result<Self, String> {
        let d = Decoder::try_from(Cursor::new(bytes)).map_err(|e| e.to_string())?;
        let (channels, rate) = (d.channels(), d.sample_rate());
        let samples: Arc<[f32]> = d.collect();
        if samples.is_empty() {
            return Err("the file has no sound".into());
        }
        Ok(Self {
            channels,
            rate,
            samples,
        })
    }

    fn seconds(&self) -> f32 {
        self.samples.len() as f32 / f32::from(self.channels.get()) / self.rate.get() as f32
    }

    /// The clip played `speed` times as fast (and higher), after `delay`.
    fn voice(&self, speed: f32, gain: f32, delay: Duration) -> Voice {
        let rate = (self.rate.get() as f32 * speed).round().max(1.0) as u32;
        let rate = SampleRate::new(rate).unwrap_or(self.rate);
        let frames = (delay.as_secs_f32() * rate.get() as f32) as usize;
        Voice {
            clip: self.clone(),
            rate,
            gain: gain.clamp(0.0, 1.0),
            silence: frames * usize::from(self.channels.get()),
            pos: 0,
        }
    }
}

/// One playing clip.
struct Voice {
    clip: Clip,
    rate: SampleRate,
    gain: f32,
    /// Silent samples left before the clip starts.
    silence: usize,
    pos: usize,
}

impl Iterator for Voice {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.silence > 0 {
            self.silence -= 1;
            return Some(0.0);
        }
        let s = self.clip.samples.get(self.pos)?;
        self.pos += 1;
        Some(s * self.gain)
    }
}

impl Source for Voice {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        self.clip.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// The open default device.
struct Output {
    sink: MixerDeviceSink,
    device: Option<cpal::DeviceId>,
    /// The device is gone.
    lost: Arc<AtomicBool>,
}

fn default_device() -> Option<cpal::DeviceId> {
    cpal::default_host().default_output_device()?.id().ok()
}

fn device_name() -> Option<String> {
    let d = cpal::default_host().default_output_device()?;
    Some(d.description().ok()?.name().to_string())
}

impl Output {
    fn open(state: &Arc<Mutex<SoundState>>) -> Result<Self, String> {
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        let errors = state.clone();
        let mut sink = DeviceSinkBuilder::from_default_device()
            .and_then(|b| {
                b.with_buffer_size(BufferSize::Fixed(BUFFER_FRAMES))
                    .with_error_callback(move |e: cpal::Error| {
                        log::warn!("audio device: {e}");
                        errors.lock().unwrap().last_error = Some(e.to_string());
                        if matches!(
                            e.kind(),
                            ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated
                        ) {
                            flag.store(true, Ordering::Relaxed);
                        }
                    })
                    .open_stream()
            })
            .or_else(|_| DeviceSinkBuilder::open_default_sink())
            .map_err(|e| e.to_string())?;
        sink.log_on_drop(false);
        let c = sink.config();
        let format = format!(
            "{} Hz, {} channels",
            c.sample_rate().get(),
            c.channel_count().get()
        );
        let name = device_name().unwrap_or_else(|| "unknown".into());
        state.lock().unwrap().device = Some(format!("{name}, {format}"));
        Ok(Self {
            sink,
            device: default_device(),
            lost,
        })
    }

    /// Still the device the user listens to.
    fn current(&self) -> bool {
        !self.lost.load(Ordering::Relaxed) && self.device == default_device()
    }
}

struct Heart {
    target: HeartbeatCue,
    bpm: f32,
    next: Instant,
}

struct Player {
    report: Report,
    state: Arc<Mutex<SoundState>>,
    /// The last problem shown, so each one is shown once.
    reported: Option<String>,
    output: Option<Output>,
    clips: HashMap<String, Clip>,
    heart: Option<Heart>,
}

impl Player {
    fn new(report: Report, state: Arc<Mutex<SoundState>>) -> Self {
        Self {
            report,
            state,
            reported: None,
            output: None,
            clips: HashMap::new(),
            heart: None,
        }
    }

    fn run(mut self, rx: &Receiver<Msg>) {
        // Each move picks another take of the stone: none may wait for decoding.
        for name in STONE_TAKES.iter().chain(&["goban_capture"]) {
            let _ = self.clip(name);
        }
        loop {
            let msg = if self.heart.is_some() {
                rx.recv_timeout(TICK)
            } else {
                rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match msg {
                Ok(Msg::Play { cue, vary }) => self.play(&cue, vary),
                Ok(Msg::Heartbeat(cue)) => self.set_heart(cue),
                Ok(Msg::Test(answer)) => {
                    let _ = answer.send(self.test());
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.beat();
        }
    }

    fn problem(&mut self, message: String) {
        log::warn!("{message}");
        self.state.lock().unwrap().last_error = Some(message.clone());
        if self.reported.as_ref() != Some(&message) {
            (self.report)(message.clone());
            self.reported = Some(message);
        }
    }

    /// The decoded sound: a library name or the path of a user file.
    fn clip(&mut self, name: &str) -> Result<Clip, String> {
        if let Some(c) = self.clips.get(name) {
            return Ok(c.clone());
        }
        let bytes = match BUILTIN.iter().find(|(n, _)| *n == name) {
            Some((_, b)) => b.to_vec(),
            None => read_file(name)?,
        };
        let clip = Clip::decode(bytes)?;
        self.clips.insert(name.into(), clip.clone());
        Ok(clip)
    }

    /// As [`Self::clip`], but another sound if a file cannot be played.
    fn clip_or_fallback(&mut self, name: &str) -> Option<Clip> {
        match self.clip(name) {
            Ok(c) => Some(c),
            Err(e) => {
                self.problem(format!(
                    "Could not play {name}: {e}. Using a built-in sound."
                ));
                self.clip(FALLBACK).ok()
            }
        }
    }

    fn test(&mut self) -> Result<(), String> {
        let clip = self.clip(TEST_SOUND)?;
        if let Err(e) = self.open() {
            self.state.lock().unwrap().last_error = Some(e.clone());
            log::warn!("{e}");
            return Err(e);
        }
        self.add([clip.voice(1.0, TEST_VOLUME, Duration::ZERO)]);
        Ok(())
    }

    fn open(&mut self) -> Result<(), String> {
        self.output = None; // closes the old device first
        match Output::open(&self.state) {
            Ok(o) => {
                self.output = Some(o);
                self.reported = None;
                Ok(())
            }
            Err(e) => {
                self.state.lock().unwrap().device = None;
                Err(format!(
                    "No sound: the audio device could not be opened ({e})."
                ))
            }
        }
    }

    fn add(&mut self, voices: impl IntoIterator<Item = Voice>) {
        if !self.output.as_ref().is_some_and(Output::current)
            && let Err(e) = self.open()
        {
            return self.problem(e);
        }
        if let Some(o) = &self.output {
            voices.into_iter().for_each(|v| o.sink.mixer().add(v));
        }
    }

    fn play(&mut self, cue: &Cue, vary: f32) {
        let Some(name) = &cue.sound else { return };
        if cue.volume <= 0.0 || cue.repeat == 0 {
            return;
        }
        let Some(clip) = self.clip_or_fallback(name) else {
            return;
        };
        let (rate, gain) = humanize(vary, [random(), random()]);
        let speed = semitone_ratio(cue.pitch) * rate;
        let gap = spacing(clip.seconds() / speed);
        self.add((0..cue.repeat).map(|i| {
            let delay = Duration::from_secs_f32(f32::from(i) * gap);
            clip.voice(speed, cue.volume * gain, delay)
        }));
    }

    /// Retuning glides to the new bpm, so there is no audible jump.
    fn set_heart(&mut self, cue: Option<HeartbeatCue>) {
        match (cue, &mut self.heart) {
            (Some(cue), Some(h)) => h.target = cue,
            (Some(cue), None) => {
                self.heart = Some(Heart {
                    bpm: cue.bpm,
                    next: Instant::now() + TICK,
                    target: cue,
                });
            }
            (None, _) => self.heart = None,
        }
    }

    /// Schedules the beats that are due soon.
    fn beat(&mut self) {
        let now = Instant::now();
        let Some(h) = &mut self.heart else { return };
        // After a stall (computer asleep) go on instead of playing a burst.
        h.next = h.next.max(now);
        let mut delays = Vec::new();
        while h.next < now + LOOKAHEAD {
            delays.push(h.next - now);
            h.bpm = glide(h.bpm, h.target.bpm);
            h.next += Duration::from_secs_f32(60.0 / h.bpm.max(1.0));
        }
        if delays.is_empty() {
            return;
        }
        let (name, volume) = (h.target.sound.clone(), h.target.volume);
        if let Some(clip) = self.clip_or_fallback(&name) {
            self.add(delays.into_iter().map(|d| clip.voice(1.0, volume, d)));
        }
    }
}

/// Reads a user's cue sound (`.ogg`/`.wav`, at most 5 MB).
fn read_file(path: &str) -> Result<Vec<u8>, String> {
    let lower = path.to_ascii_lowercase();
    if !(lower.ends_with(".ogg") || lower.ends_with(".wav")) {
        return Err("only .ogg and .wav files are supported".into());
    }
    if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > MAX_FILE {
        return Err("the file is larger than 5 MB".into());
    }
    std::fs::read(path).map_err(|e| e.to_string())
}

/// Frequency ratio for a semitone offset.
fn semitone_ratio(semitones: i8) -> f32 {
    (f32::from(semitones) / 12.0).exp2()
}

/// Seconds between repeated beats of a sound.
fn spacing(seconds: f32) -> f32 {
    seconds.clamp(0.15, 0.8)
}

/// Rate and gain with a small variation, so a sound heard on every move does
/// not sound mechanical. `amount` 0 = none; `random` is 0 to 1.
fn humanize(amount: f32, random: [f32; 2]) -> (f32, f32) {
    let vary = |r: f32, span: f32| 1.0 + (r * 2.0 - 1.0) * span * amount;
    (vary(random[0], 0.03), vary(random[1], 0.12))
}

/// 0 to 1, good enough for [`humanize`].
fn random() -> f32 {
    use std::hash::{BuildHasher, RandomState};
    RandomState::new().hash_one(0) as u16 as f32 / f32::from(u16::MAX)
}

/// The bpm of the next beat when gliding from `current` toward `target`.
fn glide(current: f32, target: f32) -> f32 {
    let next = current + (target - current) * BPM_GLIDE;
    if (target - next).abs() < 0.5 {
        target
    } else {
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player() -> Player {
        Player::new(Box::new(|_| {}), Arc::default())
    }

    #[test]
    fn every_library_sound_is_shipped_and_decodes() {
        let mut p = player();
        for name in coach::SOUND_LIBRARY.iter().chain(&[FALLBACK, TEST_SOUND]) {
            let c = p.clip(name).unwrap_or_else(|e| panic!("{name}: {e}"));
            let peak = c.samples.iter().fold(0f32, |m, s| m.max(s.abs()));
            assert!(c.seconds() > 0.1 && peak > 0.05, "{name} is silent");
        }
    }

    #[test]
    fn user_files_are_checked() {
        let dir = std::env::temp_dir();
        let missing = dir.join("kiai-no-such-sound.ogg");
        assert!(player().clip(missing.to_str().unwrap()).is_err());
        assert!(read_file("/etc/hostname").unwrap_err().contains(".ogg"));
        let bad = dir.join(format!("kiai-bad-{}.wav", std::process::id()));
        std::fs::write(&bad, "no sound").unwrap();
        assert!(player().clip(bad.to_str().unwrap()).is_err());
        assert!(player().clip_or_fallback(bad.to_str().unwrap()).is_some());
        std::fs::remove_file(bad).unwrap();
    }

    #[test]
    fn a_voice_waits_then_plays_at_its_volume_and_speed() {
        let clip = Clip {
            channels: ChannelCount::new(2).unwrap(),
            rate: SampleRate::new(1000).unwrap(),
            samples: vec![1.0; 4].into(),
        };
        let v = clip.voice(2.0, 0.5, Duration::from_millis(2));
        assert_eq!(v.sample_rate().get(), 2000);
        let out: Vec<f32> = v.collect();
        assert_eq!(out, [vec![0.0; 8], vec![0.5; 4]].concat());
    }

    #[test]
    fn semitones_and_spacing() {
        assert_eq!(semitone_ratio(0), 1.0);
        assert!((semitone_ratio(12) - 2.0).abs() < 1e-5);
        assert!((semitone_ratio(-12) - 0.5).abs() < 1e-5);
        assert_eq!(
            (spacing(0.05), spacing(0.4), spacing(3.0)),
            (0.15, 0.4, 0.8)
        );
    }

    #[test]
    fn variation_is_small_and_off_at_zero() {
        assert_eq!(humanize(0.0, [0.9, 0.9]), (1.0, 1.0));
        let (lo, hi) = (humanize(1.0, [0.0; 2]), humanize(1.0, [1.0; 2]));
        assert!((lo.0 - 0.97).abs() < 1e-5 && (hi.0 - 1.03).abs() < 1e-5);
        assert!((lo.1 - 0.88).abs() < 1e-5 && (hi.1 - 1.12).abs() < 1e-5);
        assert!((0..100).all(|_| (0.0..=1.0).contains(&random())));
    }

    #[test]
    fn the_heartbeat_glides_to_its_target() {
        let mut bpm = 60.0;
        let first = glide(bpm, 120.0);
        assert!(first > 60.0 && first < 90.0, "no jump");
        for _ in 0..30 {
            let next = glide(bpm, 120.0);
            assert!(next > bpm || next == 120.0);
            bpm = next;
        }
        assert_eq!(bpm, 120.0);
        assert!(glide(120.0, 45.0) < 120.0);
        assert_eq!(glide(45.2, 45.0), 45.0);
    }
}
