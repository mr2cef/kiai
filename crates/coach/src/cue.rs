//! Resolves the configured cue for a grade into what the UI plays.

use crate::Grade;
use crate::config::{FeedbackConfig, Mode, Visual};
use serde::{Deserialize, Serialize};

/// A fully resolved cue. The UI plays it as-is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cue {
    /// `None` = silent.
    pub sound: Option<String>,
    pub pitch: i8,
    /// Final volume (cue volume × master volume).
    pub volume: f32,
    pub repeat: u8,
    pub visual: Visual,
    pub color: String,
    pub badge: bool,
}

/// The cue for `grade`, or `None` when feedback is off or the grade is
/// better than `min_grade`.
pub fn resolve(cfg: &FeedbackConfig, grade: Grade) -> Option<Cue> {
    if cfg.mode == Mode::Off || grade < cfg.min_grade {
        return None;
    }
    let spec = cfg.cues.get(grade);
    let volume = if cfg.mute {
        0.0
    } else {
        spec.volume * cfg.master_volume
    };
    let sound = match &spec.sound {
        _ if volume <= 0.0 || spec.repeat == 0 => None,
        s => s.resolved_in(cfg.sound_set),
    };
    Some(Cue {
        sound,
        pitch: spec.pitch,
        volume,
        repeat: spec.repeat,
        visual: spec.visual,
        color: spec.color.clone(),
        badge: spec.badge,
    })
}

/// The cue for `grade` regardless of `mode` and `min_grade`, for the
/// settings screen's preview button. Mute is ignored as well.
pub fn resolve_preview(cfg: &FeedbackConfig, grade: Grade) -> Cue {
    let preview = FeedbackConfig {
        mode: Mode::Instant,
        min_grade: Grade::Brilliant,
        mute: false,
        ..cfg.clone()
    };
    resolve(&preview, grade).expect("instant mode with min_grade brilliant resolves")
}

/// Cue played before the player moves when the position is urgent.
pub fn resolve_urgent(cfg: &FeedbackConfig) -> Option<Cue> {
    let u = &cfg.urgent_cue;
    if cfg.mode == Mode::Off || !u.enabled || cfg.mute {
        return None;
    }
    let volume = u.volume * cfg.master_volume;
    Some(Cue {
        sound: u.sound.resolved_in(cfg.sound_set),
        pitch: u.pitch,
        volume,
        repeat: u.repeat,
        visual: Visual::None,
        color: "#000000".into(),
        badge: false,
    })
}

/// In teaching mode: should this move be taken back?
pub fn should_undo(cfg: &FeedbackConfig, grade: Grade) -> bool {
    cfg.mode == Mode::Teaching && grade >= cfg.teaching_undo_from
}

/// The resolved heartbeat background loop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeartbeatCue {
    /// Library sound name or file path of one beat.
    pub sound: String,
    pub bpm: f32,
    /// Final volume (heartbeat volume × master volume).
    pub volume: f32,
}

/// The heartbeat for the player's winrate, or `None` when it is off,
/// muted or silent.
pub fn resolve_heartbeat(cfg: &FeedbackConfig, winrate: f64) -> Option<HeartbeatCue> {
    let bpm = heartbeat_bpm(cfg, winrate)?;
    let volume = cfg.heartbeat.volume * cfg.master_volume;
    let sound = cfg.heartbeat.sound.resolved_in(cfg.sound_set)?;
    (!cfg.mute && volume > 0.0).then_some(HeartbeatCue { sound, bpm, volume })
}

/// The sound played when a stone is placed, or `None` when it is off or
/// muted. Independent of `mode`: feedback can be off with the click on.
pub fn resolve_stone(cfg: &FeedbackConfig) -> Option<Cue> {
    let st = &cfg.stone;
    let volume = st.volume * cfg.master_volume;
    if !st.enabled || cfg.mute || volume <= 0.0 {
        return None;
    }
    Some(Cue {
        sound: Some(st.sound.resolved_in(cfg.sound_set)?),
        pitch: 0,
        volume,
        repeat: 1,
        visual: Visual::None,
        color: "#000000".into(),
        badge: false,
    })
}

/// The takes of the shared stone (`sound-lab/stones.py`). Move `n` plays
/// one of them, never the same take twice in a row.
pub const STONE_TAKES: [&str; 5] = [
    "goban_stone",
    "goban_stone_2",
    "goban_stone_3",
    "goban_stone_4",
    "goban_stone_5",
];

/// Which take move `n` plays: a fixed pseudo-random walk, so a game sounds
/// the same when replayed, and no take follows itself.
pub fn stone_take(n: usize) -> usize {
    let mut take = 0;
    let mut h: u64 = 0x4B49_4149_5354_4F4E; // "KIAISTON"
    for _ in 0..n {
        h ^= h >> 33;
        h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        h ^= h >> 29;
        let step = 1 + (h % (STONE_TAKES.len() as u64 - 1)) as usize;
        take = (take + step) % STONE_TAKES.len();
    }
    take
}

