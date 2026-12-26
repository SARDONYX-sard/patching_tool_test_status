//! The plugin `PatchingToolTestStatus.esp`: a small cell with rows of test actors, and at the end of each row
//! the chains that reset it and tell its results. `coc PTSFTestCell` goes there.
//!
//! ```text
//!  reset menu start          actors along +X, facing the player
//!   |    |    |     character (male) (female) troll draugr ...   Broken on purpose (activate)
//!   |    |    |     character (male) (female) troll draugr ...   Pandora patch
//!   |    |    |     character (male) (female) troll draugr ...   Nemesis Ext
//!   |    |    |     character (male) (female) troll draugr ...   Pandora Nemesis syntax
//!   |    |    |     character (male) (female) troll draugr ...   New Nemesis
//!   |    |    |     character (male) (female) troll draugr ...   Nemesis
//!   |    |    |     pa, km of humans, of a human and a draugr         Pandora Nemesis syntax pairs (activate)
//!   |    |    |     pa, km of humans, of a human and a draugr         New Nemesis pairs (activate)
//!   |    |    |     pa, km of humans, of a human and a draugr         Nemesis pairs (activate)
//!   |    |    |     pa, km of a human and a creature of the DLCs      FNIS pairs, DLC creatures (activate)
//!   |    |    |     pa, km of a human and an animal, a machine        FNIS pairs, animals (activate)
//!   |    |    |     pa, km of two humans, of a human and a creature   FNIS pairs (activate)
//!   |    |    |     fu_av fu_h fu_st fu_lift                         FNIS, options of fu: with a chair
//!   |    |    |     o so ofa fu fuo ch AnimVar AA                FNIS, humans only; fu fuo ch: with a chair
//!   |    |    |     character (male) (female) troll draugr ...   FNIS: b and s in turn, or what the menu chose
//!            ^ the player, looking along +Y
//!
//! TES4            masters Skyrim.esm, Dawnguard.esm, Dragonborn.esm, not localized: each language has a plugin
//!                 of its own, with its texts as UTF-8
//! KYWD, FURN      PTSF_Furniture_fu, _fuo              a chair with a keyword of its own
//! ACTI            PTSF_<row>_Reset, _Menu, _StartAll or _PlayAll    script PTSF_RowControl { Actors, RowName, Menu, ... }
//! MESG            PTSF_<row>_Message
//! IDLE            one for each pair, four for each furniture
//! NPC_            PTSF_<row>_<species>_...             template: an actor of the game, script PTSF_TestActor
//! CELL PTSFTestCell
//!   persistent    the actors and their seats (scripts and links point to them)
//!   temporary     floor, the marker where `coc` puts the player, the chains
//! ```
//!
//! Records are written as the XML of the crate `esp`, and made a plugin by it. See
//! <https://en.uesp.net/wiki/Skyrim_Mod:Mod_File_Format> for the fields.
use std::fmt::Write as _;

use crate::{
    kind::{ANIM_VAR, Kind, Test, alternate, second_actor_forward},
    locale::Locale,
    note,
    spec::{CHARACTER, Case, Format, Template},
};

pub const FILE_NAME: &str = "PatchingToolTestStatus.esp";
pub const CELL_EDITOR_ID: &str = "PTSFTestCell";

/// Their forms begin with their index here, those of the plugin with the next one.
const MASTERS: [&str; 3] = ["Skyrim.esm", "Dawnguard.esm", "Dragonborn.esm"];
const FIRST_FORM: u32 = 0x0300_0800;

/// Forms of `Skyrim.esm` that the plugin uses.
mod vanilla {
    /// Where `coc` puts the player.
    pub const COC_MARKER_HEADING: u32 = 0x0000_0032;
    /// `WRIntCastleFloorWoodMid01Quad`: a flat floor of 512 x 512, at its center.
    pub const FLOOR: u32 = 0x000D_06CF;
    pub const FLOOR_SIZE: f32 = 512.0;
    /// `CommonChair01F`: what `ch` is played on.
    pub const CHAIR: u32 = 0x0006_E7A8;
    /// `defaultSitLinkedRefNoConv`: a package to sit on the linked reference.
    pub const SIT_PACKAGE: u32 = 0x000E_CEEB;
    /// The keywords `FurnitureSpecial`, `RaceToScale` and `ActorTypeNPC`.
    pub const FURNITURE_SPECIAL: u32 = 0x0006_E9C7;
    pub const RACE_TO_SCALE: u32 = 0x000F_D0E1;
    pub const ACTOR_TYPE_NPC: u32 = 0x0001_3794;
    /// The Idle `Chair` in `ActivateRootChar`, and one of those in it, `IdleJarlChair`. The game has the Idles of
    /// all special furniture there, before those of the plain chairs: ours go after this one.
    pub const IDLE_CHAIR: u32 = 0x0002_A9D6;
    pub const IDLE_JARL_CHAIR: u32 = 0x0010_6517;
}

/// Model of the chains at the end of each row.
const CHAIN_MODEL: &str = "Dungeons\\Nordic\\Levers\\Pullchain\\GenPullChain01.nif";

/// Bytes of a field, little endian.
#[derive(Default)]
struct Bytes(Vec<u8>);

impl Bytes {
    fn u8(mut self, value: u8) -> Self {
        self.0.push(value);
        self
    }
    fn u16(mut self, value: u16) -> Self {
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }
    fn i16(mut self, value: i16) -> Self {
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }
    fn u32(mut self, value: u32) -> Self {
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }
    fn i32(self, value: i32) -> Self {
        self.u32(value.cast_unsigned())
    }
    fn f32(mut self, value: f32) -> Self {
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }
    fn zeros(mut self, count: usize) -> Self {
        self.0.extend(std::iter::repeat_n(0, count));
        self
    }
    /// A `wstring` of scripts: `u16` length, then the letters without NUL.
    fn wstring(self, text: &str) -> Self {
        let length = u16::try_from(text.len()).unwrap_or(u16::MAX);
        let mut out = self.u16(length);
        out.0.extend_from_slice(text.as_bytes());
        out
    }
}

