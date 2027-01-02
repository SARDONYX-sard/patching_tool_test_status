//! FNIS list definitions and their options.

use crate::{Motion, Sent};

/// The word at the start of a line of the list (`FNIS for Modders` 6.2).
///
/// The `o` in them has two meanings. `o` is `b` with an `AnimObject`: nothing but a short form of `b -o`. In `so` and
/// `fuo` it stands for "optimized": the lines have `-o` for their objects there too, and what changes is when objects
/// come and go. With a tankard in the second and third animation of a furniture:
///
/// | Animation | `fu`: each has its own        | `fuo`: only what differs changes |
/// |-----------|-------------------------------|----------------------------------|
/// | 1         | -                             | -                                |
/// | 2         | shows it, and takes it away   | shows it                         |
/// | 3         | shows it, and takes it away   | takes it away                    |
///
/// If all animations have the same objects, both show them once and take them away after the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListKind {
    /// `b`: a basic animation
    Basic,
    /// `o`: a basic animation with an `AnimObject`
    Object,
    /// `s`: a sequence
    Sequence,
    /// `so`: a sequence that keeps the `AnimObject`s that the next animation has too
    SequenceObject,
    /// `ofa`: an offset arm
    OffsetArm,
    /// `fu`: to use a furniture. Sits down, does something, gets up
    Furniture,
    /// `fuo`: a furniture that keeps the `AnimObject`s that the next animation has too
    FurnitureObject,
    /// `ch`: on a chair
    Chair,
    /// `pa`, `km`: two actors
    Paired,
    KillMove,
}

impl ListKind {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Basic => "b",
            Self::Object => "o",
            Self::Sequence => "s",
            Self::SequenceObject => "so",
            Self::OffsetArm => "ofa",
            Self::Furniture => "fu",
            Self::FurnitureObject => "fuo",
            Self::Chair => "ch",
            Self::Paired => "pa",
            Self::KillMove => "km",
        }
    }

    /// Is it a state of `FNISIdlesBehavior`, with one clip?
    pub(super) const fn is_basic(self) -> bool {
        matches!(self, Self::Basic | Self::Object)
    }

    pub(super) const fn is_sequence(self) -> bool {
        matches!(self, Self::Sequence | Self::SequenceObject)
    }

    /// Can its lines have an `AnimObject` here? Those of sequences would have to be in the behavior too.
    pub(super) const fn has_objects(self) -> bool {
        matches!(
            self,
            Self::Object | Self::Chair | Self::Furniture | Self::FurnitureObject | Self::Paired | Self::KillMove
        )
    }

    pub(super) const fn is_paired(self) -> bool {
        matches!(self, Self::Paired | Self::KillMove)
    }
}

/// One definition of a list.
#[derive(Debug, Clone)]
pub struct Entry {
    /// A line above it.
    pub comment: String,
    pub what: What,
}

#[derive(Debug, Clone)]
pub enum What {
    Animation(Animation),
    /// `AnimVar`: a new variable of the graph, in the list and in the behavior.
    Variable {
        name: String,
        value: Value,
    },
    /// `AAprefix`, `AAset`: animations in the place of those of the game, `(group, number of slots)`. The files are
    /// `<prefix><slot>_<animation of the game>`.
    Alternate {
        prefix: String,
        groups: Vec<(String, usize)>,
    },
}

/// The value of a variable at the start, and so its type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Int32(i32),
}

impl Value {
    /// As `AnimVar` lines and `VARIABLE_TYPE_...` have it.
    pub(super) const fn type_name(self) -> &'static str {
        match self {
            Self::Bool(_) => "BOOL",
            Self::Int32(_) => "INT32",
        }
    }

    pub(super) fn word(self) -> i32 {
        match self {
            Self::Bool(value) => i32::from(value),
            Self::Int32(value) => value,
        }
    }
}

/// An animation, or those that belong together: the steps of a sequence, or of a furniture.
#[derive(Debug, Clone)]
pub struct Animation {
    pub kind: ListKind,
    /// A line each, the later ones with `+`.
    pub steps: Vec<Step>,
    /// Seconds of each step.
    pub duration: f32,
    /// By the last step (`-T`). FNIS drops those of an offset arm, and a chair has none.
    pub sends: Vec<Sent>,
    /// `MD` and `RD`, of each step.
    pub motion: Option<Motion>,
    /// Writes `RD <time> <degrees>`, not `RD <time> <x> <y> <z> <w>`. The same for FNIS, but Nemesis stops at it
    /// (ERR 1088), and patches nothing then.
    pub z_angles: bool,
    /// `-k`: the game or another mod has the files, and adds them to the character. The patcher does not.
    pub known: bool,
    /// `-bsa`: the files are in an archive, so FNIS does not look for them. They are added to the character all the
    /// same.
    pub in_archive: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Step {
    pub event: String,
    /// From the folder of the namespace: `wave.hkx`, `sub\wave.hkx`, or `..\mt_idle.hkx` for one of the game.
    pub file: String,
    /// An `AnimObject` of the game or of a plugin, for `o`, `fu`, `fuo`, the first step of `ch`, and the first actor of
    /// `pa` and `km`.
    pub object: Option<String>,
    /// The `AnimObject` of the second actor of `pa` and `km`: `AnimObjectTankard/2`.
    pub object_of_second: Option<String>,
    /// Only for `fu`, `fuo`, `pa` and `km`: the patcher makes their states, the behavior here does not have these.
    pub options: Vec<StepOption>,
}

/// Options of a line that are not made from the other fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepOption {
    /// `-h`: the head goes on to follow others. Without, it does not.
    HeadTracking,
    /// `-st`: the `AnimObject` stays when the animation ends.
    Sticky,
    /// `-AV<variable>`: a variable is on as long as the animation plays. Of the first step of a furniture: as long as
    /// any of them does.
    Active(String),
}

impl std::fmt::Display for StepOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::HeadTracking => f.write_str("h"),
            Self::Sticky => f.write_str("st"),
            Self::Active(variable) => write!(f, "AV{variable}"),
        }
    }
}

impl Animation {
    pub(super) fn event(&self) -> &str {
        self.steps.first().map_or("", |step| &step.event)
    }

    /// The step that ends it.
    pub(super) fn last(&self) -> &str {
        self.steps.last().map_or("", |step| &step.event)
    }
}
