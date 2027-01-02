//! What is tested: species, formats of patches, and the cases made of them.
//!
//! Every case has its own events and animation, so that the result tells which format did it:
//!
//! ```text
//! case          start event        done event              animation file
//! character Nem PTSF_Nem_b         PTSF_Nem_b_done         animations/PTSFNem/ptsf_nem_b.hkx
//! character NemX2 (no transition)  PTSF_NemX2_b ...         the same file as `Nem`
//! ```
use behavior_patch::{
    Addition, Motion, Pair, PairKind, Play, Sent,
    fnis::{self, Animation, Entry, Step, StepOption, Value, What},
};
use localization::Key;
mod species;
pub use species::{CHARACTER, DRAUGR, MORE_CREATURES, PAIR_CREATURES, Species, TROLL, Template};

use crate::kind::{ANIM_OBJECT, ANIM_VAR, KNOWN, Kind, TRIGGER_SOUND, TRIGGERS, alternate};

/// A format of patches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    /// `FNIS_<mod>_List.txt` and the behavior that FNIS for modders makes from it
    Fnis,
    /// `Nemesis_Engine/mod/<code>/`
    Nemesis,
    /// `Pandora_Engine/mod/<code>/patches/*.xml`
    PandoraPatch,
    /// `Nemesis_Engine/mod/<code>/`, with the syntax of animation data that only Pandora and d-merge know
    PandoraNemesis,
    /// `Nemesis_EngineExt/mod/<code>/`, which only d-merge reads: it can patch all character files
    NemesisExt,
    /// `nemesis_engine/mods/<code>/`, which only the rewritten Nemesis reads: it can patch all character files
    Nemx,
}

impl Format {
    pub const ALL: [Self; 6] =
        [Self::Fnis, Self::Nemesis, Self::PandoraPatch, Self::PandoraNemesis, Self::NemesisExt, Self::Nemx];

    /// In event names, e.g. `PTSF_Nem_b`.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::Fnis => "Fnis",
            Self::Nemesis => "Nem",
            Self::PandoraPatch => "Pan",
            Self::PandoraNemesis => "Pns",
            Self::NemesisExt => "Ext",
            Self::Nemx => "Nmx",
        }
    }

    /// For people, e.g. in the results.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fnis => "FNIS",
            Self::Nemesis => "Nemesis",
            Self::PandoraPatch => "Pandora patch",
            Self::PandoraNemesis => "Pandora Nemesis syntax",
            Self::NemesisExt => "Nemesis Ext",
            Self::Nemx => "New Nemesis",
        }
    }

    /// The mod code: 4 to 6 letters and digits, not `vanilla` (the rule of the Nemesis sub-tools).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Fnis => "ptsff", // Only for the folder of the animations: FNIS has no mod code.
            Self::Nemesis => "ptsfn",
            Self::PandoraPatch => "ptsfp",
            Self::PandoraNemesis => "ptsfs",
            Self::NemesisExt => "ptsfe",
            Self::Nemx => "ptsfr",
        }
    }

    /// What the animation shows, in game.
    #[must_use]
    pub const fn motion(self) -> Key {
        match self {
            Self::Fnis => Key::TestModMotionRightArm,
            Self::Nemesis => Key::TestModMotionLeftArm,
            Self::PandoraPatch => Key::TestModMotionBothArms,
            Self::PandoraNemesis => Key::TestModMotionBothForward,
            Self::NemesisExt => Key::TestModMotionLeftForward,
            Self::Nemx => Key::TestModMotionRightForward,
        }
    }
}

/// How a case is broken on purpose, to see that the test says ❌.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Broken {
    /// The animation is not in `animationNames` of the character. Does the done event come anyway?
    NoAnimationPath,
    /// There is no transition to the state: nothing can happen.
    NoTransition,
    /// The animation file is missing.
    NoFile,
}

impl Broken {
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::NoAnimationPath => "X1",
            Self::NoTransition => "X2",
            Self::NoFile => "X3",
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NoAnimationPath => "broken: path not registered",
            Self::NoTransition => "broken: no transition",
            Self::NoFile => "broken: animation file missing",
        }
    }
}