/// A value of a script property.
enum Property<'a> {
    Text(&'a str),
    Texts(&'a [String]),
    Int(i32),
    Float(f32),
    Bool(bool),
    Object(u32),
    Objects(&'a [u32]),
}

/// `VMAD`: one script with its properties. (version 5, objects as form ids of format 2)
fn vmad(script: &str, properties: &[(&str, Property<'_>)]) -> Vec<u8> {
    let mut bytes = Bytes::default().i16(5).i16(2).u16(1).wstring(script).u8(0);
    bytes = bytes.u16(u16::try_from(properties.len()).unwrap_or(u16::MAX));
    for (name, value) in properties {
        bytes = bytes.wstring(name);
        bytes = match value {
            Property::Text(text) => bytes.u8(2).u8(1).wstring(text),
            Property::Texts(texts) => {
                let mut bytes = bytes.u8(12).u8(1).u32(u32::try_from(texts.len()).unwrap_or(u32::MAX));
                for text in *texts {
                    bytes = bytes.wstring(text);
                }
                bytes
            }
            Property::Float(value) => bytes.u8(4).u8(1).f32(*value),
            Property::Bool(value) => bytes.u8(5).u8(1).u8(u8::from(*value)),
            Property::Int(value) => bytes.u8(3).u8(1).u32(value.cast_unsigned()),
            // unused, alias (none), form id
            Property::Object(id) => bytes.u8(1).u8(1).u16(0).i16(-1).u32(*id),
            Property::Objects(ids) => {
                let mut bytes = bytes.u8(11).u8(1).u32(u32::try_from(ids.len()).unwrap_or(u32::MAX));
                for &id in *ids {
                    // unused, alias (none), form id
                    bytes = bytes.u16(0).i16(-1).u32(id);
                }
                bytes
            }
        };
    }
    bytes.0
}

/// XML of the crate `esp`.
struct Xml<'a> {
    out: String,
    depth: usize,
    /// Of the texts for people.
    locale: &'a Locale,
}

impl Xml<'_> {
    fn line(&mut self, text: impl std::fmt::Display) {
        let _ = writeln!(self.out, "{:indent$}{text}", "", indent = self.depth.saturating_mul(2));
    }
    fn open_group(&mut self, kind: u32, label: &str) {
        self.line(format_args!("<group type=\"{kind}\" label=\"{label}\">"));
        self.depth = self.depth.saturating_add(1);
    }
    fn open_record(&mut self, kind: &str, id: u32, flags: u32) {
        self.line(format_args!("<record type=\"{kind}\" id=\"{id:08x}\" flags=\"{flags:08x}\" version=\"44\">"));
        self.depth = self.depth.saturating_add(1);
    }
    fn close(&mut self, tag: &str) {
        self.depth = self.depth.saturating_sub(1);
        self.line(format_args!("</{tag}>"));
    }
    fn data(&mut self, kind: &str, bytes: &[u8]) {
        let mut hex = String::with_capacity(bytes.len().saturating_mul(3));
        for (index, byte) in bytes.iter().enumerate() {
            if index > 0 && index % 4 == 0 {
                hex.push(' ');
            }
            let _ = write!(hex, "{byte:02x}");
        }
        self.line(format_args!("<data type=\"{kind}\">{hex}</data>"));
    }
    fn text(&mut self, kind: &str, text: &str) {
        let escaped = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        self.line(format_args!("<text type=\"{kind}\">{escaped}</text>"));
    }
}

/// What the actors of a row have in common.
struct RowKind {
    /// In editor ids, e.g. `Fnis`.
    tag: &'static str,
    /// For the player, e.g. `FNIS`.
    name: &'static str,
    /// Its actors play from when the cell is loaded until they are reset; those of the others when they are activated.
    repeats: bool,
    /// Tests that the menu lets choose, for all actors of the row.
    choices: &'static [Kind],
    /// How many of the tests of an actor are repeated in turn if none is chosen.
    default_tests: i32,
    /// Is the case in this row?
    has: fn(&Case) -> bool,
}

/// The kinds that each species has in its FNIS list: one actor plays them all.
const FNIS_OF_ALL: [Kind; 4] = [Kind::B, Kind::S, Kind::Md, Kind::Rd];

/// The rows, from the player on. Each case is in one of them.
const ROWS: [RowKind; 15] = [
    RowKind {
        tag: "Fnis",
        name: "FNIS",
        repeats: true,
        choices: &FNIS_OF_ALL,
        default_tests: 2,
        has: |case| case.broken.is_none() && case.format == Format::Fnis && FNIS_OF_ALL.contains(&case.kind),
    },
    RowKind {
        tag: "FnisHuman",
        name: "FNIS, humans only",
        repeats: true,
        choices: &[],
        default_tests: 1,
        has: |case| {
            case.broken.is_none()
                && case.format == Format::Fnis
                && !FNIS_OF_ALL.contains(&case.kind)
                && !case.kind.is_paired()
                && !case.kind.is_with_option()
        },
    },
    RowKind {
        tag: "FnisFu",
        name: "FNIS, options of fu",
        repeats: true,
        choices: &[],
        default_tests: 1,
        has: |case| case.broken.is_none() && case.kind.is_with_option() && !case.kind.is_paired(),
    },
    RowKind {
        tag: "Pairs",
        name: "FNIS pairs (activate)",
        repeats: false,
        choices: &[],
        default_tests: 1,
        has: |case| is_pair_of(case, Format::Fnis) && !is_animal(case) && !is_of_dlc(case),
    },
    RowKind {
        tag: "PairsAnimals",
        name: "FNIS pairs, animals (activate)",
        repeats: false,
        choices: &[],
        default_tests: 1,
        has: |case| is_pair_of(case, Format::Fnis) && is_animal(case),
    },
    RowKind {
        tag: "PairsDlc",
        name: "FNIS pairs, DLC creatures (activate)",
        repeats: false,
        choices: &[],
        default_tests: 1,
        has: |case| is_pair_of(case, Format::Fnis) && is_of_dlc(case),
    },
    RowKind {
        tag: "PairsNem",
        name: "Nemesis pairs (activate)",
        repeats: false,
        choices: &[],
        default_tests: 1,
        has: |case| is_pair_of(case, Format::Nemesis),
    },
    RowKind {
        tag: "PairsNmx",
        name: "New Nemesis pairs (activate)",
        repeats: false,
        choices: &[],
        default_tests: 1,
        has: |case| is_pair_of(case, Format::Nemx),
    },
    RowKind {
        tag: "PairsPns",
        name: "Pandora Nemesis syntax pairs (activate)",
        repeats: false,
        choices: &[],
        default_tests: 1,
        has: |case| is_pair_of(case, Format::PandoraNemesis),
    },
    RowKind {
        tag: "Nem",
        name: "Nemesis",
        repeats: true,
        choices: &[],
        default_tests: 1,
        has: |case| case.broken.is_none() && case.format == Format::Nemesis && !case.kind.is_paired(),
    },
    RowKind {
        tag: "Nmx",
        name: "New Nemesis",
        repeats: true,
        choices: &[],
        default_tests: 1,
        has: |case| case.broken.is_none() && case.format == Format::Nemx && !case.kind.is_paired(),
    },
    RowKind {
        tag: "Pns",
        name: "Pandora Nemesis syntax",
        repeats: true,
        choices: &[],
        default_tests: 1,
        has: |case| case.broken.is_none() && case.format == Format::PandoraNemesis && !case.kind.is_paired(),
    },
    RowKind {
        tag: "Ext",
        name: "Nemesis Ext, d-merge only",
        repeats: true,
        choices: &[],
        default_tests: 1,
        has: |case| case.broken.is_none() && case.format == Format::NemesisExt,
    },
    RowKind {
        tag: "Pan",
        name: "Pandora patch",
        repeats: true,
        choices: &[],
        default_tests: 1,
        has: |case| case.broken.is_none() && case.format == Format::PandoraPatch,
    },
    RowKind {
        tag: "Broken",
        name: "Broken on purpose (activate)",
        repeats: false,
        choices: &[],
        default_tests: 1,
        has: |case| case.broken.is_some(),
    },
];

fn is_pair_of(case: &Case, format: Format) -> bool {
    case.kind.is_paired() && case.format == format
}

/// Of `Skyrim.esm`, on more than two legs or a machine: a row of pairs of its own, so that none is too long.
fn is_animal(case: &Case) -> bool {
    matches!(case.species.files.name, "bear" | "wolf" | "sabrecat" | "frostbitespider" | "dwarvensteamcenturion")
}

fn is_of_dlc(case: &Case) -> bool {
    case.species.files.folder.starts_with("actors/dlc")
}

/// A row of actors, with its chains at the left end.
struct Row<'a> {
    kind: &'static RowKind,
    actors: Vec<TestActor<'a>>,
    y: f32,
    reset: Chain,
    menu: Chain,
    /// Starts all: at the same time if they repeat, else one after another.
    start: Chain,
    message: u32,
}

/// A chain: its base object, and where it is placed.
struct Chain {
    base: u32,
    reference: u32,
}

/// One test actor, made from a template. It plays one or more cases.
struct TestActor<'a> {
    row: &'static RowKind,
    cases: Vec<&'a Case>,
    template: &'a Template,
    base: u32,
    reference: u32,
    position: [f32; 3],
    /// The second actor of `pa` and `km`, and the Idle that starts them.
    pair: Option<Pair>,
    /// What the actor of `fu`, `fuo` and `ch` sits on.
    seat: Option<Seat>,
}

