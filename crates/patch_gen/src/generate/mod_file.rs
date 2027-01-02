//! The JSON file that describes a mod. `example.json` has the usual keys.
use std::path::PathBuf;

use behavior_patch::{
    Motion, Sent,
    actors::{self, ActorFiles, PairPlace},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A format of patches.
#[derive(Debug, JsonSchema, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
#[value(rename_all = "snake_case")]
pub enum Format {
    /// A list and its behavior. Read by FNIS, Pandora and d-merge
    Fnis,
    /// `Nemesis_Engine`. Read by Nemesis, Pandora and d-merge
    Nemesis,
    /// `Pandora_Engine`. Read by Pandora
    Pandora,
    /// `Nemesis_Engine`, with the animation data as Pandora writes it. Not read by Nemesis
    PandoraNemesis,
    /// `Nemesis_EngineExt`, which can patch all creatures. Read by d-merge
    NemesisExt,
    /// `nemesis_engine/mods`, which can patch all creatures. Read by the rewritten Nemesis (2.0) only
    Nemx,
}

impl Format {
    /// As in the JSON file, and the name of its folder.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Fnis => "fnis",
            Self::Nemesis => "nemesis",
            Self::Pandora => "pandora",
            Self::PandoraNemesis => "pandora_nemesis",
            Self::NemesisExt => "nemesis_ext",
            Self::Nemx => "nemx",
        }
    }
}

/// The animations and patch formats of one Skyrim mod.
#[derive(Debug, JsonSchema, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModFile {
    /// Optional editor reference. The generator never fetches this file.
    #[serde(rename = "$schema")]
    _schema: Option<String>,
    pub name: String,
    #[serde(default)]
    pub author: String,
    /// The folder of the patch, and in the names of its objects.
    #[schemars(regex(pattern = "^[A-Za-z0-9]{4,6}$"))]
    pub code: String,
    /// The folder in `animations`, and the name in FNIS files. Default: `code`.
    #[schemars(regex(pattern = "^[A-Za-z0-9_-]+$"))]
    pub namespace: Option<String>,
    /// The ids of the new states count up from it. Default: a number that depends on `code`.
    pub first_state_id: Option<i32>,
    /// Output formats. An animation can select a subset of these formats.
    #[schemars(length(min = 1))]
    pub formats: Vec<Format>,
    /// The folder with the animation files, from the folder of the JSON file. They are copied into the mod. A file in
    /// `<source>/<actor>/` is used before one in `<source>/`.
    pub source: Option<PathBuf>,
    /// Kinds of actors that this program does not know, or knows in another way.
    #[serde(default)]
    pub actors: Vec<ActorDef>,
    #[serde(default)]
    pub animations: Vec<Item>,
    /// `AnimVar` of FNIS. Only in the format `fnis`.
    #[serde(default)]
    pub variables: Vec<Variable>,
    /// `AAprefix` and `AAset` of FNIS. Only in the format `fnis`.
    #[serde(default)]
    pub alternates: Vec<Alternate>,
}

/// What an animation is.
#[derive(Debug, JsonSchema, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemType {
    /// One actor plays it once. FNIS: `b`, or `o` if it has an `object`.
    #[default]
    Play,
    /// Two actors, a human and one of `actors`. FNIS: `pa`.
    Paired,
    /// The same, and the second one dies. FNIS: `km`.
    KillMove,
    /// FNIS: `s`
    Sequence,
    /// FNIS: `ofa`
    OffsetArm,
    /// FNIS: `fu`
    Furniture,
    /// FNIS: `ch`
    Chair,
}

#[derive(Debug, JsonSchema, Deserialize)]
#[serde(deny_unknown_fields)]
#[schemars(transform = animation_shape)]
pub struct Item {
    #[serde(default, rename = "type")]
    pub kind: ItemType,
    /// Default: `character`, all humans.
    #[serde(default = "humans")]
    #[schemars(length(min = 1))]
    pub actors: Vec<String>,
    /// Only in these. Default: in all of the mod.
    pub formats: Option<Vec<Format>>,

    /// One animation: `event`, with `file` or `path`. More than one: `steps`.
    pub event: Option<String>,
    /// In `Animations\<namespace>\`.
    pub file: Option<String>,
    /// Any path instead of `file`, as the game has it: `Animations\mt_idle.hkx`. For `fnis` it must be in `Animations`.
    pub path: Option<String>,
    #[serde(default)]
    pub steps: Vec<StepDef>,

    /// Seconds. Default: that of the file in `source`.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub duration: Option<f32>,
    /// Events that the (last) animation sends.
    #[serde(default)]
    pub sends: Vec<SentDef>,
    pub motion: Option<MotionDef>,
    /// The name of the clip. Default: `<event>_Clip`. FNIS has its own rule.
    pub clip: Option<String>,
    /// Is `path` added to the animations of the actor? `false` for one that the game or another mod has there.
    #[serde(default = "yes")]
    pub register: bool,
    /// An `AnimObject`, for `play` and `chair`.
    pub object: Option<String>,
}

