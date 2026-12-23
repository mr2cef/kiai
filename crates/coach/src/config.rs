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
    /// "delayed" was a mode of its own until 0.8.
    #[serde(alias = "delayed")]
    Instant,
    /// Instant, and moves at or worse than `teaching_undo_from` are taken back.
    Teaching,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visual {
    None,
    Dot,
    Ring,
    Flash,
}

/// Roles of a sound set. A config names a role (e.g. `sound = "mistake"`)
/// and it plays as the active set's sound for that role (ADR 0005).
pub const SET_ROLES: &[&str] = &[
    "stone",
    "excellent",
    "brilliant",
    "inaccuracy",
    "mistake",
    "blunder",
    "urgent",
    "heartbeat",
];

/// Kiai's sound sets, built from real recordings in `sound-lab/` (ADR 0005).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundSet {
    /// Close and dry: real stones, crotales, woodblock, tamtam.
    #[default]
    Goban,
    /// Granite, bronze and tamtam in a long stone hall.
    Temple,
    /// Crotales tuned to chords; mistakes turn dissonant and deeper.
    Crystal,
    /// Bronze and gongs slowed and deepened, reversed swells, wide space.
    Mist,
    /// Only the stone, one bronze for brilliant, a low gong for blunders.
    Silence,
}

impl SoundSet {
    pub const ALL: [SoundSet; 5] = [
        SoundSet::Goban,
        SoundSet::Temple,
        SoundSet::Crystal,
        SoundSet::Mist,
        SoundSet::Silence,
    ];

    pub fn id(self) -> &'static str {
        match self {
            SoundSet::Goban => "goban",
            SoundSet::Temple => "temple",
            SoundSet::Crystal => "crystal",
            SoundSet::Mist => "mist",
            SoundSet::Silence => "silence",
        }
    }

    /// The library sound for `role` in this set; `None` where the set is
    /// silent for it (Silence) or `role` is not a role.
    pub fn sound(self, role: &str) -> Option<&'static str> {
        if role == "heartbeat" {
            return Some(match self {
                SoundSet::Goban | SoundSet::Silence => "heartbeat_natural",
                SoundSet::Temple => "heartbeat_low",
                SoundSet::Crystal => "heartbeat_body",
                SoundSet::Mist => "heartbeat_far",
            });
        }
        // Every set shares Goban's stone (WP 4.8): the click is heard on
        // every move, so it stays the same when the cues change.
        if role == "stone" {
            return Some("goban_stone");
        }
        let file = format!("{}_{role}", self.id());
        SOUND_LIBRARY.iter().find(|n| **n == file).copied()
    }
}

/// The library sound `name` plays as in `set`: a role becomes the set's
/// sound (`None` if the set has none), any other name stays.
pub fn sound_in_set(name: &str, set: SoundSet) -> Option<&str> {
    if SET_ROLES.contains(&name) {
        set.sound(name)
    } else {
        Some(name)
    }
}

/// Sounds shipped with the app (`ui/static/sounds/<name>.ogg`): the sets'
/// recordings and the heartbeats (see `ui/static/sounds/CREDITS.md`).
pub const SOUND_LIBRARY: &[&str] = &[
    "goban_stone",
    "goban_stone_2",
    "goban_stone_3",
    "goban_stone_4",
    "goban_stone_5",
    "goban_capture",
    "goban_excellent",
    "goban_brilliant",
    "goban_inaccuracy",
    "goban_mistake",
    "goban_blunder",
    "goban_urgent",
    "temple_excellent",
    "temple_brilliant",
    "temple_inaccuracy",
    "temple_mistake",
    "temple_blunder",
    "temple_urgent",
    "crystal_excellent",
    "crystal_brilliant",
    "crystal_inaccuracy",
    "crystal_mistake",
    "crystal_blunder",
    "crystal_urgent",
    "mist_excellent",
    "mist_brilliant",
    "mist_inaccuracy",
    "mist_mistake",
    "mist_blunder",
    "mist_urgent",
    "silence_brilliant",
    "silence_blunder",
    "heartbeat_natural",
    "heartbeat_low",
    "heartbeat_body",
    "heartbeat_far",
];