/// The second actor stands in front of the first, facing it; the first plays the Idle with it as target.
struct Pair {
    template: &'static Template,
    base: u32,
    reference: u32,
    idle: u32,
    /// How far in front.
    forward: f32,
}

/// A chair at the place of its actor, who stands in front of it, and sits down by its package.
struct Seat {
    base: u32,
    reference: u32,
    /// A second one behind it, for the player to sit on: the player gets the events from the game alone.
    for_player: Option<u32>,
    /// None for `ch`: a chair of the game.
    furniture: Option<Furniture>,
}

/// The forms that make a furniture play the events of a case.
struct Furniture {
    keyword: u32,
    idles: [u32; 4],
    /// The Idle before the root of these.
    previous_root: u32,
}

impl TestActor<'_> {
    /// All cases of an actor are of one species, and are tested in the same way.
    fn case(&self) -> &Case {
        self.cases[0]
    }

    /// The kind if the actor has only one test, e.g. `km`, or `b X1` for a broken one.
    fn only_test(&self) -> Option<String> {
        let [case] = self.cases[..] else { return None };
        if case.kind == Kind::B && case.broken.is_none() {
            return None; // What the row is about.
        }
        let broken = case.broken.map_or_default(|broken| format!(" {}", broken.tag()));
        Some(format!("{}{broken}", case.kind.name()))
    }

    fn editor_id(&self) -> String {
        let mut id = format!("PTSF_{}_{}", self.row.tag, self.case().species.files.name);
        let test = self.only_test().map(|test| test.replace(' ', ""));
        for part in [test.as_deref().unwrap_or_default(), self.template.label] {
            if !part.is_empty() {
                let _ = write!(id, "_{part}");
            }
        }
        id
    }

    /// e.g. `troll: FNIS`, `character (male): FNIS km`: what the player sees.
    fn name(&self) -> String {
        let template = match self.template.label {
            "" => String::new(),
            // The human of a pair with a creature: the case is of the creature.
            _ if self.case().is_creature_pair() => String::new(),
            label => format!(" ({label})"),
        };
        let test = self.only_test().map_or_default(|test| format!(" {test}"));
        format!("{}{template}: {}{test}", self.case().species.files.name, self.case().format.label())
    }
}

/// The plugin as the XML of the crate `esp`. `cases`: those to place, in the rows of [`ROWS`].
#[must_use]
pub fn xml(cases: &[Case], locale: &Locale) -> String {
    let mut next_id = FIRST_FORM;
    let mut new_id = || {
        let id = next_id;
        next_id = next_id.saturating_add(1);
        id
    };
    let rows = layout(cases, &mut new_id);
    let actors = || rows.iter().flat_map(|row| &row.actors);
    let cell = new_id();
    let marker = new_id();
    let floor_ids: Vec<(u32, [f32; 3])> =
        floor_positions(actors()).into_iter().map(|position| (new_id(), position)).collect();

    let mut xml = Xml { out: String::new(), depth: 0, locale };
    xml.line("<?xml version=\"1.0\" encoding=\"utf-8\"?>");
    xml.line("<plugin>");
    xml.depth = 1;
    header(&mut xml, next_id);

    let furniture = || {
        actors().filter_map(|actor| {
            let seat = actor.seat.as_ref()?;
            Some((actor.case(), seat.base, seat.furniture.as_ref()?))
        })
    };
    xml.open_group(0, "KYWD");
    for (case, _, furniture) in furniture() {
        xml.open_record("KYWD", furniture.keyword, 0);
        xml.text("EDID", &format!("PTSF_Keyword_{}", case.kind.name()));
        xml.close("record");
    }
    xml.close("group");

    xml.open_group(0, "ACTI");
    for row in &rows {
        chains(&mut xml, row);
    }
    xml.close("group");

    xml.open_group(0, "FURN");
    for (case, base, furniture) in furniture() {
        furniture_record(&mut xml, case, base, furniture);
    }
    xml.close("group");

    xml.open_group(0, "IDLE");
    for actor in actors() {
        if let Some(pair) = &actor.pair {
            pair_idle(&mut xml, actor.case(), pair.idle);
        }
    }
    for (case, _, furniture) in furniture() {
        furniture_idles(&mut xml, case, furniture);
    }
    xml.close("group");

    xml.open_group(0, "MESG");
    for row in &rows {
        message(&mut xml, row);
    }
    xml.close("group");

    xml.open_group(0, "NPC_");
    for actor in actors() {
        npc(&mut xml, actor);
        if let Some(pair) = &actor.pair {
            partner(&mut xml, actor, pair);
        }
    }
    xml.close("group");

    xml.open_group(0, "CELL");
    // Interior cells are in a block and a sub-block, by the last digits of their object id.
    let object = cell & 0x00FF_FFFF;
    xml.open_group(2, &format!("{:08x}", object % 10));
    xml.open_group(3, &format!("{:08x}", (object / 10) % 10));
    cell_record(&mut xml, cell);
    xml.open_group(6, &format!("{cell:08x}"));
    xml.open_group(8, &format!("{cell:08x}"));
    for actor in actors() {
        place_actor(&mut xml, actor);
    }
    xml.close("group");
    xml.open_group(9, &format!("{cell:08x}"));
    // Near the chains of the first row.
    reference(&mut xml, marker, 0, vanilla::COC_MARKER_HEADING, [0.0, -100.0, 0.0], 0.0);
    for row in &rows {
        reference(&mut xml, row.reset.reference, 0, row.reset.base, [-300.0, row.y, 120.0], 0.0);
        reference(&mut xml, row.menu.reference, 0, row.menu.base, [-200.0, row.y, 120.0], 0.0);
        reference(&mut xml, row.start.reference, 0, row.start.base, [-100.0, row.y, 120.0], 0.0);
    }
    for (id, position) in &floor_ids {
        reference(&mut xml, *id, 0, vanilla::FLOOR, *position, 0.0);
    }
    xml.close("group");
    xml.close("group");
    xml.close("group");
    xml.close("group");
    xml.close("group");

    xml.depth = 0;
    xml.line("</plugin>");
    xml.out
}