/// [`resolve_stone`] for move `n`: Goban's stone becomes one of its takes.
/// A custom stone sound stays as it is.
pub fn resolve_stone_for(cfg: &FeedbackConfig, n: usize) -> Option<Cue> {
    let mut cue = resolve_stone(cfg)?;
    if cue.sound.as_deref() == Some(STONE_TAKES[0]) {
        cue.sound = Some(STONE_TAKES[stone_take(n)].to_string());
    }
    Some(cue)
}

/// The sound of captured stones, played after the stone when a move
/// captures. Only with Kiai's own stone sound (a custom stone has no
/// matching capture), and as loud as the stone.
pub fn resolve_capture(cfg: &FeedbackConfig) -> Option<Cue> {
    let mut cue = resolve_stone(cfg)?;
    (cue.sound.as_deref() == Some(STONE_TAKES[0])).then(|| {
        cue.sound = Some("goban_capture".into());
        cue
    })
}

/// Heartbeat speed for the player's winrate (0..1): `base_bpm` at 50 %,
/// faster when losing, slower when winning, clamped to `min..max`.
pub fn heartbeat_bpm(cfg: &FeedbackConfig, winrate: f64) -> Option<f32> {
    let h = &cfg.heartbeat;
    if cfg.mode == Mode::Off || !h.enabled {
        return None;
    }
    let w = winrate.clamp(0.0, 1.0) as f32;
    let bpm = if w < 0.5 {
        h.base_bpm + (h.max_bpm - h.base_bpm) * (0.5 - w) * 2.0
    } else {
        h.base_bpm - (h.base_bpm - h.min_bpm) * (w - 0.5) * 2.0
    };
    Some(bpm.clamp(h.min_bpm, h.max_bpm))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Preset;

    #[test]
    fn below_min_grade_is_silent() {
        let c = FeedbackConfig::default(); // min_grade = inaccuracy
        assert_eq!(resolve(&c, Grade::Good), None);
        assert_eq!(resolve(&c, Grade::Excellent), None);
        assert!(resolve(&c, Grade::Inaccuracy).is_some());
    }

    #[test]
    fn every_grade_gets_its_own_cue_in_full_preset() {
        let c = FeedbackConfig::preset(Preset::Full);
        let cues: Vec<_> = Grade::ALL
            .iter()
            .map(|g| resolve(&c, *g).unwrap())
            .collect();
        assert_eq!(cues.len(), 6);
        assert_eq!(cues[5].repeat, 1); // blunder
        assert_eq!(cues[5].sound.as_deref(), Some("goban_blunder"));
        assert_eq!(cues[2].sound.as_deref(), Some("goban_excellent")); // good
    }

    #[test]
    fn volume_is_scaled_and_mute_silences() {
        let mut c = FeedbackConfig {
            master_volume: 0.5,
            ..Default::default()
        };
        let cue = resolve(&c, Grade::Blunder).unwrap();
        assert!((cue.volume - 0.5).abs() < 1e-6);
        c.mute = true;
        let cue = resolve(&c, Grade::Blunder).unwrap();
        assert_eq!(cue.sound, None);
        assert_eq!(cue.visual, Visual::Flash, "visuals stay when muted");
    }

    #[test]
    fn off_mode_resolves_nothing() {
        let c = FeedbackConfig::preset(Preset::Silent);
        assert!(Grade::ALL.iter().all(|g| resolve(&c, *g).is_none()));
        assert_eq!(heartbeat_bpm(&c, 0.5), None);
    }

    #[test]
    fn preview_ignores_mode_min_grade_and_mute() {
        let mut c = FeedbackConfig::preset(Preset::Silent);
        c.mute = true;
        let cue = resolve_preview(&c, Grade::Excellent);
        assert_eq!(cue.sound.as_deref(), Some("goban_excellent"));
        assert!(cue.volume > 0.0);
    }

    #[test]
    fn teaching_undo() {
        let mut c = FeedbackConfig::default();
        assert!(!should_undo(&c, Grade::Blunder));
        c.mode = Mode::Teaching;
        assert!(should_undo(&c, Grade::Blunder));
        assert!(!should_undo(&c, Grade::Mistake));
        c.teaching_undo_from = Grade::Mistake;
        assert!(should_undo(&c, Grade::Mistake));
    }

    #[test]
    fn stone_sound_follows_its_switch_and_mute_not_mode() {
        let mut c = FeedbackConfig::default();
        let st = resolve_stone(&c).unwrap();
        assert_eq!(st.sound.as_deref(), Some("goban_stone"));
        assert!((st.volume - c.master_volume).abs() < 1e-6);
        c.mode = Mode::Off;
        assert!(resolve_stone(&c).is_some());
        c.mute = true;
        assert!(resolve_stone(&c).is_none());
        assert!(resolve_stone(&FeedbackConfig::preset(crate::Preset::Silent)).is_none());
    }

    #[test]
    fn heartbeat_carries_its_sound() {
        let mut c = FeedbackConfig::default();
        c.heartbeat.enabled = true;
        assert_eq!(
            resolve_heartbeat(&c, 0.5).unwrap().sound,
            "heartbeat_natural"
        );
    }

    #[test]
    fn urgent_cue_only_when_enabled() {
        assert_eq!(resolve_urgent(&FeedbackConfig::default()), None);
        let c = FeedbackConfig::preset(Preset::Intuition);
        assert_eq!(
            resolve_urgent(&c).unwrap().sound.as_deref(),
            Some("goban_urgent")
        );
    }

    #[test]
    fn heartbeat_follows_winrate() {
        let c = FeedbackConfig::preset(Preset::Intuition);
        assert_eq!(heartbeat_bpm(&c, 0.5), Some(60.0));
        assert_eq!(heartbeat_bpm(&c, 0.0), Some(120.0));
        assert_eq!(heartbeat_bpm(&c, 1.0), Some(45.0));
        assert!(heartbeat_bpm(&c, 0.3).unwrap() > 60.0);
        assert_eq!(heartbeat_bpm(&FeedbackConfig::default(), 0.5), None);
    }

    #[test]
    fn stone_takes_vary_and_never_repeat() {
        let takes: Vec<usize> = (0..200).map(stone_take).collect();
        assert!(takes.windows(2).all(|w| w[0] != w[1]));
        for t in 0..STONE_TAKES.len() {
            assert!(takes.contains(&t), "take {t} is used");
        }
        let c = FeedbackConfig::default();
        let sounds: Vec<String> = (1..6)
            .map(|n| resolve_stone_for(&c, n).unwrap().sound.unwrap())
            .collect();
        assert!(sounds.iter().all(|s| STONE_TAKES.contains(&s.as_str())));
        assert_eq!(
            resolve_capture(&c).unwrap().sound.as_deref(),
            Some("goban_capture")
        );

        let mut own = FeedbackConfig::default();
        own.stone.sound = crate::config::Sound::File("/x/click.wav".into());
        assert_eq!(
            resolve_stone_for(&own, 3).unwrap().sound.as_deref(),
            Some("/x/click.wav")
        );
        assert_eq!(resolve_capture(&own), None);
        assert_eq!(
            resolve_capture(&FeedbackConfig::preset(Preset::Silent)),
            None
        );
    }

    #[test]
    fn sound_set_applies_to_every_cue() {
        let c = FeedbackConfig {
            sound_set: crate::SoundSet::Temple,
            heartbeat: crate::config::Heartbeat {
                enabled: true,
                ..FeedbackConfig::default().heartbeat
            },
            urgent_cue: crate::config::UrgentCue {
                enabled: true,
                ..FeedbackConfig::default().urgent_cue
            },
            ..FeedbackConfig::default()
        };
        let sound = |cue: Option<Cue>| cue.and_then(|c| c.sound);
        assert_eq!(
            sound(resolve(&c, Grade::Blunder)).as_deref(),
            Some("temple_blunder")
        );
        assert_eq!(sound(resolve_urgent(&c)).as_deref(), Some("temple_urgent"));
        assert_eq!(sound(resolve_stone(&c)).as_deref(), Some("goban_stone"));
        assert_eq!(
            resolve_heartbeat(&c, 0.5).map(|h| h.sound).as_deref(),
            Some("heartbeat_low")
        );
    }

    #[test]
    fn silence_set_keeps_the_marker_but_drops_missing_sounds() {
        let c = FeedbackConfig {
            sound_set: crate::SoundSet::Silence,
            ..FeedbackConfig::default()
        };
        let m = resolve(&c, Grade::Mistake).unwrap();
        assert_eq!(m.sound, None);
        assert_eq!(m.visual, Visual::Dot);
        assert_eq!(
            resolve(&c, Grade::Blunder).unwrap().sound.as_deref(),
            Some("silence_blunder")
        );
    }

    #[test]
    fn heartbeat_cue_respects_volume_and_mute() {
        let mut c = FeedbackConfig::preset(Preset::Intuition);
        let h = resolve_heartbeat(&c, 0.5).unwrap();
        assert_eq!(h.volume, c.heartbeat.volume * c.master_volume);
        c.mute = true;
        assert_eq!(resolve_heartbeat(&c, 0.5), None);
        c.mute = false;
        c.heartbeat.volume = 0.0;
        assert_eq!(resolve_heartbeat(&c, 0.5), None);
    }
}