/// Whether `name` is a role or a library sound.
fn is_builtin(name: &str) -> bool {
    SET_ROLES.contains(&name) || SOUND_LIBRARY.contains(&name)
}

fn is_sound_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".ogg") || lower.ends_with(".wav")
}

/// `"none"`, a built-in sound (role or library name), or a path to an
/// `.ogg`/`.wav` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sound {
    None,
    Builtin(String),
    File(String),
}

impl Sound {
    /// What the UI plays: a library sound name or a file path. `None` = silent.
    pub fn resolved(&self) -> Option<String> {
        self.resolved_in(SoundSet::default())
    }

    /// Like [`Sound::resolved`], with Kiai's sounds taken from `set`.
    pub fn resolved_in(&self, set: SoundSet) -> Option<String> {
        match self {
            Sound::None => None,
            Sound::Builtin(b) => sound_in_set(b, set).map(str::to_string),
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
        if is_builtin(&s) {
            return Ok(Sound::Builtin(s));
        }
        if is_sound_file(&s) {
            return Ok(Sound::File(s));
        }
        Err(serde::de::Error::custom(format!(
            "unknown sound {s:?} (none, a role such as stone, excellent, mistake, heartbeat, a library sound, or a .ogg/.wav path)"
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
    /// `#rrggbb`, or `auto`: the UI's theme color for the grade.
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

    pub fn get_mut(&mut self, g: Grade) -> &mut CueSpec {
        match g {
            Grade::Brilliant => &mut self.brilliant,
            Grade::Excellent => &mut self.excellent,
            Grade::Good => &mut self.good,
            Grade::Inaccuracy => &mut self.inaccuracy,
            Grade::Mistake => &mut self.mistake,
            Grade::Blunder => &mut self.blunder,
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
    /// Kiai's sound set.
    #[serde(default)]
    pub sound_set: SoundSet,
    pub mode: Mode,
    pub min_grade: Grade,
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
    /// How long the AI waits before it answers.
    pub thinking: crate::pacing::Thinking,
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
        let mut user: toml::Value =
            toml::from_str(user_toml).map_err(|e| vec![format!("invalid TOML: {e}")])?;
        let mut warnings = Vec::new();
        forget_removed(&mut user, &mut warnings);
        let preset = match user.get("preset") {
            None => Preset::Coach,
            Some(v) => v
                .clone()
                .try_into::<Preset>()
                .map_err(|_| vec![format!("unknown preset {v}")])?,
        };
        let mut merged = base_for(preset);
        merge(&mut merged, user);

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
            if c.color != AUTO_COLOR && !is_hex_color(&c.color) {
                e.push(format!(
                    "cues.{name}.color must be auto or look like #rrggbb"
                ));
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
        e.extend(self.thinking.validate());
        e
    }
}

/// Drops what earlier versions saved and this one no longer has, so that the
/// rest of the settings stays: the timing keys, and names of removed sounds
/// (the preset's sound plays instead).
fn forget_removed(v: &mut toml::Value, warnings: &mut Vec<String>) {
    let Some(table) = v.as_table_mut() else {
        return;
    };
    table.remove("fire_on");
    table.remove("max_wait_ms");
    let gone = table
        .get("sound")
        .and_then(toml::Value::as_str)
        .filter(|s| *s != "none" && !is_builtin(s) && !is_sound_file(s))
        .map(str::to_string);
    if let Some(name) = gone {
        warnings.push(format!(
            "sound {name:?} does not exist, the preset's is used"
        ));
        table.remove("sound");
    }
    for (_, inner) in table.iter_mut() {
        forget_removed(inner, warnings);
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

/// A cue color that the UI takes from its theme.
pub const AUTO_COLOR: &str = "auto";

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
        assert_eq!(c.cues.blunder.sound, Sound::Builtin("blunder".into()));
        assert_eq!(c.scale_for(9), 0.5);
        assert_eq!(c.scale_for(7), 1.0);
    }

    #[test]
    fn sound_names_are_unique() {
        for role in SET_ROLES {
            assert!(!SOUND_LIBRARY.contains(role), "role {role} shadows a file");
        }
        let mut sorted = SOUND_LIBRARY.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), SOUND_LIBRARY.len());
    }

    #[test]
    fn every_set_shares_the_goban_stone() {
        for set in SoundSet::ALL {
            assert_eq!(set.sound("stone"), Some("goban_stone"), "{set:?}");
        }
    }

    #[test]
    fn every_set_but_silence_has_every_role() {
        for set in SoundSet::ALL {
            for role in SET_ROLES {
                let s = set.sound(role);
                if let Some(n) = s {
                    assert!(SOUND_LIBRARY.contains(&n), "{set:?} {role} -> {n}");
                }
                assert!(
                    s.is_some() || set == SoundSet::Silence,
                    "{set:?} lacks {role}"
                );
            }
        }
        for role in ["stone", "brilliant", "blunder", "heartbeat"] {
            assert!(SoundSet::Silence.sound(role).is_some(), "{role}");
        }
        assert_eq!(SoundSet::Silence.sound("mistake"), None);
        assert_eq!(SoundSet::Goban.sound("glass_003"), None);
    }

    #[test]
    fn roles_play_as_the_active_set() {
        let chime = Sound::Builtin("excellent".into());
        assert_eq!(chime.resolved().as_deref(), Some("goban_excellent"));
        assert_eq!(
            chime.resolved_in(SoundSet::Temple).as_deref(),
            Some("temple_excellent")
        );
        assert_eq!(chime.resolved_in(SoundSet::Silence), None);
        let hb = Sound::Builtin("heartbeat".into());
        assert_eq!(
            hb.resolved_in(SoundSet::Mist).as_deref(),
            Some("heartbeat_far")
        );
        let fixed = Sound::Builtin("heartbeat_low".into());
        assert_eq!(
            fixed.resolved_in(SoundSet::Mist).as_deref(),
            Some("heartbeat_low")
        );
        let file = Sound::File("/x/y.ogg".into());
        assert_eq!(
            file.resolved_in(SoundSet::Crystal).as_deref(),
            Some("/x/y.ogg")
        );
        let c = FeedbackConfig::load("sound_set = \"crystal\"\n");
        assert!(c.errors.is_empty() && c.warnings.is_empty(), "{c:?}");
        assert_eq!(c.config.sound_set, SoundSet::Crystal);
        assert_eq!(FeedbackConfig::default().sound_set, SoundSet::Goban);
    }

    #[test]
    fn removed_settings_do_not_reset_the_rest() {
        let c = FeedbackConfig::load(
            "mode = \"delayed\"
fire_on = \"final\"
max_wait_ms = 300
master_volume = 0.3
\
             [cues.mistake]
sound = \"glass_003\"
volume = 0.5
",
        );
        assert!(c.errors.is_empty(), "{c:?}");
        assert_eq!(c.warnings.len(), 1, "{:?}", c.warnings);
        assert_eq!(
            (c.config.mode, c.config.master_volume),
            (Mode::Instant, 0.3)
        );
        let mistake = &c.config.cues.mistake;
        assert_eq!(mistake.sound, Sound::Builtin("mistake".into()));
        assert_eq!(mistake.volume, 0.5);
    }

    #[test]
    fn sounds_are_roles_library_names_or_files() {
        let parse = |s: &str| toml::from_str::<CueSpecSound>(&format!("sound = {s:?}"));
        #[derive(Deserialize)]
        struct CueSpecSound {
            sound: Sound,
        }
        let a = parse("excellent").unwrap().sound;
        assert_eq!(a.resolved().as_deref(), Some("goban_excellent"));
        assert_eq!(a.to_string(), "excellent"); // saved as written
        let l = parse("temple_mistake").unwrap().sound;
        assert_eq!(l.resolved().as_deref(), Some("temple_mistake"));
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
        assert_eq!(m.cues.mistake.sound, Sound::Builtin("mistake".into()));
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