/// The flag of references that scripts and links point to.
const PERSISTENT: u32 = 0x400;

fn place_actor(xml: &mut Xml<'_>, actor: &TestActor<'_>) {
    /// From the middle of a chair to who will sit on it.
    const BEFORE_SEAT: f32 = 60.0;
    const BEHIND_SEAT: f32 = 150.0;
    let [x, mut y, z] = actor.position;
    if let Some(seat) = &actor.seat {
        // A chair looks along +Y; turned around, it faces the player.
        reference(xml, seat.reference, PERSISTENT, seat.base, actor.position, std::f32::consts::PI);
        y -= BEFORE_SEAT;
        if let Some(player) = seat.for_player {
            let behind = [x, actor.position[1] + BEHIND_SEAT, z];
            reference(xml, player, PERSISTENT, seat.base, behind, std::f32::consts::PI);
        }
    }
    xml.open_record("ACHR", actor.reference, PERSISTENT);
    xml.data("NAME", &Bytes::default().u32(actor.base).0);
    if let Some(seat) = &actor.seat {
        // The linked reference (without a keyword) of the package
        xml.data("XLKR", &Bytes::default().u32(0).u32(seat.reference).0);
    }
    // Facing the player, who looks along +Y.
    xml.data("DATA", &Bytes::default().f32(x).f32(y).f32(z).f32(0.0).f32(0.0).f32(std::f32::consts::PI).0);
    xml.close("record");
    if let Some(pair) = &actor.pair {
        // In front of the first actor (which looks along -Y), facing it.
        xml.open_record("ACHR", pair.reference, PERSISTENT);
        xml.data("NAME", &Bytes::default().u32(pair.base).0);
        let y = y - pair.forward;
        xml.data("DATA", &Bytes::default().f32(x).f32(y).f32(z).f32(0.0).f32(0.0).f32(0.0).0);
        xml.close("record");
    }
}

/// The chains of a row: one resets it, one shows its menu, and one starts all of it.
fn chains(xml: &mut Xml<'_>, row: &Row<'_>) {
    const RESET: &str = "Reset";
    const MENU: &str = "Choose, results";
    const START_ALL: &str = "Start all together, repeating";
    const PLAY_ALL: &str = "Play all in turn";
    /// What the script tells, after the name of the row.
    const HAS_RESET: &str = "reset, all stand still";
    const PLAYS: &str = "all in turn. Activate the chain again to stop";
    const STOPS: &str = "stops after this one";

    let locale = xml.locale;
    let row_name = locale.get(row.kind.name);
    let references: Vec<u32> = row.actors.iter().map(|actor| actor.reference).collect();
    let common = || {
        vec![
            ("Actors", Property::Objects(&references)),
            ("RowName", Property::Text(row_name)),
            ("ResetText", Property::Text(locale.get(HAS_RESET))),
        ]
    };
    let mut with_menu = common();
    with_menu.push(("Menu", Property::Object(row.message)));
    with_menu.push(("Choices", Property::Int(i32::try_from(row.kind.choices.len()).unwrap_or(0))));

    let (tag, name, property) =
        if row.kind.repeats { ("StartAll", START_ALL, "StartsAll") } else { ("PlayAll", PLAY_ALL, "PlaysAll") };
    let mut starts = common();
    starts.extend([
        (property, Property::Bool(true)),
        ("PlayText", Property::Text(locale.get(PLAYS))),
        ("StopText", Property::Text(locale.get(STOPS))),
    ]);

    let chains =
        [(&row.reset, "Reset", RESET, common()), (&row.menu, "Menu", MENU, with_menu), (&row.start, tag, name, starts)];
    for (chain, tag, name, properties) in chains {
        xml.open_record("ACTI", chain.base, 0);
        xml.text("EDID", &format!("PTSF_{}_{tag}", row.kind.tag));
        xml.data("VMAD", &vmad("PTSF_RowControl", &properties));
        xml.data("OBND", &Bytes::default().i16(-8).i16(-8).i16(-40).i16(8).i16(8).i16(0).0);
        xml.text("FULL", &format!("{}: {row_name}", locale.get(name)));
        xml.text("MODL", CHAIN_MODEL);
        xml.close("record");
    }
}

