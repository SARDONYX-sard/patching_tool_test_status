//! The kinds of FNIS animations (`FNIS for Modders` 6.2), and how each is tested.
//!
//! ```text
//! kind     files  in the FNIS behavior   made by the patcher         how it is started in game
//! b        1      yes                     -                           event
//! md, rd   1      yes (as b)              animation data              event: moves / turns, and back again
//! rd_z     1      yes (as b)              animation data              event: the same as rd, but the angles in degrees
//! s, so    2      yes (a sequence)        -                           event of the first
//! o        1      yes (with AnimObject)   -                           event
//! t        1      yes (as b)              -                           event; all its triggers must come in order
//! sub      1      yes (as b)              animation data              event: as md, its file is in a folder of the mod
//! k        -      yes (as b)              -                           event: `-k`, plays an animation of the game
//! bsa      1      yes (as b)              -                           event: `-bsa`, must be registered as others are
//! ofa      1      -                       mt_behavior                 looked at only: FNIS drops `-T` of it
//! fu, fuo  3      -                       mt_behavior (furniture)     by a furniture of its own (Idles with the
//!                                                                     events), that the actor uses
//! fu_av, .. 3     -                       mt_behavior (furniture)     as fu, with an option: `-AV` (its variable is
//!                                                                     read by the script), `-h`, `-st`, a lifting `MD`
//! ch       4      -                       mt_behavior (chair)         event, while sitting on a chair of the game;
//!                                                                     looked at only
//! pa, km   1 (2 actors)  -                0_master (creatures: theirs) an Idle with a second actor as target
//! pa_o     1 (2 actors)  -                0_master                    as pa; each actor has an object of its own
//! AnimVar  0      yes (a variable)        0_master (only d-merge)     its value read by the script
//! flyer_b, 1, 2   yes (as b, s)           animation data              event: those of FNIS Flyer, in its namespace; moves and
//! flyer_s                                                             turns
//! AA       2      -                       animations for OAR, or      the variable of the group set by the script: the
//!                                         clips; variables            idle of the game, each slot, and again
//! ```
use behavior_patch::{
    Motion,
    anim::{Aim, Body, Pose},
    fnis::{ListKind, StepOption},
};

use crate::spec::{Format, GameAnimation, Species};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    B,
    /// `b` with `MD` lines: the animation data moves the actor.
    Md,
    /// `b` with `RD` lines: the animation data turns the actor.
    Rd,
    /// [`Self::Rd`] with `RD <time> <degrees>`. Nemesis stops at it.
    RdZ,
    S,
    So,
    O,
    /// `b` with more than one trigger: events in order, a sound, and an `AnimObject` by the payloads of triggers.
    T,
    /// `b` with `MD` lines, whose file is `sub\...`: the name of the clip has the folder too.
    Sub,
    /// `b -k` with a file outside of the folder of the mod: [`KNOWN`].
    Known,
    /// `b -bsa`: only says that the file is in an archive.
    Bsa,
    Ofa,
    Fu,
    Fuo,
    /// `fu` with `-AV`: the variable [`SEATED`] is on while the actor sits.
    FuAv,
    /// `fu` with `-h`: the head follows others while the actor sits.
    FuH,
    /// `fu` with `-st`: the `AnimObject` stays after it.
    FuSt,
    /// `fu` with an `MD` that lifts the actor: the foot IK is off, as if there was `-AVI`[`FOOT_IK`].
    FuLift,
    Ch,
    Pa,
    /// `pa` with an `AnimObject` for each actor: `/2` for the second.
    PaO,
    Km,
    AnimVar,
    /// Alternate animations (`AAprefix`, `AAset`): others in the place of the standing idle.
    Aa,
    /// `b` with the namespace and the event of the `b` of FNIS Flyer: see [`flyer`].
    FlyerB,
    /// `s` with the namespace and events of the sequence of FNIS Flyer: see [`flyer`].
    FlyerS,
}