/// An animation of the game, in the character file of its species.
#[derive(Debug, Clone, Copy)]
pub struct GameAnimation {
    /// As `animationNames` has it.
    pub path: &'static str,
    /// Seconds
    pub duration: f32,
    /// What it shows, with the motion of the formats of Nemesis: see [`Format::motion`].
    pub motion: Key,
}

/// For the creatures whose character files no Nemesis patch can reach: an animation that stays in its place, and
/// looks like no idle that the creature does by itself all the time.
fn game_animation(species: &str) -> Option<GameAnimation> {
    const THREATENS: Key = Key::TestModMotionThreaten;
    let (path, duration, motion) = match species {
        "troll" => ("SpecialIdle_H2H_Flail.HKX", 3.666_667, Key::TestModMotionFlail),
        "falmer" => ("IdleScratch1.HKX", 3.666_667, Key::TestModMotionScratch),
        "giant" => ("AggroWarning1.HKX", 3.5, THREATENS),
        "spriggan" => ("AggroWarning.hkx", 2.133_333, THREATENS),
        "bear" => ("IdleShake.HKX", 1.666_667, Key::TestModMotionShake),
        "wolf" => ("AggroWarning1.hkx", 2.333_333, THREATENS),
        "sabrecat" => ("AggroWarning1.hkx", 3.333_333, THREATENS),
        "deer" => ("AggroWarning1.HKX", 2.666_667, THREATENS),
        "skeever" => ("AggroWarning1.hkx", 2.6, THREATENS),
        "chicken" => ("Idle_Fulbody1.HKX", 2.666_667, Key::TestModMotionBody),
        _ => return None,
    };
    Some(GameAnimation { path, duration, motion })
}

/// One test: an actor plays one animation that one patch added.
#[derive(Debug, Clone, Copy)]
pub struct Case {
    pub species: &'static Species,
    pub format: Format,
    /// The FNIS kind. The other formats have the same as FNIS `b`, `pa` and `km`.
    pub kind: Kind,
    pub broken: Option<Broken>,
}

impl Case {
    /// `Nem`, `NemX2`
    #[must_use]
    pub fn tag(&self) -> String {
        let broken = self.broken.map_or("", Broken::tag);
        format!("{}{broken}", self.format.tag())
    }

    /// `pa` or `km` of a human and a creature?
    ///
    /// Both have a line of the same event in their list, and the human starts it. All creatures share the graph
    /// of the human, so the event and the file have the name of the creature.
    #[must_use]
    pub fn is_creature_pair(&self) -> bool {
        self.kind.is_paired() && !self.species.files.is_character()
    }

    /// The kind in the names of events and files: `b`, `troll_km`.
    fn kind_name(&self) -> String {
        let kind = self.kind.name();
        if self.is_creature_pair() { format!("{}_{kind}", self.species.files.name) } else { kind.to_owned() }
    }

    /// The event that starts it, e.g. `PTSF_Nem_b`. The same for all species (each has its own graph), except
    /// those of [`Self::is_creature_pair`].
    #[must_use]
    pub fn start_event(&self) -> String {
        format!("PTSF_{}_{}", self.tag(), self.kind_name())
    }

    /// The event of a line of the list: the start event, then `PTSF_Fnis_s2`, ...
    #[must_use]
    pub fn step_event(&self, step: usize) -> String {
        match step {
            0 => self.start_event(),
            _ => format!("{}{}", self.start_event(), step.saturating_add(1)),
        }
    }

    /// The event at the end of the animation, that the script waits for.
    #[must_use]
    pub fn done_event(&self) -> String {
        format!("{}_done", self.start_event())
    }

    /// The name of the clip generator, and of the clip in the animation data. That of FNIS is made from the
    /// namespace and the file: `PTSF_ptsf_fnis_md`.
    #[must_use]
    pub fn clip_name(&self) -> String {
        match self.format {
            Format::Fnis => fnis::clip_name(&self.anim_folder(), &self.step_file(0)),
            _ => format!("{}_Clip", self.start_event()),
        }
    }