/// The menu of a row: the buttons in the order that the script `PTSF_RowControl` expects.
fn message(xml: &mut Xml<'_>, row: &Row<'_>) {
    const QUESTION: &str =
        "what should the row do?\n(Activate an actor for its notes, sneaking if it plays only then.)";
    let locale = xml.locale;
    xml.open_record("MESG", row.message, 0);
    xml.text("EDID", &format!("PTSF_{}_Message", row.kind.tag));
    xml.text("DESC", &format!("{}: {}", locale.get(row.kind.name), locale.get(QUESTION)));
    xml.text("FULL", "Patching Tool Test Status");
    xml.data("INAM", &[0; 4]);
    xml.data("DNAM", &Bytes::default().u32(1).0); // a message box
    if !row.kind.choices.is_empty() {
        let names = row.kind.choices.iter().map(|kind| kind.name());
        let in_turn: Vec<&str> = names.clone().take(usize::try_from(row.kind.default_tests).unwrap_or(1)).collect();
        let in_turn = in_turn.join(", ");
        xml.text("ITXT", &locale.get("{} in turn").replacen("{}", &in_turn, 1));
        for name in names {
            xml.text("ITXT", &locale.get("Only {}").replacen("{}", name, 1));
        }
    }
    xml.text("ITXT", locale.get("Results"));
    xml.text("ITXT", locale.get("Close"));
    xml.close("record");
}

/// The rows, one behind the other. In a row, one actor for each species and template with all its cases, or one
/// for each case where they are tested one by one.
fn layout<'a>(cases: &'a [Case], new_id: &mut impl FnMut() -> u32) -> Vec<Row<'a>> {
    const FIRST_ROW: f32 = 300.0;
    const BETWEEN_ROWS: f32 = 700.0;
    let mut rows = Vec::new();
    let mut y = FIRST_ROW;
    let mut previous_root = vanilla::IDLE_JARL_CHAIR;
    for kind in &ROWS {
        let mut actors = Vec::new();
        let mut x = 0.0;
        for (cases, template) in actors_of(cases.iter().filter(|case| (kind.has)(case)).collect()) {
            let case = cases[0];
            // Large creatures need more room.
            let half = if case.species.files.is_character() { 100.0 } else { 175.0 };
            x += half;
            let (base, reference) = (new_id(), new_id());
            let pair = case.kind.is_paired().then(|| Pair {
                template,
                base: new_id(),
                reference: new_id(),
                idle: new_id(),
                forward: second_actor_forward(case.species),
            });
            // The first actor of a pair is a human, also with a creature.
            let template = if pair.is_some() { &CHARACTER.actors[0] } else { template };
            let seat = match case.kind.test() {
                Test::Furniture => {
                    let idles = [new_id(), new_id(), new_id(), new_id()];
                    let furniture = Furniture { keyword: new_id(), idles, previous_root };
                    previous_root = idles[0];
                    Some(Seat {
                        base: new_id(),
                        reference: new_id(),
                        for_player: Some(new_id()),
                        furniture: Some(furniture),
                    })
                }
                Test::Chair => {
                    Some(Seat { base: vanilla::CHAIR, reference: new_id(), for_player: None, furniture: None })
                }
                _ => None,
            };
            actors.push(TestActor { row: kind, cases, template, base, reference, position: [x, y, 0.0], pair, seat });
            x += half;
        }
        if actors.is_empty() {
            continue;
        }
        let mut chain = || Chain { base: new_id(), reference: new_id() };
        let (reset, menu, start) = (chain(), chain(), chain());
        rows.push(Row { kind, actors, y, reset, menu, start, message: new_id() });
        y += BETWEEN_ROWS;
    }
    rows
}

/// Who plays the cases of a row: `b` of all formats is played by each template of the species, with the other
/// kinds of [`FNIS_OF_ALL`]. What is made for one skeleton only, or broken, by the first template.
fn actors_of(cases: Vec<&Case>) -> Vec<(Vec<&Case>, &'static Template)> {
    let mut actors: Vec<(Vec<&Case>, &'static Template)> = Vec::new();
    for case in cases {
        let one_by_one = case.broken.is_some() || !FNIS_OF_ALL.contains(&case.kind);
        if case.kind == Kind::Aa {
            // The game has the idle for men and for women.
            actors.extend(case.species.actors.iter().map(|template| (vec![case], template)));
            continue;
        }
        if one_by_one {
            actors.push((vec![case], &case.species.actors[0]));
            continue;
        }
        let known = actors.iter().any(|(cases, _)| std::ptr::eq(cases[0].species, case.species));
        if known {
            let of_species = actors.iter_mut().filter(|(cases, _)| std::ptr::eq(cases[0].species, case.species));
            of_species.for_each(|(cases, _)| cases.push(case));
        } else {
            actors.extend(case.species.actors.iter().map(|template| (vec![case], template)));
        }
    }
    // The tests of an actor in the order of the menu.
    for (cases, _) in &mut actors {
        cases.sort_by_key(|case| FNIS_OF_ALL.iter().position(|&kind| kind == case.kind));
    }
    actors
}

/// Tiles of the floor under the player and all actors, with a margin.
fn floor_positions<'a>(actors: impl Iterator<Item = &'a TestActor<'a>>) -> Vec<[f32; 3]> {
    let size = vanilla::FLOOR_SIZE;
    let (mut min, mut max) = ([-size, -size], [size, size]);
    for actor in actors {
        let [x, y, _] = actor.position;
        min = [min[0].min(x - size), min[1].min(y - size)];
        max = [max[0].max(x + size), max[1].max(y + size)];
    }
    let mut tiles = Vec::new();
    let mut y = (min[1] / size).floor() * size;
    while y <= max[1] {
        let mut x = (min[0] / size).floor() * size;
        while x <= max[0] {
            tiles.push([x, y, 0.0]);
            x += size;
        }
        y += size;
    }
    tiles
}

fn header(xml: &mut Xml<'_>, next_id: u32) {
    xml.open_record("TES4", 0, 0);
    // version 1.7, number of records (the game does not need it to be right), next object id
    xml.data("HEDR", &Bytes::default().f32(1.7).u32(0).u32(next_id & 0x00FF_FFFF).0);
    xml.text("CNAM", "Patching Tool Test Status");
    xml.text("SNAM", "Tests of behavior patchers. Made by ptsf_gen from nothing of other mods.");
    for master in MASTERS {
        xml.text("MAST", master);
        xml.data("DATA", &[0; 8]);
    }
    xml.close("record");
}