/// How the script tells that a case worked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Test {
    /// Sends the start event, and waits for the done event.
    Event,
    /// Sends the start event; only a person can tell.
    Look,
    /// Reads the variable of the graph.
    Variable,
    /// Sits down on a furniture whose Idles have the events, then gets up: its last clip sends the done event.
    Furniture,
    /// Sits down on a chair of the game, then sends the start event; only a person can tell.
    Chair,
    /// Sets the variable of an animation group: only a person can tell which idle is played.
    Alternate,
    /// `PlayIdleWithTarget` of an Idle with the start event, by a human, with a second actor.
    Paired,
}

/// The `AnimObject` that `o` shows: a dagger of the game, in the right hand.
pub const ANIM_OBJECT: &str = "AnimObjectIronDagger";
/// The `AnimObject` that `ch` shows, to eat, and the last step of `fu`.
pub const FOOD: &str = "AnimObjectBread";
/// The `AnimObject` of the second step of `fu`, and of the second and third of `fuo`.
pub const TANKARD: &str = "AnimObjectTankard";
/// What `k` plays: every human has it, and no other test looks like it.
pub const KNOWN: GameAnimation =
    GameAnimation { path: "IdleWave.hkx", duration: 2.033_333, motion: "waves with a hand" };
/// The events that `t` sends before the done event, and when. Then the sound, which the game knows by its name.
pub const TRIGGERS: [(&str, f32); 2] = [("_t1", 0.5), ("_t2", 1.5)];
pub const TRIGGER_SOUND: (&str, f32) = ("SoundPlay.NPCHumanBlacksmithHammer", 1.0);
/// The variable of `AnimVar`, and its value.
pub const ANIM_VAR: (&str, i32) = ("PTSF_FnisVar", 7);
/// The variable of `-AV` in `fu_av`: off, but while the actor sits.
pub const SEATED: &str = "PTSF_FnisSeated";
/// The variable of the game that FNIS switches off if a furniture lifts the actor.
pub const FOOT_IK: &str = "bHumanoidFootIKEnable";

/// The namespace and events of the mod FNIS Flyer, as its list has them. Nothing else of that mod is used.
///
/// That mod moves the actor with `MD` and `RD`. The game finds them by the name of the clip, `FNISFlyer_<file>`: a
/// patcher that writes the event, or the file alone, into the animation data plays its animations, but nobody flies.
/// So these always have both lines, in each step.
pub mod flyer {
    pub const NAMESPACE: &str = "FNISFlyer";
    /// Its only `b`.
    pub const BASIC: &str = "FNISfl_Exit2";
    /// The first and the last of its only `s`.
    pub const SEQUENCE: [&str; 2] = ["FNISfl_Start", "FNISfl_Exit"];
}

/// The alternate animations of `AA`: slots of the group `_mtidle`, the idle of standing humans.
pub mod alternate {
    /// Three letters, in front of the file names.
    pub const PREFIX: &str = "pts";
    pub const GROUP: &str = "_mtidle";
    /// Of `FNIS_aa._mtidle()`
    pub const GROUP_ID: i32 = 0;
    /// The animation of the game that is replaced: the only one of the group.
    pub const REPLACES: &str = "mt_idle.hkx";
    /// What each slot shows.
    pub const SLOTS: [&str; 2] = ["flaps both arms as a bird, and sways", "leans far back and spins, both arms up"];
    pub const OF_GAME: &str = "the idle of the game";
}

impl Kind {
    pub const ALL: [Self; 26] = [
        Self::B,
        Self::Md,
        Self::Rd,
        Self::RdZ,
        Self::S,
        Self::So,
        Self::O,
        Self::T,
        Self::Sub,
        Self::Known,
        Self::Bsa,
        Self::Ofa,
        Self::Fu,
        Self::Fuo,
        Self::FuAv,
        Self::FuH,
        Self::FuSt,
        Self::FuLift,
        Self::Ch,
        Self::Pa,
        Self::PaO,
        Self::Km,
        Self::AnimVar,
        Self::Aa,
        Self::FlyerB,
        Self::FlyerS,
    ];

