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

/// Kiai's own sounds, synthesized by `scripts/synth-sounds.py` (ADR 0004).
/// They come first in pickers; the presets use them.
pub const KIAI_SOUNDS: &[&str] = &[
    "stone_kaya",
    "kaya_tick",
    "rin",
    "bowl_bright",
    "koto",
    "mokugyo",
    "taiko",
    "temple_bell",
    "bowl_low",
    "heartbeat_soft",
];

/// Kiai's "Kosmos" set: one twin per sound of [`KIAI_SOUNDS`], same order.
pub const COSMOS_SOUNDS: &[&str] = &[
    "cosmos_stone",
    "cosmos_tick",
    "cosmos_chime",
    "cosmos_bloom",
    "cosmos_harp",
    "cosmos_drift",
    "cosmos_pulse",
    "cosmos_void",
    "cosmos_swell",
    "cosmos_heartbeat",
];

/// Which of Kiai's sound sets plays. With [`SoundSet::Cosmos`], every
/// Kiai sound a config names plays as its Kosmos twin; other library
/// sounds and user files stay as they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundSet {
    #[default]
    Kaya,
    Cosmos,
}

/// The library sound `name` plays as in `set`.
pub fn sound_in_set(name: &str, set: SoundSet) -> &str {
    match set {
        SoundSet::Kaya => name,
        SoundSet::Cosmos => KIAI_SOUNDS
            .iter()
            .position(|k| *k == name)
            .map_or(name, |i| COSMOS_SOUNDS[i]),
    }
}

/// Sounds shipped with the app (`ui/static/sounds/<name>.ogg`): Kiai's own
/// sets, then CC0 recordings (see `ui/static/sounds/CREDITS.md`).
pub const SOUND_LIBRARY: &[&str] = &[
    "stone_kaya",
    "kaya_tick",
    "rin",
    "bowl_bright",
    "koto",
    "mokugyo",
    "taiko",
    "temple_bell",
    "bowl_low",
    "heartbeat_soft",
    "cosmos_stone",
    "cosmos_tick",
    "cosmos_chime",
    "cosmos_bloom",
    "cosmos_harp",
    "cosmos_drift",
    "cosmos_pulse",
    "cosmos_void",
    "cosmos_swell",
    "cosmos_heartbeat",
    "bong_001",
    "click_001",
    "click_002",
    "click_003",
    "click_004",
    "click_005",
    "confirmation_001",
    "confirmation_002",
    "confirmation_003",
    "confirmation_004",
    "error_001",
    "error_002",
    "error_003",
    "error_004",
    "error_005",
    "error_006",
    "error_007",
    "error_008",
    "glass_001",
    "glass_002",
    "glass_003",
    "glass_004",
    "glass_005",
    "glass_006",
    "heartbeat_deep",
    "heartbeat_light",
    "impact_bell_heavy_000",
    "impact_generic_light_000",
    "impact_generic_light_001",
    "impact_generic_light_002",
    "impact_plank_medium_000",
    "impact_plank_medium_001",
    "impact_plank_medium_002",
    "impact_plate_light_000",
    "impact_punch_medium_000",
    "impact_soft_heavy_000",
    "impact_soft_heavy_001",
    "impact_soft_heavy_002",
    "impact_wood_heavy_000",
    "impact_wood_heavy_001",
    "impact_wood_heavy_002",
    "impact_wood_light_000",
    "impact_wood_light_001",
    "impact_wood_light_002",
    "impact_wood_light_003",
    "impact_wood_light_004",
    "impact_wood_medium_000",
    "impact_wood_medium_001",
    "impact_wood_medium_002",
    "pluck_001",
    "pluck_002",
    "select_001",
    "select_002",
    "select_003",
    "select_004",
    "tick_001",
    "tick_002",
    "tick_004",
];

/// Short names for library sounds. Older configs use these names.
pub const SOUND_ALIASES: &[(&str, &str)] = &[
    ("chime", "rin"),
    ("click", "mokugyo"),
    ("thud", "taiko"),
    ("buzz", "temple_bell"),
    ("heartbeat", "heartbeat_soft"),
    ("stone", "stone_kaya"),
];

/// The library sound a built-in name (alias or library name) stands for.
pub fn library_sound(name: &str) -> Option<&'static str> {
    SOUND_ALIASES
        .iter()
        .find(|(a, _)| *a == name)
        .map(|(_, n)| *n)
        .or_else(|| SOUND_LIBRARY.iter().find(|n| **n == name).copied())
}

/// `"none"`, a built-in sound (library name or alias), or a path to an
/// `.ogg`/`.wav` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sound {
    None,
    /// Kept as written (alias or library name), so a saved config reads the same.
    Builtin(String),
    File(String),
}

impl Sound {
    /// What the UI plays: a library sound name or a file path. `None` = silent.
    pub fn resolved(&self) -> Option<String> {
        self.resolved_in(SoundSet::Kaya)
    }

