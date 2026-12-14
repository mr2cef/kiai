//! `feedback.toml`: thresholds, per-grade cues, modes and presets.
//!
//! Loading = preset base (`coach.toml`) + preset overlay + user overrides,
//! deep-merged, then validated. See `docs/FEEDBACK_MODEL.md`.

use crate::Grade;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;

const BASE: &str = include_str!("presets/coach.toml");

/// Shipped presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    Silent,
    Minimal,
    #[default]
    Coach,
    Full,
    Intuition,
    /// User-edited; based on `coach`.
    Custom,
}

impl Preset {
    pub const ALL: [Preset; 6] = [
        Preset::Silent,
        Preset::Minimal,
        Preset::Coach,
        Preset::Full,
        Preset::Intuition,
        Preset::Custom,
    ];

    fn overlay(self) -> &'static str {
        match self {
            Preset::Silent => include_str!("presets/silent.toml"),
            Preset::Minimal => include_str!("presets/minimal.toml"),
            Preset::Full => include_str!("presets/full.toml"),
            Preset::Intuition => include_str!("presets/intuition.toml"),
            Preset::Coach | Preset::Custom => "",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Off,
    Instant,
    /// Signal only after the AI has answered.
    Delayed,
    /// Instant, and moves at or worse than `teaching_undo_from` are taken back.
    Teaching,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FireOn {
    Final,
    Provisional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visual {
    None,
    Dot,
    Ring,
    Flash,
}

/// Built-in synthesized sounds (played by the UI with Web Audio).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BuiltinSound {
    Chime,
    Click,
    Thud,
    Buzz,
    Heartbeat,
}

impl BuiltinSound {
    const ALL: [(BuiltinSound, &'static str); 5] = [
        (BuiltinSound::Chime, "chime"),
        (BuiltinSound::Click, "click"),
        (BuiltinSound::Thud, "thud"),
        (BuiltinSound::Buzz, "buzz"),
        (BuiltinSound::Heartbeat, "heartbeat"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|(s, _)| *s == self).unwrap().1
    }
}

/// `"none"`, a built-in sound name, or a path to an `.ogg`/`.wav` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sound {
    None,
    Builtin(BuiltinSound),
    File(String),
}

impl fmt::Display for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Sound::None => f.write_str("none"),
            Sound::Builtin(b) => f.write_str(b.name()),
            Sound::File(p) => f.write_str(p),
        }
    }
}

impl Serialize for Sound {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Sound {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        if s == "none" {
            return Ok(Sound::None);
        }
        if let Some((b, _)) = BuiltinSound::ALL.iter().find(|(_, n)| *n == s) {
            return Ok(Sound::Builtin(*b));
        }
        let lower = s.to_ascii_lowercase();
        if lower.ends_with(".ogg") || lower.ends_with(".wav") {
            return Ok(Sound::File(s));
        }
        Err(serde::de::Error::custom(format!(
            "unknown sound {s:?} (none, chime, click, thud, buzz, heartbeat, or a .ogg/.wav path)"
        )))
    }
}

/// What happens for one grade.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CueSpec {
    pub sound: Sound,
    /// Semitones relative to the sound's base pitch.
    pub pitch: i8,
    pub volume: f32,
    /// Number of beats.
    pub repeat: u8,
    pub visual: Visual,
    pub color: String,
    pub badge: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cues {
    pub brilliant: CueSpec,
    pub excellent: CueSpec,
    pub good: CueSpec,
    pub inaccuracy: CueSpec,
    pub mistake: CueSpec,
    pub blunder: CueSpec,
}

impl Cues {
    pub fn get(&self, g: Grade) -> &CueSpec {
        match g {
            Grade::Brilliant => &self.brilliant,
            Grade::Excellent => &self.excellent,
            Grade::Good => &self.good,
            Grade::Inaccuracy => &self.inaccuracy,
            Grade::Mistake => &self.mistake,
            Grade::Blunder => &self.blunder,
        }
    }
}