    /// As in the list: `b`, `so`, `AnimVar`. `md` and `rd` are lines after a `b`: see [`Self::motion_data`].
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::B => "b",
            Self::Md => "md",
            Self::Rd => "rd",
            Self::RdZ => "rd_z",
            Self::S => "s",
            Self::So => "so",
            Self::O => "o",
            Self::T => "t",
            Self::Sub => "sub",
            Self::Known => "k",
            Self::Bsa => "bsa",
            Self::Ofa => "ofa",
            Self::Fu => "fu",
            Self::Fuo => "fuo",
            Self::FuAv => "fu_av",
            Self::FuH => "fu_h",
            Self::FuSt => "fu_st",
            Self::FuLift => "fu_lift",
            Self::Ch => "ch",
            Self::Pa => "pa",
            Self::PaO => "pa_o",
            Self::Km => "km",
            Self::AnimVar => "AnimVar",
            Self::Aa => "AA",
            Self::FlyerB => "flyer_b",
            Self::FlyerS => "flyer_s",
        }
    }

    /// None for those that are no animations of their own.
    #[must_use]
    pub const fn list_kind(self) -> Option<ListKind> {
        Some(match self {
            Self::B
            | Self::Md
            | Self::Rd
            | Self::RdZ
            | Self::T
            | Self::Sub
            | Self::Known
            | Self::Bsa
            | Self::FlyerB => ListKind::Basic,
            Self::S | Self::FlyerS => ListKind::Sequence,
            Self::So => ListKind::SequenceObject,
            Self::O => ListKind::Object,
            Self::Ofa => ListKind::OffsetArm,
            Self::Fu | Self::FuAv | Self::FuH | Self::FuSt | Self::FuLift => ListKind::Furniture,
            Self::Fuo => ListKind::FurnitureObject,
            Self::Ch => ListKind::Chair,
            Self::Pa | Self::PaO => ListKind::Paired,
            Self::Km => ListKind::KillMove,
            Self::AnimVar | Self::Aa => return None,
        })
    }

    /// The `AnimObject` of a step.
    ///
    /// Nobody holds anything while sitting down, so that the objects of the later steps are seen to come.
    #[must_use]
    pub const fn object(self, step: usize) -> Option<&'static str> {
        match (self, step) {
            (Self::O | Self::PaO, _) => Some(ANIM_OBJECT),
            (Self::Ch, 0) | (Self::Fu | Self::FuSt, 2) => Some(FOOD),
            (Self::Fu, 1) | (Self::Fuo, 1 | 2) => Some(TANKARD),
            _ => None,
        }
    }

    /// The `AnimObject` of the second actor.
    #[must_use]
    pub const fn object_of_second(self) -> Option<&'static str> {
        match self {
            Self::PaO => Some(TANKARD),
            _ => None,
        }
    }

    /// The options of a step that its other fields do not say.
    #[must_use]
    pub fn options(self, step: usize) -> Vec<StepOption> {
        match (self, step) {
            (Self::FuAv, 1) => vec![StepOption::Active(SEATED.to_owned())],
            (Self::FuH, 1) => vec![StepOption::HeadTracking],
            (Self::FuSt, 2) => vec![StepOption::Sticky],
            _ => Vec::new(),
        }
    }

    /// The variable that the patcher switches while the actor sits, and if it is on then.
    #[must_use]
    pub const fn active_variable(self) -> Option<(&'static str, bool)> {
        match self {
            Self::FuAv => Some((SEATED, true)),
            Self::FuLift => Some((FOOT_IK, false)),
            _ => None,
        }
    }

    /// `MD` and `RD`, always both, as in the list of FNIS Flyer. Both back to the start, so that the actor can repeat
    /// it, and before the clip ends: the state is left 0.05 seconds earlier, and what is left of the motion would add
    /// up each time.
    #[must_use]
    pub fn motion_data(self) -> Option<Motion> {
        const STAY: (f32, [f32; 3]) = (3.0, [0.0; 3]);
        match self {
            Self::Md | Self::Sub => {
                Some(Motion { moves: vec![(1.25, [0.0, 60.0, 0.0]), (2.5, [0.0; 3]), STAY], turns: vec![(3.0, 0.0)] })
            }
            Self::Rd | Self::RdZ => {
                Some(Motion { moves: vec![STAY], turns: vec![(1.25, 90.0), (2.5, 0.0), (3.0, 0.0)] })
            }
            // More than 1 upwards is lifted, for FNIS. Hardly to be seen, and down again: only the variable is tested.
            Self::FuLift => {
                Some(Motion { moves: vec![(1.5, [0.0, 0.0, 2.0]), (3.0, [0.0; 3])], turns: vec![(3.0, 0.0)] })
            }
            Self::FlyerB | Self::FlyerS => Some(Motion {
                moves: vec![(1.25, [0.0, 60.0, 0.0]), (2.5, [0.0; 3]), STAY],
                turns: vec![(1.25, 90.0), (2.5, 0.0), (3.0, 0.0)],
            }),
            _ => None,
        }
    }

    /// Animation files: one for each line of the list.
    #[must_use]
    pub const fn steps(self) -> usize {
        match self {
            Self::B
            | Self::Md
            | Self::Rd
            | Self::RdZ
            | Self::O
            | Self::T
            | Self::Sub
            | Self::Known
            | Self::Bsa
            | Self::Ofa
            | Self::Pa
            | Self::PaO
            | Self::Km
            | Self::FlyerB => 1,
            Self::S | Self::So | Self::FlyerS => 2,
            Self::Aa => alternate::SLOTS.len(),
            Self::Fu | Self::Fuo | Self::FuAv | Self::FuH | Self::FuSt | Self::FuLift => 3,
            Self::Ch => 4,
            Self::AnimVar => 0,
        }
    }

    #[must_use]
    pub const fn test(self) -> Test {
        match self {
            Self::Ofa => Test::Look,
            Self::Fu | Self::Fuo | Self::FuAv | Self::FuH | Self::FuSt | Self::FuLift => Test::Furniture,
            Self::Ch => Test::Chair,
            Self::Pa | Self::PaO | Self::Km => Test::Paired,
            Self::AnimVar => Test::Variable,
            Self::Aa => Test::Alternate,
            _ => Test::Event,
        }
    }

    /// The last line has `-T<done>/<time>`. A chair takes no options but `-o`, and FNIS writes no triggers
    /// for an offset arm (`triggers` is `null` in its `mt_behavior_TEMPLATE.txt`).
    #[must_use]
    pub const fn has_done_trigger(self) -> bool {
        !matches!(self, Self::Ofa | Self::Ch | Self::AnimVar | Self::Aa)
    }

    /// Has it the namespace of FNIS Flyer?
    #[must_use]
    pub const fn is_flyer(self) -> bool {
        matches!(self, Self::FlyerB | Self::FlyerS)
    }

    /// `fu`, `fuo`: sits down, sits, gets up.
    #[must_use]
    pub const fn is_furniture(self) -> bool {
        matches!(self.test(), Test::Furniture)
    }

    #[must_use]
    pub const fn is_paired(self) -> bool {
        matches!(self, Self::Pa | Self::PaO | Self::Km)
    }

    /// Is it another kind with an option that few mods use? These are a mod of their own: see `part_of`.
    #[must_use]
    pub const fn is_with_option(self) -> bool {
        matches!(self, Self::FuAv | Self::FuH | Self::FuSt | Self::FuLift | Self::PaO)
    }

    /// What it looks like, for the actor.
    #[must_use]
    pub const fn motion(self) -> &'static str {
        match self {
            Self::B | Self::Bsa => "right arm up",
            Self::Known => KNOWN.motion,
            Self::FlyerB => "right arm up, moves forward and back, and turns by 90 degrees and back",
            Self::Md | Self::Sub => "right arm up, moves forward and back",
            Self::Rd | Self::RdZ => "right arm up, turns by 90 degrees and back",
            Self::S | Self::So => "right arm forward, then up",
            Self::FlyerS => "right arm forward, then up; each time moves forward and back, and turns and back",
            Self::O => "right arm forward, with a dagger",
            Self::T => "right arm up, with the sound of a hammer",
            Self::Ofa => "right arm forward (offset arm)",
            Self::Fu => {
                "sits down on the chair with empty hands, both arms up with a tankard, gets up with bread, empty hands"
            }
            Self::Fuo => {
                "sits down on the chair with empty hands, both arms up with a tankard, gets up with it, empty hands"
            }
            Self::FuAv | Self::FuLift => "sits down on the chair, both arms up, gets up",
            Self::FuH => {
                "sits down on the chair; its head follows you as it sits there, but not as it sits down and gets up"
            }
            Self::FuSt => "sits down on the chair, gets up with bread, and still has it as it stands",
            Self::Ch => {
                "sitting on the chair, eats bread once; then in any order: eats twice, left arm up, both arms to the sides"
            }
            Self::Pa => "both turn once around themselves with raised arms, as in a dance",
            Self::PaO => {
                "both turn once around themselves with raised arms: the first with a dagger, the second with a tankard"
            }
            Self::Km => "the human strikes forward, the other falls over and stays down",
            Self::AnimVar => "nothing: the variable is read",
            Self::Aa => "stands as usual, then flaps both arms as a bird and sways, then leans far back and spins",
        }
    }
}