fn npc(xml: &mut Xml<'_>, actor: &TestActor<'_>) {
    const OFFSET_HELP: &str =
        "Walk around: your right arm must stay forward while the legs walk. Activate this actor again to stop.";
    const OFFSET_OFF: &str = "The offset arm is off";

    let locale = xml.locale;
    let case = actor.case();
    let template = actor.template;
    xml.open_record("NPC_", actor.base, 0);
    xml.text("EDID", &actor.editor_id());
    let of_each = |text: fn(&Case) -> String| actor.cases.iter().map(|case| text(case)).collect::<Vec<_>>();
    let tests = of_each(|case| case.kind.name().to_owned());
    let (starts, dones) = (of_each(Case::start_event), of_each(Case::done_event));
    let expected = actor.cases.iter().map(|case| locale.get(case.motion()).to_owned()).collect::<Vec<_>>();
    let label = actor.name();
    let notes = actor.cases.iter().map(|case| note::note(case, locale)).collect::<Vec<_>>();
    let triggers = case.trigger_events();
    // A sequence has a clip for each step.
    let longest = actor.cases.iter().map(|case| case.kind.steps()).max().unwrap_or(1);
    let mode = match case.kind.test() {
        Test::Event => "event",
        Test::Look => "offset",
        Test::Furniture => "furniture",
        Test::Chair => "chair",
        Test::Paired => "paired",
        Test::Variable => "variable",
        Test::Alternate => "alternate",
    };
    // An offset arm is shown by the player; the value of a variable stays the same; and with idles that come by
    // themselves, nobody knows when to look.
    let repeats = actor.row.repeats && !matches!(mode, "offset" | "variable" | "alternate");
    let timeout = crate::spec::DURATION * f32::from(u8::try_from(longest).unwrap_or(1)) + 3.0;
    let slots = alternate::SLOTS.map(|slot| locale.get(slot).to_owned());
    let restart = Case { kind: Kind::B, ..*case }.start_event();
    let mut properties = vec![
        ("Label", Property::Text(&label)),
        ("Tests", Property::Texts(&tests)),
        ("StartEvents", Property::Texts(&starts)),
        ("DoneEvents", Property::Texts(&dones)),
        ("Expected", Property::Texts(&expected)),
        ("Notes", Property::Texts(&notes)),
        ("Mode", Property::Text(mode)),
        ("Repeats", Property::Bool(repeats)),
        ("DefaultTests", Property::Int(actor.row.default_tests)),
        ("Timeout", Property::Float(timeout)),
    ];
    if !triggers.is_empty() {
        properties.push(("Triggers", Property::Texts(&triggers)));
    }
    if actor.seat.is_none() {
        let [x, y, _] = actor.position;
        properties.extend([
            ("HasHome", Property::Bool(true)),
            ("HomeX", Property::Float(x)),
            ("HomeY", Property::Float(y)),
        ]);
    }
    if let Some(pair) = &actor.pair {
        properties.push(("PartnerForward", Property::Float(pair.forward)));
        properties.push(("Partner", Property::Object(pair.reference)));
        // The second actor has a clip of its own. FNIS writes the done event only into that of the first human.
        let partner_tells = case.is_creature_pair() || case.format != Format::Fnis;
        properties.push(("PartnerTells", Property::Bool(partner_tells)));
        properties.push(("PairIdle", Property::Object(pair.idle)));
    }
    let get_up = if actor.seat.as_ref().is_some_and(|seat| seat.furniture.is_some()) {
        case.step_event(2)
    } else {
        "IdleStop".to_owned() // Back to sitting: the state of a chair has no end of its own.
    };
    if let Some(seat) = &actor.seat {
        properties.push(("Seat", Property::Object(seat.reference)));
        properties.push(("StopEvent", Property::Text(&get_up)));
    }
    if case.kind.test() == Test::Variable {
        let (name, value) = ANIM_VAR;
        properties.push(("VariableName", Property::Text(name)));
        properties.push(("VariableValue", Property::Int(value)));
    }
    if let Some((name, is_on)) = case.kind.active_variable() {
        properties.push(("ActiveVariable", Property::Text(name)));
        properties.push(("ActiveValue", Property::Bool(is_on)));
    }
    if case.kind.test() == Test::Look {
        properties.push(("OffsetHelp", Property::Text(locale.get(OFFSET_HELP))));
        properties.push(("OffsetOff", Property::Text(locale.get(OFFSET_OFF))));
    }
    if case.kind.test() == Test::Alternate {
        properties.extend([
            ("AltPrefix", Property::Text(alternate::PREFIX)),
            ("AltGroup", Property::Text(alternate::GROUP)),
            ("AltGroupID", Property::Int(alternate::GROUP_ID)),
            ("AltSlots", Property::Texts(&slots)),
            ("AltOfGame", Property::Text(locale.get(alternate::OF_GAME))),
            ("AltRestart", Property::Text(&restart)),
        ]);
    }
    xml.data("VMAD", &vmad("PTSF_TestActor", &properties));
    xml.data("OBND", &[0; 12]);
    npc_fields(xml, template, &actor.name(), true, actor.seat.is_some());
    xml.close("record");
}

/// The fields of a test actor after `OBND`: made from a template, not aggressive.
///
/// `essential`: does it survive all? `sits`: does it use its linked reference?
fn npc_fields(xml: &mut Xml<'_>, template: &Template, name: &str, essential: bool, sits: bool) {
    // What the template gives: traits, stats, spells, inventory, attack data, keywords. Not the factions,
    // AI, packages, script and base data: those are the test's own.
    const USE_TEMPLATE: u16 = 0x0001 | 0x0002 | 0x0008 | 0x0100 | 0x0800 | 0x1000;
    // flags: essential (2), unique (0x20); level 1; speed 100; disposition 35;
    let flags = if essential { 0x22 } else { 0x20 };
    let acbs =
        Bytes::default().u32(flags).i16(0).i16(0).u16(1).u16(0).u16(0).u16(100).i16(35).u16(USE_TEMPLATE).i16(0).u16(0);
    xml.data("ACBS", &acbs.0);
    xml.data("VTCK", &Bytes::default().u32(template.voice).0);
    xml.data("TPLT", &Bytes::default().u32(template.npc).0);
    xml.data("RNAM", &Bytes::default().u32(template.race).0);
    // AI: unaggressive, average confidence, energy 50, no crime; no mood, helps nobody
    xml.data("AIDT", &Bytes::default().u8(0).u8(2).u8(50).u8(3).u8(0).u8(0).u8(0).u8(0).zeros(12).0);
    if sits {
        xml.data("PKID", &Bytes::default().u32(vanilla::SIT_PACKAGE).0);
    }
    xml.data("CNAM", &Bytes::default().u32(template.class).0);
    xml.text("FULL", name);
    xml.data("DATA", &[]);
    // skills (18), their offsets (18), health, magicka, stamina, unused, far away distance, geared up, unused
    xml.data("DNAM", &Bytes::default().zeros(36).u16(50).u16(50).u16(50).u16(0).f32(0.0).u8(0).zeros(3).0);
    xml.data("NAM5", &[0xff, 0x00]);
    xml.data("NAM6", &Bytes::default().f32(1.0).0);
    xml.data("NAM7", &Bytes::default().f32(50.0).0);
    xml.data("NAM8", &Bytes::default().u32(1).0);
}