/// Upper point-loss bounds (19×19) per grade; anything above `mistake` is a blunder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Thresholds {
    pub excellent: f64,
    pub good: f64,
    pub inaccuracy: f64,
    pub mistake: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UrgentCue {
    pub enabled: bool,
    pub sound: Sound,
    pub pitch: i8,
    pub repeat: u8,
    pub volume: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Heartbeat {
    pub enabled: bool,
    pub base_bpm: f32,
    pub min_bpm: f32,
    pub max_bpm: f32,
    /// 0.0 – 1.0, before `master_volume`.
    pub volume: f32,
}

/// The complete, validated feedback configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeedbackConfig {
    #[serde(default)]
    pub preset: Preset,
    pub mode: Mode,
    pub min_grade: Grade,
    pub fire_on: FireOn,
    pub max_wait_ms: u64,
    pub master_volume: f32,
    pub mute: bool,
    pub soften_when_decided: bool,
    /// Game counts as decided when |winrate − 0.5| exceeds this.
    pub decided_margin: f64,
    /// Points between best and second-best move that make a position "urgent".
    pub urgent_gap: f64,
    pub teaching_undo_from: Grade,
    pub thresholds: Thresholds,
    /// Threshold multiplier per board size (keys are sizes as strings).
    pub board_scale: BTreeMap<String, f64>,
    pub cues: Cues,
    pub urgent_cue: UrgentCue,
    pub heartbeat: Heartbeat,
}

/// Result of loading a user config.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub config: FeedbackConfig,
    /// Non-fatal: unknown keys.
    pub warnings: Vec<String>,
    /// Fatal: the config fell back to the default preset.
    pub errors: Vec<String>,
}

impl Default for FeedbackConfig {
    fn default() -> Self {
        Self::preset(Preset::Coach)
    }
}

impl FeedbackConfig {
    /// A shipped preset.
    pub fn preset(p: Preset) -> Self {
        let mut v = base_for(p);
        if let toml::Value::Table(t) = &mut v {
            t.insert("preset".into(), toml::Value::String(preset_name(p)));
        }
        v.try_into().expect("shipped presets are valid")
    }

    /// Loads a user `feedback.toml` on top of its preset. Invalid input falls
    /// back to the default preset and reports why.
    pub fn load(user_toml: &str) -> Loaded {
        match Self::try_load(user_toml) {
            Ok((config, warnings)) => Loaded {
                config,
                warnings,
                errors: vec![],
            },
            Err(errors) => Loaded {
                config: Self::default(),
                warnings: vec![],
                errors,
            },
        }
    }

    fn try_load(user_toml: &str) -> Result<(Self, Vec<String>), Vec<String>> {
        let user: toml::Value =
            toml::from_str(user_toml).map_err(|e| vec![format!("invalid TOML: {e}")])?;
        let preset = match user.get("preset") {
            None => Preset::Coach,
            Some(v) => v
                .clone()
                .try_into::<Preset>()
                .map_err(|_| vec![format!("unknown preset {v}")])?,
        };
        let mut merged = base_for(preset);
        merge(&mut merged, user);

        let mut warnings = Vec::new();
        let cfg: FeedbackConfig = serde_ignored::deserialize(merged, |path| {
            warnings.push(format!("unknown key `{path}` ignored"));
        })
        .map_err(|e: toml::de::Error| vec![e.to_string()])?;
        let errors = cfg.validate();
        if errors.is_empty() {
            Ok((cfg, warnings))
        } else {
            Err(errors)
        }
    }

