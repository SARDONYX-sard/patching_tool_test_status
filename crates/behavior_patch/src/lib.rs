//! Writes what a mod adds to the behaviors of Skyrim SE, in the format of each behavior patcher.
//!
//! ```text
//! what is added                       written by             as
//! Vec<Addition> { Play, Pair } ─┬──>  nemesis::nemesis_mod   Nemesis_Engine/mod/<code>/  (also Pandora's syntax,
//!                               │                            and the rewritten Nemesis: nemesis_engine/mods/<code>/)
//!                               └──>  nemesis::pandora_mod   Pandora_Engine/mod/<code>/
//! Vec<fnis::Entry>  ────────────────> fnis::fnis_mod         FNIS_<namespace>_List.txt, and its behavior
//!
//! rig::Skeleton, poses  ────────────> anim, hkx_io           animation files, for one actor or two
//! ```
//!
//! The patches of Nemesis have whole objects of the game in them. They are read from the game of the user
//! ([`GameFiles`]): nothing of the game is in this crate.
//!
//! # Example
//! An idle for humans, as a Nemesis patch:
//!
//! ```no_run
//! use behavior_patch::{actors, nemesis, Addition, Game, GameFiles, ModInfo, Play, Sent, Syntax};
//!
//! # fn main() -> Result<(), String> {
//! let game = Game::read(&GameFiles::find(None)?, [&actors::CHARACTER])?;
//! let info = ModInfo { code: "mymod", name: "My Mod", author: "me", first_state_id: 0x4000_0000 };
//! let wave = Addition::Play(Play {
//!     sends: vec![Sent::new("MyWaveDone", 1.8)],
//!     ..Play::new(&actors::CHARACTER, "MyWave", r"Animations\MyMod\wave.hkx", 2.0)
//! });
//! for (path, bytes) in nemesis::nemesis_mod(&info, &[wave], &game, Syntax::Nemesis)? {
//!     let path = std::path::Path::new("out").join(path);
//!     std::fs::create_dir_all(path.parent().unwrap()).unwrap();
//!     std::fs::write(path, bytes).unwrap();
//! }
//! # Ok(())
//! # }
//! ```
pub mod actors;
pub mod anim;
pub mod anim_sets;
pub mod fnis;
pub mod game_files;
pub use hkb_xml as hkb;
pub mod hkx_io;
pub mod nemesis;
pub mod vanilla;

use std::collections::BTreeMap;

use self::{actors::ActorFiles, hkb::PairRole};
pub use self::{
    game_files::GameFiles,
    nemesis::{Game, ModInfo, Syntax},
};

/// Files of one mod: path in the mod -> contents.
pub type Files = BTreeMap<String, Vec<u8>>;

/// An event that a clip sends.
#[derive(Debug, Clone, PartialEq)]
pub struct Sent {
    pub event: String,
    /// Seconds from its start.
    pub time: f32,
    /// A text with it (`hkbStringEventPayload`), e.g. which object `AnimObjDraw` shows. An FNIS list cannot have it.
    pub payload: Option<String>,
}

impl Sent {
    #[must_use]
    pub fn new(event: &str, time: f32) -> Self {
        Self { event: event.to_owned(), time, payload: None }
    }
}

/// How the game moves and turns the actor while a clip plays: the animation data, not the animation itself.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Motion {
    /// `(seconds, [right, forward, up])`, from where the clip started. The last one at the end of the clip.
    pub moves: Vec<(f32, [f32; 3])>,
    /// `(seconds, degrees around the vertical axis)`
    pub turns: Vec<(f32, f32)>,
}

/// `x y z w` of a turn around the vertical axis, as the animation data and `RD` lines have it.
/// A rotation by θ about +Z has quaternion `[0, 0, sin(θ/2), cos(θ/2)]`. RD may also use raw degrees.
fn quaternion(degrees: f32) -> String {
    let (sin, cos) = (degrees.to_radians() / 2.0).sin_cos();
    format!("0 0 {sin} {cos}")
}

/// Something that a mod adds to the graph of the game.
#[derive(Debug, Clone)]
pub enum Addition {
    Play(Play),
    Pair(Pair),
}

/// One actor plays an animation once, on an event.
#[derive(Debug, Clone)]
pub struct Play {
    pub actor: &'static ActorFiles,
    pub event: String,
    /// The name of the clip, also in the animation data.
    pub clip: String,
    /// e.g. `Animations\MyMod\wave.hkx`
    pub animation: String,
    /// Seconds
    pub duration: f32,
    /// Besides the event that ends it, [`ActorFiles::return_event`].
    pub sends: Vec<Sent>,
    pub motion: Option<Motion>,
    /// An `AnimObject` that is shown as long as the state is active, e.g. `AnimObjectIronDagger`. As FNIS `o`.
    pub object: Option<String>,
    /// Does the event start it? Without it, nothing goes to the state.
    pub has_transition: bool,
    /// Is the animation added to the character files? Not if another mod does it.
    pub registers: bool,
}

impl Play {
    #[must_use]
    pub fn new(actor: &'static ActorFiles, event: &str, animation: &str, duration: f32) -> Self {
        Self {
            actor,
            event: event.to_owned(),
            clip: format!("{event}_Clip"),
            animation: animation.to_owned(),
            duration,
            sends: Vec::new(),
            motion: None,
            object: None,
            has_transition: true,
            registers: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairKind {
    /// `pa` of FNIS
    Paired,
    /// `km` of FNIS: the second actor dies at the end.
    KillMove,
}

/// A human and a second actor play one animation. An Idle with the event `pa_<event>` and the second actor as its
/// target starts it: the game sends `<event>` to the target.
#[derive(Debug, Clone)]
pub struct Pair {
    /// A human or a creature.
    pub second: &'static ActorFiles,
    pub kind: PairKind,
    pub event: String,
    /// One file with the tracks of both (see [`anim::make_paired`]), in the folders of both.
    pub animation: String,
    /// Seconds
    pub duration: f32,
    /// By the clips of both actors.
    pub sends: Vec<Sent>,
}

impl Pair {
    /// `pa_<event>` for the first actor, `<event>` for the second.
    #[must_use]
    pub fn event_of(&self, role: PairRole) -> String {
        match role {
            PairRole::First => format!("pa_{}", self.event),
            PairRole::Second => self.event.clone(),
        }
    }
}