// The generator accepts either a single event with one source, or a nonempty step list.
// Optional fields explicitly set to null have the same meaning as omitted fields.
fn animation_shape(schema: &mut schemars::Schema) {
    use ItemType::{Chair, KillMove, OffsetArm, Paired, Play};
    use serde_json::json;
    let object = schema.ensure_object();
    object.insert("oneOf".into(), json!([
        {
            "required":["event"],
            "properties":{"event":{"type":"string"},"steps":{"maxItems":0}},
            "oneOf":[
                {"required":["file"],"properties":{"file":{"type":"string"},"path":{"type":"null"}}},
                {"required":["path"],"properties":{"path":{"type":"string"},"file":{"type":"null"}}}
            ]
        },
        {
            "required":["steps"],
            "properties":{"steps":{"minItems":1},"event":{"type":"null"},"file":{"type":"null"},"path":{"type":"null"}}
        }
    ]));
    object.insert("if".into(), json!({"required":["register"],"properties":{"register":{"const":false}}}));
    object.insert("then".into(), json!({"required":["path"],"properties":{"path":{"type":"string"}}}));
    object.insert(
        "allOf".into(),
        json!([
            {
                "if":{"properties":{"type":{"enum":[Play,Paired,KillMove,OffsetArm]}}},
                "then":{"properties":{"steps":{"maxItems":1}}}
            },
            {
                "if":{"properties":{"type":{"const":Play}}},
                "else":{"properties":{"motion":{"type":"null"},"clip":{"type":"null"}}}
            },
            {
                "if":{"properties":{"type":{"enum":[Play,Chair]}}},
                "else":{"properties":{"object":{"type":"null"}}}
            },
            {
                "if":{"required":["type"],"properties":{"type":{"enum":[Paired,KillMove]}}},
                "then":{"properties":{"register":{"const":true}}}
            }
        ]),
    );
}

fn humans() -> Vec<String> {
    vec![actors::CHARACTER.name.to_owned()]
}

const fn yes() -> bool {
    true
}

#[derive(Debug, JsonSchema, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepDef {
    pub event: String,
    pub file: String,
}

#[derive(Debug, JsonSchema, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SentDef {
    pub event: String,
    /// Seconds from the start.
    #[schemars(range(min = 0))]
    pub time: f32,
    /// A text with it. Not for `fnis`.
    pub payload: Option<String>,
}

impl SentDef {
    pub fn to_sent(&self) -> Sent {
        Sent { event: self.event.clone(), time: self.time, payload: self.payload.clone() }
    }
}

/// How the game moves the actor.
#[derive(Debug, JsonSchema, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionDef {
    #[serde(default)]
    pub moves: Vec<Move>,
    #[serde(default)]
    pub turns: Vec<Turn>,
}

#[derive(Debug, JsonSchema, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Move {
    #[schemars(range(min = 0))]
    pub time: f32,
    /// `[right, forward, up]` from where it started.
    pub to: [f32; 3],
}

#[derive(Debug, JsonSchema, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    #[schemars(range(min = 0))]
    pub time: f32,
    pub degrees: f32,
}

impl MotionDef {
    pub fn to_motion(&self) -> Motion {
        Motion {
            moves: self.moves.iter().map(|one| (one.time, one.to)).collect(),
            turns: self.turns.iter().map(|one| (one.time, one.degrees)).collect(),
        }
    }
}

#[derive(Debug, JsonSchema, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variable {
    #[serde(default = "humans")]
    pub actors: Vec<String>,
    pub name: String,
    pub value: i32,
}

#[derive(Debug, JsonSchema, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alternate {
    #[serde(default = "humans")]
    pub actors: Vec<String>,
    pub prefix: String,
    pub groups: Vec<Group>,
}

#[derive(Debug, JsonSchema, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    /// e.g. `_mtidle`
    pub name: String,
    pub slots: usize,
    /// `<prefix><slot>_<animation of the game>.hkx`, to copy from `source`.
    #[serde(default)]
    pub files: Vec<String>,
}

/// [`ActorFiles`], as JSON. `patch_gen actors <name>` prints one.
#[derive(Debug, JsonSchema, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ActorDef {
    pub name: String,
    folder: String,
    skeleton: String,
    master: String,
    root_state_machine: String,
    characters: Vec<String>,
    #[serde(default)]
    nemesis_knows_characters: bool,
    anim_data: Vec<String>,
    return_event: String,
    return_state: Option<i32>,
    pairs: Option<PairDef>,
}

#[derive(Debug, JsonSchema, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PairDef {
    paired: String,
    kill_moves: String,
    set: Option<String>,
}

impl ActorDef {
    /// The library has actors that live as long as the program. So do these: there are a few, read once.
    pub fn leak(self) -> &'static ActorFiles {
        fn text(text: String) -> &'static str {
            text.leak()
        }
        fn list(list: Vec<String>) -> &'static [&'static str] {
            list.into_iter().map(text).collect::<Vec<_>>().leak()
        }
        Box::leak(Box::new(ActorFiles {
            name: text(self.name),
            folder: text(self.folder),
            skeleton: text(self.skeleton),
            master: text(self.master),
            root_state_machine: text(self.root_state_machine),
            characters: list(self.characters),
            nemesis_knows_characters: self.nemesis_knows_characters,
            anim_data: list(self.anim_data),
            return_event: text(self.return_event),
            return_state: self.return_state,
            pairs: self.pairs.map(|pairs| PairPlace {
                paired: text(pairs.paired),
                kill_moves: text(pairs.kill_moves),
                set: pairs.set.map(text),
            }),
        }))
    }
}

impl From<&ActorFiles> for ActorDef {
    fn from(actor: &ActorFiles) -> Self {
        let list = |list: &[&str]| list.iter().map(|&text| text.to_owned()).collect();
        Self {
            name: actor.name.to_owned(),
            folder: actor.folder.to_owned(),
            skeleton: actor.skeleton.to_owned(),
            master: actor.master.to_owned(),
            root_state_machine: actor.root_state_machine.to_owned(),
            characters: list(actor.characters),
            nemesis_knows_characters: actor.nemesis_knows_characters,
            anim_data: list(actor.anim_data),
            return_event: actor.return_event.to_owned(),
            return_state: actor.return_state,
            pairs: actor.pairs.map(|pairs| PairDef {
                paired: pairs.paired.to_owned(),
                kill_moves: pairs.kill_moves.to_owned(),
                set: pairs.set.map(str::to_owned),
            }),
        }
    }
}