/// A condition of an Idle (`CTDA`): `function(first, second) <operator> value`, on the actor or on its target.
struct Condition {
    /// `==` 0x00, `>=` 0x60, `<=` 0xA0
    operator: u8,
    value: f32,
    function: u16,
    first: u32,
    second: u32,
    /// Run on the target (the furniture), not on the actor.
    on_target: bool,
}

impl Condition {
    const GET_SITTING: u16 = 159;
    const HAS_KEYWORD: u16 = 560;
    /// `IsFurnitureAnimType(1)`: is it to sit on?
    const FURNITURE_ANIM_TYPE: u16 = 613;
    /// Is the actor to be there at once, as when a cell is loaded?
    const INSTANT: u16 = 631;

    const fn new(function: u16, value: f32) -> Self {
        Self { operator: 0x00, value, function, first: 0, second: 0, on_target: false }
    }

    fn bytes(&self) -> Vec<u8> {
        let head = Bytes::default().u8(self.operator).zeros(3).f32(self.value).u16(self.function).u16(0);
        head.u32(self.first).u32(self.second).u32(u32::from(self.on_target)).u32(0).i32(-1).0
    }
}

/// Where an Idle is in the tree of the Idles. `(0, 0)`: nowhere, so the AI never picks it by itself.
#[derive(Clone, Copy, Default)]
struct Place {
    parent: u32,
    previous: u32,
}

/// An Idle of `0_master`. `event`: none for one that only holds others.
fn idle(xml: &mut Xml<'_>, id: u32, name: &str, event: Option<&str>, place: Place, data: [u8; 6], when: &[Condition]) {
    xml.open_record("IDLE", id, 0);
    xml.text("EDID", &format!("PTSF_Idle_{name}"));
    for condition in when {
        xml.data("CTDA", &condition.bytes());
    }
    xml.text("DNAM", "Actors\\Character\\Behaviors\\0_Master.hkx");
    if let Some(event) = event {
        xml.text("ENAM", event);
    }
    xml.data("ANAM", &Bytes::default().u32(place.parent).u32(place.previous).0);
    // loop min, loop max, flags, animation group section, replay delay
    xml.data("DATA", &data);
    xml.close("record");
}

/// The Idle that starts an animation for two: `PlayIdleWithTarget` of the first actor, a human.
///
/// As `pa_HugA` of the game, in all of its fields. FNIS makes two states of a line: `pa_<event>` for the
/// first actor and `<event>` for the second. The Idle has the event of the first; the game sends the other,
/// without `pa_`, to the target.
fn pair_idle(xml: &mut Xml<'_>, case: &Case, id: u32) {
    let event = format!("pa_{}", case.start_event());
    idle(xml, id, &case.start_event(), Some(&event), Place::default(), [0, 0, 1, 0x43, 0, 0], &[]);
}

/// A furniture of its own for `fu` and `fuo`: a chair that only the Idles of the case are for.
///
/// ```text
/// ActivateRootChar (of the game: what an actor does when it uses something)
/// Chair              the furniture is to sit on
///   IdleJarlChair, ...
///   PTSF_Idle_PTSF_Fnis_fu_Root   the furniture has the keyword of the case, and is to sit on
///     .._Instant  PTSF_Fnis_fu    the actor is to sit at once
///     .._Enter    PTSF_Fnis_fu    it goes to sit
///     .._Exit     PTSF_Fnis_fu3   it sits, or wants to get up
/// ```
///
/// `Instant` is not the loop (`PTSF_Fnis_fu2`): FNIS sends `IdleChairSitting` only as the first animation is
/// left. An actor that starts with the loop does not sit for the game (`GetSitting` stays 0).
fn furniture_idles(xml: &mut Xml<'_>, case: &Case, furniture: &Furniture) {
    let name = |part: &str| format!("{}_{part}", case.start_event());
    let [root, instant, enter, exit] = furniture.idles;
    let sitting = |operator, value| Condition { operator, ..Condition::new(Condition::GET_SITTING, value) };
    let is_instant = |value| Condition::new(Condition::INSTANT, value);
    let none = [0; 6];

    let of_case =
        Condition { first: furniture.keyword, on_target: true, ..Condition::new(Condition::HAS_KEYWORD, 1.0) };
    let to_sit_on = Condition { first: 1, ..Condition::new(Condition::FURNITURE_ANIM_TYPE, 1.0) };
    let place = Place { parent: vanilla::IDLE_CHAIR, previous: furniture.previous_root };
    idle(xml, root, &name("Root"), None, place, none, &[of_case, to_sit_on]);

    let after = |previous| Place { parent: root, previous };
    idle(xml, instant, &name("Instant"), Some(&case.step_event(0)), after(0), none, &[is_instant(1.0)]);
    let to_enter = [is_instant(0.0), sitting(0x00, 2.0)];
    idle(xml, enter, &name("Enter"), Some(&case.step_event(0)), after(instant), none, &to_enter);
    let to_exit = [sitting(0x60, 3.0), sitting(0xA0, 4.0)];
    idle(xml, exit, &name("Exit"), Some(&case.step_event(2)), after(enter), none, &to_exit);
}

/// The chair of the game, with other keywords: `FurnitureSpecial` keeps the Idles of the chairs away.
fn furniture_record(xml: &mut Xml<'_>, case: &Case, base: u32, furniture: &Furniture) {
    xml.open_record("FURN", base, 0);
    xml.text("EDID", &format!("PTSF_Furniture_{}", case.kind.name()));
    xml.data("OBND", &Bytes::default().i16(-32).i16(-20).i16(0).i16(32).i16(73).i16(98).0);
    xml.text("FULL", &format!("Furniture of FNIS {}", case.kind.name()));
    xml.text("MODL", "Furniture\\Common\\CommonChair01.nif");
    let keywords = [vanilla::FURNITURE_SPECIAL, furniture.keyword, vanilla::RACE_TO_SCALE];
    xml.data("KSIZ", &Bytes::default().u32(3).0);
    xml.data("KWDA", &keywords.map(u32::to_le_bytes).concat());
    xml.data("PNAM", &[0; 4]);
    xml.data("FNAM", &[0; 2]);
    xml.data("KNAM", &Bytes::default().u32(vanilla::ACTOR_TYPE_NPC).0);
    // As `CommonChair01`: the first marker, to sit on; no workbench; entered from the front and the sides
    xml.data("MNAM", &Bytes::default().u32(0x4000_0001).0);
    xml.data("WBDT", &[0x00, 0xff]);
    xml.data("FNPR", &Bytes::default().u16(1).u16(0x0d).0);
    xml.close("record");
}