    /// The folder of the animation in `animations/`: the FNIS namespace for FNIS.
    #[must_use]
    pub fn anim_folder(&self) -> String {
        match (self.format, self.broken) {
            // A file that no other case registers.
            (_, Some(broken @ (Broken::NoFile | Broken::NoAnimationPath))) => format!("PTSF{}", broken.tag()),
            // Only d-merge reads them: a mod of their own, so that the others go on.
            (Format::Fnis, None) if self.is_creature_pair() => "PTSFCP".to_owned(),
            // A definition of another sort than those of the other kinds, as the mods with it have it.
            (Format::Fnis, _) if self.kind == Kind::Aa => "PTSFAA".to_owned(),
            // Not known whether Nemesis can read them, so they are a mod of their own.
            (Format::Fnis, _) if self.kind.is_with_option() => "PTSFOP".to_owned(),
            // Nemesis stops at it, so it is a mod of its own.
            (Format::Fnis, _) if self.kind == Kind::RdZ => "PTSFRZ".to_owned(),
            // As at this, the rewritten one without fixes.
            (Format::Fnis, _) if self.kind == Kind::Ch => "PTSFCH".to_owned(),
            (Format::Fnis, _) => "PTSF".to_owned(),
            (format, _) => format!("PTSF{}", format.tag()),
        }
    }

    /// File name of the animation. Broken cases look like their format.
    #[must_use]
    pub fn anim_file(&self) -> String {
        match self.broken {
            Some(Broken::NoFile) => format!("ptsf_missing_{}.hkx", self.kind.name()),
            Some(Broken::NoAnimationPath) => format!("ptsf_unregistered_{}.hkx", self.kind.name()),
            _ => format!("ptsf_{}_{}.hkx", self.format.tag().to_lowercase(), self.kind_name().to_lowercase()),
        }
    }

    /// File of a line of the list. Kinds of one line have [`Self::anim_file`].
    #[must_use]
    pub fn step_file(&self, step: usize) -> String {
        match self.kind.steps() {
            _ if self.kind == Kind::Aa => format!("{}{step}_{}", alternate::PREFIX, alternate::REPLACES),
            _ if self.kind == Kind::Known => format!("..\\{}", KNOWN.path),
            _ if self.kind == Kind::Sub => format!("sub\\{}", self.anim_file()),
            0 | 1 => self.anim_file(),
            _ => {
                format!("ptsf_{}_{}{}.hkx", self.format.tag().to_lowercase(), self.kind.name(), step.saturating_add(1))
            }
        }
    }

    /// The animation of the game that the case plays, if a patch of its format cannot register one of its own. As the
    /// Nemesis patches for these creatures do: they add states, not animations.
    #[must_use]
    pub fn game_animation(&self) -> Option<GameAnimation> {
        if self.kind == Kind::Known {
            return Some(KNOWN);
        }
        let is_nemesis = matches!(self.format, Format::Nemesis | Format::PandoraNemesis);
        let files = self.species.files;
        let applies = is_nemesis && !self.kind.is_paired() && !files.nemesis_knows_characters;
        if applies { game_animation(files.name) } else { None }
    }

    /// Seconds
    fn duration(&self) -> f32 {
        self.game_animation().map_or(DURATION, |animation| animation.duration)
    }

    /// e.g. `Animations\PTSFNem\ptsf_nem_b.hkx`, as `animationNames` and clip generators have it.
    #[must_use]
    pub fn anim_game_path(&self) -> String {
        if let Some(animation) = self.game_animation() {
            return format!("Animations\\{}", animation.path);
        }
        fnis::animation_path(&self.anim_folder(), &self.step_file(0))
    }

    /// For people: `character / Nemesis / b`, `character / Nemesis / b (broken: no transition)`.
    #[must_use]
    pub fn label(&self) -> String {
        let broken = self.broken.map_or_default(|broken| format!(" ({})", broken.label()));
        format!("{} / {} / {}{broken}", self.species.files.name, self.format.label(), self.kind.name())
    }

    /// What it looks like.
    #[must_use]
    pub fn motion(&self) -> Key {
        if let Some(animation) = self.game_animation() {
            return animation.motion;
        }
        match self.format {
            Format::Fnis => self.kind.motion(),
            _ if self.kind == Kind::T => Key::TestModMotionHammerDagger,
            format if self.kind == Kind::B => format.motion(),
            _ => self.kind.motion(),
        }
    }