const R_ARM: (&str, &str) = ("NPC R UpperArm [RUar]", "NPC R Forearm [RLar]");
const L_ARM: (&str, &str) = ("NPC L UpperArm [LUar]", "NPC L Forearm [LLar]");

const fn aim(arm: (&'static str, &'static str), direction: [f32; 3]) -> Aim {
    Aim { bone: arm.0, toward: arm.1, direction }
}

const RIGHT_UP: Aim = aim(R_ARM, [0.25, 0.0, 1.0]);
const RIGHT_FORWARD: Aim = aim(R_ARM, [0.2, 1.0, 0.0]);
const LEFT_FORWARD: Aim = aim(L_ARM, [-0.2, 1.0, 0.0]);
const LEFT_UP: Aim = aim(L_ARM, [-0.25, 0.0, 1.0]);
const RIGHT_SIDE: Aim = aim(R_ARM, [1.0, 0.0, 0.0]);
const LEFT_SIDE: Aim = aim(L_ARM, [-1.0, 0.0, 0.0]);
/// The bones of a step of an FNIS kind, for the skeletons with the arms of humans.
#[must_use]
pub const fn arms(kind: Kind, step: usize) -> &'static [Aim] {
    match (kind, step) {
        (Kind::S | Kind::So | Kind::FlyerS, 0) | (Kind::O | Kind::Ofa, _) => &[RIGHT_FORWARD],
        _ => &[RIGHT_UP],
    }
}