    /// Serializes to TOML (for saving the settings screen).
    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).expect("config serializes")
    }

    /// Threshold multiplier for a board size (1.0 if not configured).
    pub fn scale_for(&self, size: u8) -> f64 {
        self.board_scale
            .get(&size.to_string())
            .copied()
            .unwrap_or(1.0)
    }

    /// All rule violations, empty if valid.
    pub fn validate(&self) -> Vec<String> {
        let mut e = Vec::new();
        let t = &self.thresholds;
        let bounds = [t.excellent, t.good, t.inaccuracy, t.mistake];
        if bounds.iter().any(|b| !b.is_finite() || *b <= 0.0) {
            e.push("thresholds must be positive numbers".into());
        }
        if !bounds.windows(2).all(|w| w[0] < w[1]) {
            e.push("thresholds must increase: excellent < good < inaccuracy < mistake".into());
        }
        if !(0.0..=1.0).contains(&self.master_volume) {
            e.push("master_volume must be between 0 and 1".into());
        }
        if !(self.decided_margin > 0.0 && self.decided_margin < 0.5) {
            e.push("decided_margin must be between 0 and 0.5".into());
        }
        if !is_positive(self.urgent_gap) {
            e.push("urgent_gap must be positive".into());
        }
        for (k, v) in &self.board_scale {
            if k.parse::<u8>().is_err() {
                e.push(format!("board_scale key {k:?} is not a board size"));
            }
            if !is_positive(*v) {
                e.push(format!("board_scale.{k} must be positive"));
            }
        }
        for g in Grade::ALL {
            let c = self.cues.get(g);
            let name = g.name();
            if !(0.0..=1.0).contains(&c.volume) {
                e.push(format!("cues.{name}.volume must be between 0 and 1"));
            }
            if c.repeat > 5 {
                e.push(format!("cues.{name}.repeat must be 0..5"));
            }
            if !(-24..=24).contains(&c.pitch) {
                e.push(format!("cues.{name}.pitch must be -24..24"));
            }
            if !is_hex_color(&c.color) {
                e.push(format!("cues.{name}.color must look like #rrggbb"));
            }
        }
        let u = &self.urgent_cue;
        if !(0.0..=1.0).contains(&u.volume) || u.repeat > 5 {
            e.push("urgent_cue: volume 0..1, repeat 0..5".into());
        }
        let h = &self.heartbeat;
        if !(h.min_bpm > 0.0 && h.min_bpm <= h.base_bpm && h.base_bpm <= h.max_bpm) {
            e.push("heartbeat: need 0 < min_bpm <= base_bpm <= max_bpm".into());
        }
        if !(0.0..=1.0).contains(&h.volume) {
            e.push("heartbeat: volume 0..1".into());
        }
        e
    }
}

