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

use localization::{Key, Locale};

use crate::{
    kind::{ANIM_VAR, Kind, Test, alternate, second_actor_forward},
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

mod bytes;
mod idles;
mod layout;
mod npc;
mod rows;
mod xml;
use bytes::{Bytes, Property, vmad};
use idles::{furniture_idles, furniture_record, pair_idle};
use layout::{floor_positions, layout};
use npc::{npc, partner};
use rows::ROWS;
use xml::Xml;
/// What the actors of a row have in common.
struct RowKind {
    /// In editor ids, e.g. `Fnis`.
    tag: &'static str,
    /// For the player, e.g. `FNIS`.
    name: Key,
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

    write_cell(&mut xml, &rows, cell, marker, &floor_ids);
    xml.depth = 0;
    xml.line("</plugin>");
    xml.out
}

fn write_cell(xml: &mut Xml<'_>, rows: &[Row<'_>], cell: u32, marker: u32, floor_ids: &[(u32, [f32; 3])]) {
    xml.open_group(0, "CELL");
    // Interior cells are in a block and a sub-block, by the last digits of their object id.
    let object = cell & 0x00FF_FFFF;
    xml.open_group(2, &format!("{:08x}", object % 10));
    xml.open_group(3, &format!("{:08x}", (object / 10) % 10));
    cell_record(xml, cell);
    xml.open_group(6, &format!("{cell:08x}"));
    xml.open_group(8, &format!("{cell:08x}"));
    for actor in rows.iter().flat_map(|row| &row.actors) {
        place_actor(xml, actor);
    }
    xml.close("group");
    xml.open_group(9, &format!("{cell:08x}"));
    // Near the chains of the first row.
    reference(xml, marker, 0, vanilla::COC_MARKER_HEADING, [0.0, -100.0, 0.0], 0.0);
    for row in rows {
        reference(xml, row.reset.reference, 0, row.reset.base, [-300.0, row.y, 120.0], 0.0);
        reference(xml, row.menu.reference, 0, row.menu.base, [-200.0, row.y, 120.0], 0.0);
        reference(xml, row.start.reference, 0, row.start.base, [-100.0, row.y, 120.0], 0.0);
    }
    for (id, position) in floor_ids {
        reference(xml, *id, 0, vanilla::FLOOR, *position, 0.0);
    }
    xml.close("group");
    xml.close("group");
    xml.close("group");
    xml.close("group");
    xml.close("group");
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
    xml.data("NAME", &actor.base.to_le_bytes());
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
        xml.data("NAME", &pair.base.to_le_bytes());
        let y = y - pair.forward;
        xml.data("DATA", &Bytes::default().f32(x).f32(y).f32(z).f32(0.0).f32(0.0).f32(0.0).0);
        xml.close("record");
    }
}

/// The chains of a row: one resets it, one shows its menu, and one starts all of it.
fn chains(xml: &mut Xml<'_>, row: &Row<'_>) {
    const RESET: Key = Key::CommonReset;
    const MENU: Key = Key::CommonMenu;
    const START_ALL: Key = Key::CommonStartAll;
    const PLAY_ALL: Key = Key::CommonPlayAll;
    /// What the script tells, after the name of the row.
    const HAS_RESET: Key = Key::CommonResetDone;
    const PLAYS: Key = Key::CommonPlaying;
    const STOPS: Key = Key::CommonStopping;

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
    const QUESTION: Key = Key::CommonQuestion;
    let locale = xml.locale;
    xml.open_record("MESG", row.message, 0);
    xml.text("EDID", &format!("PTSF_{}_Message", row.kind.tag));
    xml.text("DESC", &format!("{}: {}", locale.get(row.kind.name), locale.get(QUESTION)));
    xml.text("FULL", "Patching Tool Test Status");
    xml.data("INAM", &[0; 4]);
    xml.data("DNAM", &1_u32.to_le_bytes()); // a message box
    if !row.kind.choices.is_empty() {
        let names = row.kind.choices.iter().map(|kind| kind.name());
        let in_turn: Vec<&str> = names.clone().take(usize::try_from(row.kind.default_tests).unwrap_or(1)).collect();
        let in_turn = in_turn.join(", ");
        xml.text("ITXT", &locale.get(Key::CommonInTurn).replacen("{}", &in_turn, 1));
        for name in names {
            xml.text("ITXT", &locale.get(Key::CommonOnly).replacen("{}", name, 1));
        }
    }
    xml.text("ITXT", locale.get(Key::CommonResults));
    xml.text("ITXT", locale.get(Key::CommonClose));
    xml.close("record");
}

fn header(xml: &mut Xml<'_>, next_id: u32) {
    xml.open_record("TES4", 0, 0);
    // version 1.7, number of records (the game does not need it to be right), next object id
    xml.data("HEDR", &Bytes::default().f32(1.7).u32(0).u32(next_id & 0x00FF_FFFF).0);
    xml.text("CNAM", "Patching Tool Test Status");
    xml.text("SNAM", "Tests of behavior patchers. Made by test_mod_gen from nothing of other mods.");
    for master in MASTERS {
        xml.text("MAST", master);
        xml.data("DATA", &[0; 8]);
    }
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
    xml.data("NAME", &base.to_le_bytes());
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
    fn each_translation_is_written_to_the_plugin() {
        let locales = crate::locale::all().unwrap();
        for locale in &locales {
            let esp = to_esp(&xml(&crate::all_cases(), locale)).unwrap();
            let reset = locale.get(Key::CommonReset).as_bytes();
            assert!(esp.windows(reset.len()).any(|bytes| bytes == reset), "not UTF-8");
        }
        assert!(locales.len() > 1);
    }
}