    /// Like [`Sound::resolved`], with Kiai's sounds taken from `set`.
    pub fn resolved_in(&self, set: SoundSet) -> Option<String> {
        match self {
            Sound::None => None,
            Sound::Builtin(b) => library_sound(b).map(|n| sound_in_set(n, set).to_string()),
            Sound::File(p) => Some(p.clone()),
        }
    }
}

impl fmt::Display for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Sound::None => f.write_str("none"),
            Sound::Builtin(b) => f.write_str(b),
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
        if library_sound(&s).is_some() {
            return Ok(Sound::Builtin(s));
        }
        let lower = s.to_ascii_lowercase();
        if lower.ends_with(".ogg") || lower.ends_with(".wav") {
            return Ok(Sound::File(s));
        }
        Err(serde::de::Error::custom(format!(
            "unknown sound {s:?} (none, a built-in sound such as chime, click, thud, buzz, heartbeat, stone, or a .ogg/.wav path)"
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

/// Sound when a stone is placed (by either player).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoneSound {
    pub enabled: bool,
    pub sound: Sound,
    /// 0.0 – 1.0, before `master_volume`.
    pub volume: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Heartbeat {
    pub enabled: bool,
    pub sound: Sound,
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
    /// Kiai's sound set: `kaya` (wood, bells) or `cosmos`.
    #[serde(default)]
    pub sound_set: SoundSet,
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
    pub stone: StoneSound,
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
        if !(0.0..=1.0).contains(&self.stone.volume) {
            e.push("stone: volume 0..1".into());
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
        assert_eq!(c.cues.blunder.repeat, 1);
        assert_eq!(c.cues.blunder.sound, Sound::Builtin("temple_bell".into()));
        assert_eq!(c.scale_for(9), 0.5);
        assert_eq!(c.scale_for(7), 1.0);
    }

    #[test]
    fn every_alias_points_into_the_library_and_names_are_unique() {
        for (alias, name) in SOUND_ALIASES {
            assert!(SOUND_LIBRARY.contains(name), "{alias} -> {name}");
            assert!(
                !SOUND_LIBRARY.contains(alias),
                "alias {alias} shadows a file"
            );
        }
        let mut sorted = SOUND_LIBRARY.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), SOUND_LIBRARY.len());
        assert_eq!(&SOUND_LIBRARY[..KIAI_SOUNDS.len()], KIAI_SOUNDS);
        let n = KIAI_SOUNDS.len();
        assert_eq!(COSMOS_SOUNDS.len(), n, "one twin per Kiai sound");
        assert_eq!(&SOUND_LIBRARY[n..2 * n], COSMOS_SOUNDS);
    }

    #[test]
    fn cosmos_set_swaps_kiai_sounds_for_their_twins() {
        let rin = Sound::Builtin("chime".into());
        assert_eq!(rin.resolved().as_deref(), Some("rin"));
        assert_eq!(
            rin.resolved_in(SoundSet::Cosmos).as_deref(),
            Some("cosmos_chime")
        );
        let other = Sound::Builtin("glass_003".into());
        assert_eq!(
            other.resolved_in(SoundSet::Cosmos).as_deref(),
            Some("glass_003")
        );
        let file = Sound::File("/x/y.ogg".into());
        assert_eq!(
            file.resolved_in(SoundSet::Cosmos).as_deref(),
            Some("/x/y.ogg")
        );
        let c = FeedbackConfig::load("sound_set = \"cosmos\"\n");
        assert!(c.errors.is_empty() && c.warnings.is_empty(), "{c:?}");
        assert_eq!(c.config.sound_set, SoundSet::Cosmos);
        assert_eq!(FeedbackConfig::default().sound_set, SoundSet::Kaya);
    }

    #[test]
    fn sounds_accept_aliases_library_names_and_files() {
        let parse = |s: &str| toml::from_str::<CueSpecSound>(&format!("sound = {s:?}"));
        #[derive(Deserialize)]
        struct CueSpecSound {
            sound: Sound,
        }
        let a = parse("chime").unwrap().sound;
        assert_eq!(a.resolved().as_deref(), Some("rin"));
        assert_eq!(a.to_string(), "chime"); // saved as written
        let l = parse("glass_003").unwrap().sound;
        assert_eq!(l.resolved().as_deref(), Some("glass_003"));
        let f = parse("/x/beep.WAV").unwrap().sound;
        assert_eq!(f, Sound::File("/x/beep.WAV".into()));
        assert_eq!(parse("none").unwrap().sound.resolved(), None);
        assert!(parse("trumpet").is_err());
    }

    #[test]
    fn presets_differ_as_documented() {
        assert_eq!(FeedbackConfig::preset(Preset::Silent).mode, Mode::Off);
        let m = FeedbackConfig::preset(Preset::Minimal);
        assert_eq!(m.min_grade, Grade::Mistake);
        assert_eq!(m.cues.mistake.visual, Visual::None);
        assert_eq!(m.cues.mistake.sound, Sound::Builtin("taiko".into()));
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