fn preset_name(p: Preset) -> String {
    toml::Value::try_from(p)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn base_for(p: Preset) -> toml::Value {
    let mut v: toml::Value = toml::from_str(BASE).expect("base preset parses");
    let overlay: toml::Value = toml::from_str(p.overlay()).expect("overlay parses");
    merge(&mut v, overlay);
    v
}

/// Deep-merges `over` into `base` (tables merge, everything else replaces).
fn merge(base: &mut toml::Value, over: toml::Value) {
    match (base, over) {
        (toml::Value::Table(b), toml::Value::Table(o)) => {
            for (k, v) in o {
                match b.get_mut(&k) {
                    Some(existing) => merge(existing, v),
                    None => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (b, o) => *b = o,
    }
}

fn is_positive(x: f64) -> bool {
    x.is_finite() && x > 0.0
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_presets_are_valid() {
        for p in Preset::ALL {
            let c = FeedbackConfig::preset(p);
            assert!(c.validate().is_empty(), "{p:?}: {:?}", c.validate());
            assert_eq!(c.preset, p);
        }
    }

    #[test]
    fn default_is_coach_with_documented_values() {
        let c = FeedbackConfig::default();
        assert_eq!(c.mode, Mode::Instant);
        assert_eq!(c.min_grade, Grade::Inaccuracy);
        assert_eq!(c.cues.blunder.repeat, 3);
        assert_eq!(c.cues.blunder.sound, Sound::Builtin(BuiltinSound::Buzz));
        assert_eq!(c.scale_for(9), 0.5);
        assert_eq!(c.scale_for(7), 1.0);
    }

    #[test]
    fn presets_differ_as_documented() {
        assert_eq!(FeedbackConfig::preset(Preset::Silent).mode, Mode::Off);
        let m = FeedbackConfig::preset(Preset::Minimal);
        assert_eq!(m.min_grade, Grade::Mistake);
        assert_eq!(m.cues.mistake.visual, Visual::None);
        assert_eq!(m.cues.mistake.sound, Sound::Builtin(BuiltinSound::Thud));
        assert_eq!(
            FeedbackConfig::preset(Preset::Full).min_grade,
            Grade::Brilliant
        );
        let i = FeedbackConfig::preset(Preset::Intuition);
        assert!(i.heartbeat.enabled && i.urgent_cue.enabled);
        assert!(
            Grade::ALL
                .iter()
                .all(|g| i.cues.get(*g).visual == Visual::None)
        );
    }

    #[test]
    fn user_overrides_merge_onto_preset() {
        let l = FeedbackConfig::load(
            r##"
            preset = "minimal"
            master_volume = 0.3
            [cues.blunder]
            sound = "sounds/ouch.ogg"
            repeat = 1
            "##,
        );
        assert!(l.errors.is_empty(), "{:?}", l.errors);
        let c = l.config;
        assert_eq!(c.preset, Preset::Minimal);
        assert_eq!(c.min_grade, Grade::Mistake); // from preset
        assert_eq!(c.master_volume, 0.3); // from user
        assert_eq!(c.cues.blunder.sound, Sound::File("sounds/ouch.ogg".into()));
        assert_eq!(c.cues.blunder.repeat, 1);
        assert_eq!(c.cues.blunder.visual, Visual::None); // preset kept
    }

    #[test]
    fn empty_file_is_default() {
        let l = FeedbackConfig::load("");
        assert!(l.errors.is_empty() && l.warnings.is_empty());
        assert_eq!(l.config, FeedbackConfig::default());
    }

    #[test]
    fn unknown_keys_warn_but_load() {
        let l = FeedbackConfig::load("colour_blind = true\n[cues.good]\nwobble = 1\n");
        assert!(l.errors.is_empty());
        assert_eq!(l.warnings.len(), 2, "{:?}", l.warnings);
        assert!(l.warnings[0].contains("colour_blind"));
    }

    #[test]
    fn invalid_values_fall_back_with_errors() {
        let cases = [
            ("[thresholds]\ngood = 0.2\n", "increase"),
            ("master_volume = 2.0\n", "master_volume"),
            ("[cues.mistake]\ncolor = \"orange\"\n", "color"),
            ("[cues.mistake]\nrepeat = 9\n", "repeat"),
            ("[cues.mistake]\nsound = \"trumpet\"\n", "unknown sound"),
            ("mode = \"loud\"\n", "mode"),
            ("preset = \"party\"\n", "preset"),
            ("[heartbeat]\nmin_bpm = 200\n", "heartbeat"),
            ("[board_scale]\nbig = 2.0\n", "board_scale"),
            ("this is not toml", "TOML"),
        ];
        for (input, needle) in cases {
            let l = FeedbackConfig::load(input);
            assert!(
                l.errors.iter().any(|e| e.contains(needle)),
                "{input:?}: expected error containing {needle:?}, got {:?}",
                l.errors
            );
            assert_eq!(l.config, FeedbackConfig::default());
        }
    }

    #[test]
    fn round_trips_through_toml() {
        let mut c = FeedbackConfig::preset(Preset::Full);
        c.preset = Preset::Custom;
        c.cues.good.sound = Sound::File("x.wav".into());
        let l = FeedbackConfig::load(&c.to_toml());
        assert!(l.errors.is_empty() && l.warnings.is_empty(), "{l:?}");
        assert_eq!(l.config, c);
    }
}