    /// How the game moves the actor by the animation data of the clip.
    #[must_use]
    pub fn motion_data(&self) -> Option<Motion> {
        let mut motion = match self.format {
            Format::Fnis | Format::PandoraPatch => self.kind.motion_data(),
            _ if self.kind == Kind::B => Kind::Md.motion_data(),
            _ => self.kind.motion_data(),
        }?;
        // Preserve fractional time. A trigger halfway through a 3 s clip must occur at 1 s in a 2 s clip.
        if let Some(animation) = self.game_animation() {
            let part = animation.duration / DURATION;
            motion.moves.iter_mut().for_each(|(time, _)| *time *= part);
            motion.turns.iter_mut().for_each(|(time, _)| *time *= part);
        }
        Some(motion)
    }

    fn sends(&self) -> Vec<Sent> {
        let mut sends = Vec::new();
        if self.kind == Kind::T {
            sends.extend(self.trigger_events().iter().zip(TRIGGERS).map(|(event, (_, time))| Sent::new(event, time)));
            sends.push(Sent::new(TRIGGER_SOUND.0, TRIGGER_SOUND.1));
            if self.format != Format::Fnis {
                let payload = |event, time| Sent { payload: Some(ANIM_OBJECT.to_owned()), ..Sent::new(event, time) };
                sends.extend([payload("AnimObjLoad", 0.3), payload("AnimObjDraw", 0.6)]);
                sends.push(Sent::new("AnimObjectUnequip", 2.2));
            }
        }
        sends.push(Sent::new(&self.done_event(), self.duration() - DONE_BEFORE_END));
        sends
    }

    /// Those that must come before the done event, in this order.
    #[must_use]
    pub fn trigger_events(&self) -> Vec<String> {
        if self.kind != Kind::T {
            return Vec::new();
        }
        let start = self.start_event();
        TRIGGERS.iter().map(|(tag, _)| format!("{start}{tag}")).collect()
    }

    /// For the patches of Nemesis and Pandora.
    #[must_use]
    pub fn addition(&self) -> Addition {
        if self.kind.is_paired() {
            return Addition::Pair(Pair {
                second: self.species.files,
                kind: if self.kind == Kind::Km { PairKind::KillMove } else { PairKind::Paired },
                event: self.start_event(),
                animation: self.anim_game_path(),
                duration: DURATION,
                sends: self.sends(),
            });
        }
        Addition::Play(Play {
            clip: self.clip_name(),
            sends: self.sends(),
            motion: self.motion_data(),
            object: self.kind.object(0).map(str::to_owned),
            has_transition: self.broken != Some(Broken::NoTransition),
            // `NoTransition` plays the animation of its format, which that format registers.
            registers: self.broken.is_none() && self.game_animation().is_none(),
            ..Play::new(self.species.files, &self.start_event(), &self.anim_game_path(), self.duration())
        })
    }

    /// For an FNIS list: its definition, after the `AnimVar`s that it needs.
    #[must_use]
    pub fn fnis_entries(&self) -> Vec<Entry> {
        let what = match self.kind.list_kind() {
            Some(kind) => What::Animation(Animation {
                kind,
                steps: (0..self.kind.steps()).map(|step| self.step(step)).collect(),
                duration: DURATION,
                sends: if self.kind.has_done_trigger() { self.sends() } else { Vec::new() },
                motion: self.motion_data(),
                z_angles: self.kind == Kind::RdZ,
                known: self.kind == Kind::Known,
                in_archive: self.kind == Kind::Bsa,
            }),
            None if self.kind == Kind::Aa => What::Alternate {
                prefix: alternate::PREFIX.to_owned(),
                groups: vec![(alternate::GROUP.to_owned(), alternate::SLOTS.len())],
            },
            None => What::Variable { name: ANIM_VAR.0.to_owned(), value: Value::Int32(ANIM_VAR.1) },
        };

        let options = (0..self.kind.steps()).flat_map(|step| self.kind.options(step));
        let variables = options.filter_map(|option| match option {
            StepOption::Active(name) => Some(What::Variable { name, value: Value::Bool(false) }),
            _ => None,
        });
        let comment = format!("{} ({})", self.label(), self.motion().english());
        variables.chain([what]).map(|what| Entry { comment: comment.clone(), what }).collect()
    }

    fn step(&self, step: usize) -> Step {
        Step {
            event: self.step_event(step),
            file: self.step_file(step),
            object: self.kind.object(step).map(str::to_owned),
            object_of_second: self.kind.object_of_second().map(str::to_owned),
            options: self.kind.options(step),
        }
    }
}

