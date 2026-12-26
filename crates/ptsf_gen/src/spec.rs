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
    actors::{self, ActorFiles},
    anim::Aim,
    fnis::{self, Animation, Entry, Step, StepOption, Value, What},
};

use crate::kind::{ANIM_OBJECT, ANIM_VAR, KNOWN, Kind, TRIGGER_SOUND, TRIGGERS, alternate, flyer};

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
    pub const fn motion(self) -> &'static str {
        match self {
            Self::Fnis => "right arm up",
            Self::Nemesis => "left arm up, moves forward and back",
            Self::PandoraPatch => "both arms up",
            Self::PandoraNemesis => "both arms forward, moves forward and back",
            Self::NemesisExt => "left arm forward, moves forward and back",
            Self::Nemx => "right arm forward, moves forward and back",
        }
    }
}

/// How a case is broken on purpose, to see that the test says ❌.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[expect(clippy::enum_variant_names, reason = "each says what is missing")]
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
    pub motion: &'static str,
}

/// For the creatures whose character files no Nemesis patch can reach: an animation that stays in its place, and
/// looks like no idle that the creature does by itself all the time.
fn game_animation(species: &str) -> Option<GameAnimation> {
    const THREATENS: &str = "threatens, moves forward and back";
    let (path, duration, motion) = match species {
        "troll" => ("SpecialIdle_H2H_Flail.HKX", 3.666_667, "flails its arms, moves forward and back"),
        "falmer" => ("IdleScratch1.HKX", 3.666_667, "scratches itself, moves forward and back"),
        "giant" => ("AggroWarning1.HKX", 3.5, THREATENS),
        "spriggan" => ("AggroWarning.hkx", 2.133_333, THREATENS),
        "bear" => ("IdleShake.HKX", 1.666_667, "shakes itself, moves forward and back"),
        "wolf" => ("AggroWarning1.hkx", 2.333_333, THREATENS),
        "sabrecat" => ("AggroWarning1.hkx", 3.333_333, THREATENS),
        "deer" => ("AggroWarning1.HKX", 2.666_667, THREATENS),
        "skeever" => ("AggroWarning1.hkx", 2.6, THREATENS),
        "chicken" => ("Idle_Fulbody1.HKX", 2.666_667, "moves its body, moves forward and back"),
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
    /// those of [`Self::is_creature_pair`]. Those of [`flyer`] are as that mod has them.
    #[must_use]
    pub fn start_event(&self) -> String {
        match self.kind {
            Kind::FlyerB => flyer::BASIC.to_owned(),
            Kind::FlyerS => flyer::SEQUENCE[0].to_owned(),
            _ => format!("PTSF_{}_{}", self.tag(), self.kind_name()),
        }
    }

    /// The event of a line of the list: the start event, then `PTSF_Fnis_s2`, ...
    #[must_use]
    pub fn step_event(&self, step: usize) -> String {
        match step {
            0 => self.start_event(),
            1 if self.kind == Kind::FlyerS => flyer::SEQUENCE[1].to_owned(),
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
            // As at this, the rewritten one.
            (Format::Fnis, _) if self.kind == Kind::Ch => "PTSFCH".to_owned(),
            (Format::Fnis, _) if self.kind.is_flyer() => flyer::NAMESPACE.to_owned(),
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
    pub fn motion(&self) -> &'static str {
        if let Some(animation) = self.game_animation() {
            return animation.motion;
        }
        match self.format {
            Format::Fnis => self.kind.motion(),
            _ if self.kind == Kind::T => "right arm up, with the sound of a hammer; a dagger comes and goes",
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
        // To the end of the clip.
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
        TRIGGERS.iter().map(|(tag, _)| format!("{}{tag}", self.start_event())).collect()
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
        let comment = format!("{} ({})", self.label(), self.motion());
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
/// An actor of the game that a test actor takes its looks, stats and inventory from.
///
/// The test actor has its own AI data (not aggressive), no factions and no AI packages, so that it stands
/// still and does not fight. Race, class and voice are the template's, written again for the record.
///
/// The forms are those of the plugin: `00` Skyrim.esm, `01` Dawnguard.esm, `02` Dragonborn.esm (see `plugin.rs`).
#[derive(Debug)]
pub struct Template {
    /// e.g. `male`, in the names of the actors. Empty if there is one template.
    pub label: &'static str,
    pub npc: u32,
    pub race: u32,
    pub class: u32,
    pub voice: u32,
}

/// A kind of actor: its files, and what its test animations look like.
#[derive(Debug)]
pub struct Species {
    pub files: &'static ActorFiles,
    /// Bones turned before the test motions, e.g. the arms down from the T-pose.
    pub base: &'static [Aim],
    /// The motion of each format, see [`Format::motion`].
    pub motions: fn(Format) -> &'static [Aim],
    /// The actors of the game that the test actors are made from: one row of tests for each.
    pub actors: &'static [Template],
}

const fn aim(bone: &'static str, toward: &'static str, direction: [f32; 3]) -> Aim {
    Aim { bone, toward, direction }
}

const R_ARM: (&str, &str) = ("NPC R UpperArm [RUar]", "NPC R Forearm [RLar]");
const L_ARM: (&str, &str) = ("NPC L UpperArm [LUar]", "NPC L Forearm [LLar]");

/// Arms of the skeletons with the bones of humans (character, troll, ...).
const fn arms(format: Format) -> &'static [Aim] {
    const RIGHT_UP: Aim = aim(R_ARM.0, R_ARM.1, [0.25, 0.0, 1.0]);
    const LEFT_UP: Aim = aim(L_ARM.0, L_ARM.1, [-0.25, 0.0, 1.0]);
    const RIGHT_FORWARD: Aim = aim(R_ARM.0, R_ARM.1, [0.2, 1.0, 0.0]);
    const LEFT_FORWARD: Aim = aim(L_ARM.0, L_ARM.1, [-0.2, 1.0, 0.0]);
    match format {
        Format::Fnis => &[RIGHT_UP],
        Format::Nemesis => &[LEFT_UP],
        Format::PandoraPatch => &[RIGHT_UP, LEFT_UP],
        Format::PandoraNemesis => &[RIGHT_FORWARD, LEFT_FORWARD],
        Format::NemesisExt => &[LEFT_FORWARD],
        Format::Nemx => &[RIGHT_FORWARD],
    }
}

pub static CHARACTER: Species = Species {
    files: &actors::CHARACTER,
    base: &[aim(R_ARM.0, R_ARM.1, [0.3, 0.0, -1.0]), aim(L_ARM.0, L_ARM.1, [-0.3, 0.0, -1.0])],
    motions: arms,
    actors: &[
        // Both character files are patched: a man tests `defaultmale`, a woman `defaultfemale`.
        Template { label: "male", npc: 0x0001_347D, race: 0x0001_3746, class: 0x0001_326E, voice: 0x0001_3AE6 }, // Hod
        Template { label: "female", npc: 0x0001_3BAB, race: 0x0001_3746, class: 0x0001_326B, voice: 0x0001_3ADC }, // Ysolda
    ],
};

pub static TROLL: Species = Species {
    files: &actors::TROLL,
    base: &[],
    motions: arms,
    actors: &[Template { label: "", npc: 0x0002_3ABA, race: 0x0001_3205, class: 0x0001_31E6, voice: 0x0001_F289 }], // EncTroll
};

/// The motions of the arms of a skeleton whose arms have other names than those of humans.
macro_rules! arms_named {
    ($name:ident, $right:expr, $left:expr) => {
        const fn $name(format: Format) -> &'static [Aim] {
            const RIGHT: (&str, &str) = $right;
            const LEFT: (&str, &str) = $left;
            const RIGHT_UP: Aim = aim(RIGHT.0, RIGHT.1, [0.25, 0.0, 1.0]);
            const LEFT_UP: Aim = aim(LEFT.0, LEFT.1, [-0.25, 0.0, 1.0]);
            const RIGHT_FORWARD: Aim = aim(RIGHT.0, RIGHT.1, [0.2, 1.0, 0.0]);
            const LEFT_FORWARD: Aim = aim(LEFT.0, LEFT.1, [-0.2, 1.0, 0.0]);
            match format {
                Format::Fnis => &[RIGHT_UP],
                Format::Nemesis => &[LEFT_UP],
                Format::PandoraPatch => &[RIGHT_UP, LEFT_UP],
                Format::PandoraNemesis => &[RIGHT_FORWARD, LEFT_FORWARD],
                Format::NemesisExt => &[LEFT_FORWARD],
                Format::Nemx => &[RIGHT_FORWARD],
            }
        }
    };
}

/// The motions of the neck, for animals: the head up, to the left, to the right, down.
///
/// The arms of the formats are told apart in the same way: FNIS up, Nemesis left, Pandora patch right,
/// Pandora Nemesis syntax down, Nemesis Ext up and left, New Nemesis up and right.
macro_rules! neck {
    ($name:ident, $neck:expr, $head:expr) => {
        const fn $name(format: Format) -> &'static [Aim] {
            const UP: Aim = aim($neck, $head, [0.0, 0.4, 1.0]);
            const UP_LEFT: Aim = aim($neck, $head, [-1.0, 0.3, 1.0]);
            const UP_RIGHT: Aim = aim($neck, $head, [1.0, 0.3, 1.0]);
            const LEFT: Aim = aim($neck, $head, [-1.0, 0.6, 0.2]);
            const RIGHT: Aim = aim($neck, $head, [1.0, 0.6, 0.2]);
            const DOWN: Aim = aim($neck, $head, [0.0, 0.5, -1.0]);
            match format {
                Format::Fnis => &[UP],
                Format::Nemesis => &[LEFT],
                Format::PandoraPatch => &[RIGHT],
                Format::PandoraNemesis => &[DOWN],
                Format::NemesisExt => &[UP_LEFT],
                Format::Nemx => &[UP_RIGHT],
            }
        }
    };
}

arms_named!(falmer_arms, ("NPC R UpperArm", "NPC R Forearm"), ("NPC L UpperArm", "NPC L Forearm"));
arms_named!(spider_arms, ("ArmR[01]", "ArmR[02]"), ("ArmL[01]", "ArmL[02]"));
arms_named!(ballista_legs, ("RFrontLeg1", "RFrontLeg2"), ("LFrontLeg1", "LFrontLeg2"));
// The left arm of the giant, the hagraven and the lurker has the tags of the right one in its names.
arms_named!(
    giant_arms,
    ("NPC R UpperArm [RUar]", "NPC R Forearm [RLar]"),
    ("NPC L UpperArm [RUar]", "NPC L Forearm [RLar]")
);
neck!(bear_neck, "NPC Neck1", "NPC Head");
neck!(wolf_neck, "Canine_Neck1", "Canine_Head");
neck!(sabrecat_neck, "Sabrecat_Neck[Nek0]", "Sabrecat_Head [Head]");
neck!(deer_neck, "ElkNeck1", "ElkNeck4");
neck!(chicken_neck, "Neck0", "Head");
neck!(skeever_neck, "Neck", "Head");
neck!(chaurus_flyer_neck, "ChaurusFlyerNeck", "ChaurusFlyerHead");
neck!(boar_neck, "Boar_Neck_1", "Boar_Head");
neck!(scrib_neck, "Neck [Neck]", "Head [Head]");

/// A creature with one actor of the game to test with, whose rest pose is the base of the motions.
macro_rules! creature {
    ($name:ident, $motions:ident, $template:expr) => {
        pub static $name: Species =
            Species { files: &actors::$name, base: &[], motions: $motions, actors: &[$template] };
    };
}

const fn template(npc: u32, race: u32, class: u32, voice: u32) -> Template {
    Template { label: "", npc, race, class, voice }
}

creature!(BEAR, bear_neck, template(0x0002_3A8A, 0x0001_31E8, 0x0010_6AED, 0x0001_F14E)); // EncBear
creature!(WOLF, wolf_neck, template(0x0002_3ABE, 0x0001_320A, 0x0001_31E6, 0x0001_F6A7)); // EncWolf
creature!(SABRECAT, sabrecat_neck, template(0x0002_3AB5, 0x0001_3200, 0x0001_31E6, 0x0001_920C)); // EncSabreCat
creature!(SPRIGGAN, arms, template(0x0002_3AB9, 0x0001_3204, 0x0001_31E6, 0x0001_F288)); // EncSpriggan
creature!(GIANT, giant_arms, template(0x0002_3AAE, 0x0001_31F9, 0x0001_CE17, 0x0001_F225)); // EncGiant01
creature!(FALMER, falmer_arms, template(0x0002_3A99, 0x0001_31F4, 0x0001_CE1E, 0x0001_F1D2)); // EncFalmer01MeleeA
creature!(DEER, deer_neck, template(0x000C_F89D, 0x000C_F89B, 0x0001_CE1D, 0x0004_1FBA)); // EncDeer
creature!(CHICKEN, chicken_neck, template(0x000A_91A0, 0x000A_919D, 0x0001_CE1D, 0x0010_AA5F)); // EncChicken
creature!(SKEEVER, skeever_neck, template(0x0002_3AB7, 0x0001_3201, 0x0001_31E6, 0x0001_9FE5)); // EncSkeever

// Those that only play `pa` and `km`.
creature!(HAGRAVEN, giant_arms, template(0x0002_3AB0, 0x0001_31FB, 0x000A_93B3, 0x0001_F22C)); // EncHagraven
creature!(FROSTBITE_SPIDER, spider_arms, template(0x0002_3AAA, 0x0001_31F8, 0x0004_4CCB, 0x0001_F21D)); // EncFrostbiteSpider
creature!(STEAM_CENTURION, arms, template(0x0010_F9B9, 0x0001_31F1, 0x0009_0356, 0x0001_F1CF)); // EncDwarvenCenturion01
creature!(GARGOYLE, arms, template(0x0100_A2CC, 0x0100_A2C6, 0x0100_D6F6, 0x0100_F8AE)); // DLC1EncGargoyle
creature!(CHAURUS_FLYER, chaurus_flyer_neck, template(0x0100_5204, 0x0100_51FB, 0x0100_5206, 0x0001_F152)); // DLC1EncChaurusHunter
creature!(RIEKLING, falmer_arms, template(0x0203_CBA3, 0x0201_7F44, 0x0203_BD08, 0x0202_08DC)); // DLC2EncRiekling04Melee
creature!(BOAR, boar_neck, template(0x0202_403B, 0x0202_4038, 0x0010_6AED, 0x0202_4C3E)); // DLC2EncBoar01
creature!(SCRIB, scrib_neck, template(0x0201_B657, 0x0201_B658, 0x0001_31E6, 0x0201_F17B)); // DLC2EncAshHopper
creature!(LURKER, giant_arms, template(0x0201_B640, 0x0201_4495, 0x0203_183A, 0x0202_0767)); // DLC2EncLurker01
creature!(BALLISTA, ballista_legs, template(0x0203_3251, 0x0202_B014, 0x0009_0358, 0x0001_F1D0)); // DLC2EncDwarvenBallista02

pub static DRAUGR: Species = Species {
    files: &actors::DRAUGR,
    base: &[],
    motions: arms,
    // EncDraugr01Melee1HHeadM00
    actors: &[Template { label: "", npc: 0x0005_593B, race: 0x0000_0D53, class: 0x0002_3C0C, voice: 0x0001_F1CD }],
};

/// The creatures after the troll, in the order of the rows of the test cell.
pub static MORE_CREATURES: [&Species; 10] =
    [&DRAUGR, &FALMER, &GIANT, &SPRIGGAN, &BEAR, &WOLF, &SABRECAT, &DEER, &SKEEVER, &CHICKEN];

/// The other creatures with kill moves: only `pa` and `km` are tested. (The dragon is too large for the cell.)
pub static PAIR_CREATURES: [&Species; 10] = [
    &HAGRAVEN,
    &FROSTBITE_SPIDER,
    &STEAM_CENTURION,
    &GARGOYLE,
    &CHAURUS_FLYER,
    &RIEKLING,
    &BOAR,
    &SCRIB,
    &LURKER,
    &BALLISTA,
];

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

        let flyer = Case { format: Format::Fnis, kind: Kind::FlyerB, ..case };
        assert_eq!(flyer.start_event(), "FNISfl_Exit2");
        assert_eq!(flyer.clip_name(), "FNISFlyer_ptsf_fnis_flyer_b");
        assert!(flyer.motion_data().is_some_and(|motion| !motion.moves.is_empty() && !motion.turns.is_empty()));
        assert_eq!(flyer.anim_game_path(), "Animations\\FNISFlyer\\ptsf_fnis_flyer_b.hkx");
    }

    #[test]
    fn mod_codes_follow_the_rule_of_nemesis() {
        for format in Format::ALL {
            let code = format.code();
            assert!((4..=6).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphanumeric()));
        }
    }
}