/// The whole body of both actors of `pa`: once around. No other test does it.
pub const PAIR_TURN: &[(f32, Body)] =
    &[(0.0, STILL), (0.4, STILL), (2.3, Body { turn: 360.0, ..STILL }), (3.0, Body { turn: 360.0, ..STILL })];
/// The first actor of `km`, as it strikes, with the time of its arms.
pub const STRIKE: &[(f32, Body)] = &[(0.0, STILL), (0.5, STILL), (0.9, FORWARD), (1.5, FORWARD), (2.3, STILL)];
pub const STRIKE_TIMES: [f32; 5] = [0.0, 0.5, 0.9, 1.5, 2.3];
const STILL: Body = Body { turn: 0.0, lean: 0.0, roll: 0.0, forward: 0.0 };
const FORWARD: Body = Body { lean: 20.0, forward: 15.0, ..STILL };

/// The arms that strike in `km`: those that the format raises in `b`.
#[must_use]
pub const fn strike_arms(format: Format) -> &'static [Aim] {
    match format {
        Format::Fnis | Format::Nemx => &[RIGHT_FORWARD],
        Format::Nemesis | Format::NemesisExt => &[LEFT_FORWARD],
        Format::PandoraPatch | Format::PandoraNemesis => &[RIGHT_FORWARD, LEFT_FORWARD],
    }
}