/// Seconds of each test animation.
pub const DURATION: f32 = 3.0;
/// Seconds before the end, when the done event is sent.
pub const DONE_BEFORE_END: f32 = 0.3;
/// The formats of Nemesis with `pa` and `km` too, of the species that Nemesis knows: an animation must be in the
/// character files of both actors. (The rewritten one could patch the others too: the draugr is there for them.)
const NEMESIS_PAIRS: [Format; 3] = [Format::Nemesis, Format::PandoraNemesis, Format::Nemx];

/// The cases of a species: `b` of each format, the other kinds of FNIS, `pa` and `km` of Nemesis, then the broken ones.
#[must_use]
pub fn cases(species: &'static Species, kinds: &[Kind], broken: bool) -> Vec<Case> {
    let mut cases = Vec::new();
    for format in Format::ALL {
        cases.push(Case { species, format, kind: Kind::B, broken: None });
    }
    for &kind in kinds.iter().filter(|&&kind| kind != Kind::B) {
        cases.push(Case { species, format: Format::Fnis, kind, broken: None });
    }
    for format in NEMESIS_PAIRS.into_iter().filter(|_| species.files.nemesis_knows_characters) {
        let pairs = kinds.iter().filter(|kind| matches!(kind, Kind::Pa | Kind::Km));
        cases.extend(pairs.map(|&kind| Case { species, format, kind, broken: None }));
    }
    // Payloads and triggers in the other formats: for humans, who have the objects.
    for format in Format::ALL.into_iter().filter(|&format| format != Format::Fnis && kinds.contains(&Kind::T)) {
        cases.extend([Kind::O, Kind::T].map(|kind| Case { species, format, kind, broken: None }));
    }
    if broken {
        let broken_case = |format, broken| Case { species, format, kind: Kind::B, broken: Some(broken) };
        cases.push(broken_case(Format::Nemesis, Broken::NoAnimationPath));
        cases.push(broken_case(Format::Nemesis, Broken::NoTransition));
        cases.push(broken_case(Format::Fnis, Broken::NoFile));
    }
    cases
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_a_case() {
        let case = Case { species: &CHARACTER, format: Format::Nemesis, kind: Kind::B, broken: None };
        assert_eq!(case.start_event(), "PTSF_Nem_b");
        assert_eq!(case.done_event(), "PTSF_Nem_b_done");
        assert_eq!(case.anim_game_path(), "Animations\\PTSFNem\\ptsf_nem_b.hkx");

        let broken = Case { broken: Some(Broken::NoTransition), ..case };
        assert_eq!(broken.start_event(), "PTSF_NemX2_b");
        assert_eq!(broken.anim_game_path(), case.anim_game_path());

        let fnis = Case { format: Format::Fnis, broken: Some(Broken::NoFile), ..case };
        assert_eq!(fnis.anim_game_path(), "Animations\\PTSFX3\\ptsf_missing_b.hkx");

        let known = Case { format: Format::Fnis, kind: Kind::Known, ..case };
        assert_eq!(known.step_file(0), "..\\IdleWave.hkx");
        let sub = Case { format: Format::Fnis, kind: Kind::Sub, ..case };
        assert_eq!(sub.clip_name(), "PTSF_sub\\ptsf_fnis_sub");
        assert_eq!(sub.anim_game_path(), "Animations\\PTSF\\sub\\ptsf_fnis_sub.hkx");

        let pair = Case { species: &TROLL, format: Format::Fnis, kind: Kind::Km, broken: None };
        assert_eq!(pair.start_event(), "PTSF_Fnis_troll_km");
        assert_eq!(pair.anim_game_path(), "Animations\\PTSFCP\\ptsf_fnis_troll_km.hkx");

        let sequence = Case { format: Format::Fnis, kind: Kind::SMdRd, ..case };
        assert_eq!(sequence.step_event(1), "PTSF_Fnis_s_md_rd2");
        assert_eq!(sequence.clip_name(), "PTSF_ptsf_fnis_s_md_rd1");
        assert!(sequence.motion_data().is_some_and(|motion| motion.moves.len() == 3 && motion.turns.len() == 3));
    }

    #[test]
    fn mod_codes_follow_the_rule_of_nemesis() {
        for format in Format::ALL {
            let code = format.code();
            assert!((4..=6).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphanumeric()));
        }
    }
}
