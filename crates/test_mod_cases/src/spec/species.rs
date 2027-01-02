//! Bone directions, templates and files for each species.
use behavior_patch::{
    actors::{self, ActorFiles},
    anim::Aim,
};

use super::Format;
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