/// The second actor of `km`: hit, it falls. On its back; an animal on four legs on its side; and one with legs to all
/// sides is turned over, as it would stand on them if it lay on its side.
#[must_use]
pub fn fall(species: &Species) -> [(f32, Body); 4] {
    let down = match species.files.name {
        "bear" | "wolf" | "sabrecat" | "boarriekling" | "scrib" => Body { roll: 85.0, ..STILL },
        "frostbitespider" | "dwarvenballistacenturion" => Body { roll: 180.0, ..STILL },
        _ => Body { lean: -85.0, ..STILL },
    };
    [(0.0, STILL), (0.9, STILL), (1.6, down), (3.0, down)]
}

/// What an actor does, each with its time in seconds.
pub type Keys<T> = &'static [(f32, T)];

/// A slot of `AA`: the arms, and the whole body. A loop, so it ends as it starts.
///
/// It takes the place of the standing idle, so it has to move all the time, and as no idle of the game does: a pose
/// alone was hard to tell from it.
#[must_use]
pub const fn alternate_moves(slot: usize) -> (Keys<Pose<'static>>, Keys<Body>) {
    const WINGS_UP: Pose<'_> = Pose { place: None, aims: &[&[RIGHT_UP, LEFT_UP]] };
    const WINGS_DOWN: Pose<'_> =
        Pose { place: None, aims: &[&[aim(R_ARM, [1.0, 0.0, -0.6]), aim(L_ARM, [-1.0, 0.0, -0.6])]] };
    const FLAP: &[(f32, Pose<'_>)] = &[
        (0.0, WINGS_DOWN),
        (0.375, WINGS_UP),
        (0.75, WINGS_DOWN),
        (1.125, WINGS_UP),
        (1.5, WINGS_DOWN),
        (1.875, WINGS_UP),
        (2.25, WINGS_DOWN),
        (2.625, WINGS_UP),
        (3.0, WINGS_DOWN),
    ];
    const RIGHT: Body = Body { roll: 30.0, ..STILL };
    const LEFT: Body = Body { roll: -30.0, ..STILL };
    const SWAY: &[(f32, Body)] = &[(0.0, RIGHT), (0.75, LEFT), (1.5, RIGHT), (2.25, LEFT), (3.0, RIGHT)];
    const BACK: Body = Body { lean: -45.0, ..STILL };
    // Leans back all the time as it turns: `pa` turns upright, and once only.
    const SPIN: &[(f32, Body)] =
        &[(0.0, BACK), (1.5, Body { turn: 360.0, ..BACK }), (3.0, Body { turn: 720.0, ..BACK })];
    if slot == 0 { (FLAP, SWAY) } else { (&[(0.0, WINGS_UP)], SPIN) }
}

/// Where the second actor of `pa` and `km` stands: in front of the first, facing it. Creatures need more room.
#[must_use]
pub fn second_actor_forward(species: &Species) -> f32 {
    match species.files.name {
        "character" => 80.0,
        "giant" | "dwarvensteamcenturion" | "benthiclurker" => 220.0,
        _ => 160.0,
    }
}

/// The hips on the seat of a chair of the game, whose marker is where the actor stands.
const ON_SEAT: Option<(&str, [f32; 3])> = Some(("NPC COM [COM ]", [0.0, 0.0, 39.0]));
/// The thighs forward, the feet on the floor, the hands on the thighs.
const SITTING: &[Aim] = &[
    aim(("NPC R Thigh [RThg]", "NPC R Calf [RClf]"), [0.3, 0.95, -0.1]),
    aim(("NPC L Thigh [LThg]", "NPC L Calf [LClf]"), [-0.3, 0.95, -0.1]),
    aim(("NPC R Calf [RClf]", "NPC R Foot [Rft ]"), [0.0, -0.1, -1.0]),
    aim(("NPC L Calf [LClf]", "NPC L Foot [Lft ]"), [0.0, -0.1, -1.0]),
    aim(R_ARM, [0.15, 0.1, -1.0]),
    aim(L_ARM, [-0.15, 0.1, -1.0]),
    aim(R_FOREARM, [-0.1, 0.9, -0.4]),
    aim(L_FOREARM, [0.1, 0.9, -0.4]),
];
const R_FOREARM: (&str, &str) = ("NPC R Forearm [RLar]", "NPC R Hand [RHnd]");
const L_FOREARM: (&str, &str) = ("NPC L Forearm [LLar]", "NPC L Hand [LHnd]");

const STAND: Pose<'_> = Pose { place: None, aims: &[] };
const SIT: Pose<'_> = Pose { place: ON_SEAT, aims: &[SITTING] };
const SIT_ARMS_UP: Pose<'_> = Pose { place: ON_SEAT, aims: &[SITTING, &[RIGHT_UP, LEFT_UP]] };
const SIT_LEFT_UP: Pose<'_> = Pose { place: ON_SEAT, aims: &[SITTING, &[LEFT_UP]] };
const SIT_ARMS_SIDE: Pose<'_> = Pose { place: ON_SEAT, aims: &[SITTING, &[RIGHT_SIDE, LEFT_SIDE]] };
/// The right hand at the mouth.
const SIT_EAT: Pose<'_> =
    Pose { place: ON_SEAT, aims: &[SITTING, &[aim(R_ARM, [0.08, 0.97, -0.21]), aim(R_FOREARM, [-0.53, -0.33, 0.78])]] };

/// The poses of a step of `fu`, `fuo` and `ch`, each with its time. A step starts as the one before it ends.
///
/// `fu`: sits down, sits (a loop), gets up. `ch`: start, base (a loop), and two variants, from sitting to sitting.
#[must_use]
pub const fn seat_poses(kind: Kind, step: usize) -> Option<&'static [(f32, Pose<'static>)]> {
    Some(match (kind, step) {
        (_, 0) if kind.is_furniture() => &[(0.0, STAND), (1.5, SIT), (3.0, SIT_ARMS_UP)],
        (_, 1) if kind.is_furniture() => &[(0.0, SIT_ARMS_UP), (1.5, SIT), (3.0, SIT_ARMS_UP)],
        (_, _) if kind.is_furniture() => &[(0.0, SIT_ARMS_UP), (1.0, SIT), (2.5, STAND)],
        (Kind::Ch, 0) => &[(0.0, SIT), (1.0, SIT_EAT), (2.0, SIT_EAT), (3.0, SIT)],
        (Kind::Ch, 1) => {
            &[(0.0, SIT), (0.6, SIT_EAT), (1.0, SIT_EAT), (1.5, SIT), (2.1, SIT_EAT), (2.5, SIT_EAT), (3.0, SIT)]
        }
        (Kind::Ch, 2) => &[(0.0, SIT), (1.0, SIT_LEFT_UP), (2.0, SIT_LEFT_UP), (3.0, SIT)],
        (Kind::Ch, _) => &[(0.0, SIT), (1.0, SIT_ARMS_SIDE), (2.0, SIT_ARMS_SIDE), (3.0, SIT)],
        _ => return None,
    })
}