/// The second actor of a pair: a human or a creature, without a script. A kill move kills it; the chain of
/// the row brings it back.
fn partner(xml: &mut Xml<'_>, actor: &TestActor<'_>, pair: &Pair) {
    xml.open_record("NPC_", pair.base, 0);
    xml.text("EDID", &format!("{}_Partner", actor.editor_id()));
    xml.data("OBND", &[0; 12]);
    let essential = actor.case().kind != Kind::Km;
    npc_fields(xml, pair.template, &format!("{} partner", actor.name()), essential, false);
    xml.close("record");
}

fn cell_record(xml: &mut Xml<'_>, cell: u32) {
    xml.open_record("CELL", cell, 0);
    xml.text("EDID", CELL_EDITOR_ID);
    xml.text("FULL", "Patching Tool Test Status");
    xml.data("DATA", &Bytes::default().u16(0x0001).0); // interior
    // Lighting: bright and even, no fog.
    let mut light = Bytes::default()
        .u8(110)
        .u8(110)
        .u8(110)
        .u8(0) // ambient
        .u8(255)
        .u8(255)
        .u8(255)
        .u8(0) // directional
        .u8(0)
        .u8(0)
        .u8(0)
        .u8(0) // fog near color
        .f32(0.0)
        .f32(20_000.0) // fog near, far
        .u32(0)
        .u32(0) // directional rotation XY, Z
        .f32(1.0)
        .f32(20_000.0)
        .f32(1.0); // directional fade, fog clip distance, fog power
    for _ in 0..6 {
        light = light.u8(128).u8(128).u8(128).u8(0); // directional ambient, each side
    }
    light = light
        .u8(0)
        .u8(0)
        .u8(0)
        .u8(0)
        .f32(1.0) // specular, scale
        .u8(0)
        .u8(0)
        .u8(0)
        .u8(0) // fog far color
        .f32(1.0)
        .f32(5_000.0)
        .f32(10_000.0) // fog max, light fade begin, end
        .u32(0); // inherits nothing of a lighting template
    xml.data("XCLL", &light.0);
    xml.data("LTMP", &[0; 4]);
    xml.data("XCLW", &Bytes::default().f32(f32::MAX).0); // no water
    xml.close("record");
}

fn reference(xml: &mut Xml<'_>, id: u32, flags: u32, base: u32, [x, y, z]: [f32; 3], rotation_z: f32) {
    xml.open_record("REFR", id, flags);
    xml.data("NAME", &Bytes::default().u32(base).0);
    xml.data("DATA", &Bytes::default().f32(x).f32(y).f32(z).f32(0.0).f32(0.0).f32(rotation_z).0);
    xml.close("record");
}

/// # Errors
/// The XML is not a plugin (a mistake of this module).
pub fn to_esp(xml: &str) -> Result<Vec<u8>, String> {
    esp::from_xml(xml).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::CHARACTER;

    #[test]
    fn a_script_with_a_text_property() {
        let bytes = vmad("S", &[("P", Property::Text("ab"))]);
        // version 5, format 2, 1 script "S", status 0, 1 property "P", type 2, status 1, "ab"
        assert_eq!(bytes, [5, 0, 2, 0, 1, 0, 1, 0, b'S', 0, 1, 0, 1, 0, b'P', 2, 1, 2, 0, b'a', b'b']);
    }

    #[test]
    fn each_case_is_in_one_row() {
        for case in crate::spec::cases(&CHARACTER, &Kind::ALL, true) {
            assert_eq!(ROWS.iter().filter(|row| (row.has)(&case)).count(), 1, "{}", case.label());
        }
    }

    #[test]
    fn a_man_and_a_woman_play_the_fnis_kinds_of_all_in_the_order_of_the_menu() {
        let cases = crate::spec::cases(&CHARACTER, &Kind::ALL, true);
        let mut id = 0;
        let rows = layout(&cases, &mut || {
            id += 1;
            id
        });
        let fnis = &rows[0];
        assert_eq!(fnis.actors.len(), 2);
        for actor in &fnis.actors {
            let kinds: Vec<Kind> = actor.cases.iter().map(|case| case.kind).collect();
            assert_eq!(kinds, FNIS_OF_ALL);
        }
    }

    #[test]
    fn a_human_starts_the_pairs_with_a_creature() {
        let cases = crate::spec::cases(&crate::spec::TROLL, &[Kind::Km], false);
        let mut id = 0;
        let rows = layout(&cases, &mut || {
            id += 1;
            id
        });
        let pairs = rows.iter().find(|row| row.kind.tag == "Pairs").unwrap();
        let [actor] = &pairs.actors[..] else { panic!("{} actors", pairs.actors.len()) };
        assert_eq!(actor.template.npc, CHARACTER.actors[0].npc);
        assert_eq!(actor.pair.as_ref().unwrap().template.npc, crate::spec::TROLL.actors[0].npc);
        assert!(xml(&cases, &Locale::english()).contains("<text type=\"ENAM\">pa_PTSF_Fnis_troll_km</text>"));
    }

    /// As those of a furniture that works in the game.
    #[test]
    fn conditions_are_32_bytes() {
        let keyword = Condition { first: 0x0100_0801, on_target: true, ..Condition::new(Condition::HAS_KEYWORD, 1.0) };
        let bytes = keyword.bytes();
        assert_eq!(bytes.len(), 32);
        assert_eq!(bytes[..16], [0, 0, 0, 0, 0, 0, 0x80, 0x3f, 0x30, 2, 0, 0, 1, 8, 0, 1]);
        assert_eq!(bytes[16..], [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff]);
    }

    #[test]
    fn the_plugin_is_written_and_read_again() {
        let cases = crate::spec::cases(&CHARACTER, &Kind::ALL, true);
        let xml = xml(&cases, &Locale::english());
        assert!(xml.is_ascii());
        assert!(to_esp(&xml).unwrap().starts_with(b"TES4"));
        for id in ["PTSF_Nem_character_male", "PTSF_Fnis_character_female", "PTSF_Pairs_character_km_male_Partner"] {
            assert!(xml.contains(&format!(">{id}<")), "{id}");
        }
        assert!(cases.iter().any(|case| case.format == Format::PandoraNemesis));
    }

    /// Fix `locales/*.json` if this fails.
    #[test]
    fn the_locales_have_all_texts_and_no_others() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
        let locales = Locale::read_all(&folder).unwrap();
        let _ = crate::fomod::files(&locales);
        for locale in &locales {
            let esp = to_esp(&xml(&crate::all_cases(), locale)).unwrap();
            let reset = locale.get("Reset").as_bytes();
            assert!(esp.windows(reset.len()).any(|bytes| bytes == reset), "not UTF-8");
            assert_eq!(locale.problems(), [""; 0]);
        }
        assert!(locales.len() > 1);
    }
}
