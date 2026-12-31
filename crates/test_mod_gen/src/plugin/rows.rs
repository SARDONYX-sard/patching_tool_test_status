//! Which tests belong to each installer row.
use super::{Case, FNIS_OF_ALL, Format, Key, RowKind};

/// The rows, from the player on. Each case is in one of them.
pub(super) const ROWS: [RowKind; 15] = [
    RowKind {
        tag: "Fnis",
        name: Key::TestModRowFnis,
        repeats: true,
        choices: &FNIS_OF_ALL,
        default_tests: 2,
        has: |case| case.broken.is_none() && case.format == Format::Fnis && FNIS_OF_ALL.contains(&case.kind),
    },
    RowKind {
        tag: "FnisHuman",
        name: Key::TestModRowHumans,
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
        name: Key::TestModRowFurnitureOptions,
        repeats: true,
        choices: &[],
        default_tests: 1,
        has: |case| case.broken.is_none() && case.kind.is_with_option() && !case.kind.is_paired(),
    },
    RowKind {
        tag: "Pairs",
        name: Key::TestModRowFnisPairs,
        repeats: false,
        choices: &[],
        default_tests: 1,
        has: |case| is_pair_of(case, Format::Fnis) && !is_animal(case) && !is_of_dlc(case),
    },
    RowKind {
        tag: "PairsAnimals",
        name: Key::TestModRowAnimalPairs,
        repeats: false,
        choices: &[],
        default_tests: 1,
        has: |case| is_pair_of(case, Format::Fnis) && is_animal(case),
    },
    RowKind {
        tag: "PairsDlc",
        name: Key::TestModRowDlcPairs,
        repeats: false,
        choices: &[],
        default_tests: 1,
        has: |case| is_pair_of(case, Format::Fnis) && is_of_dlc(case),
    },
    RowKind {
        tag: "PairsNem",
        name: Key::TestModRowNemesisPairs,
        repeats: false,
        choices: &[],
        default_tests: 1,
        has: |case| is_pair_of(case, Format::Nemesis),
    },
    RowKind {
        tag: "PairsNmx",
        name: Key::TestModRowNemxPairs,
        repeats: false,
        choices: &[],
        default_tests: 1,
        has: |case| is_pair_of(case, Format::Nemx),
    },
    RowKind {
        tag: "PairsPns",
        name: Key::TestModRowPandoraPairs,
        repeats: false,
        choices: &[],
        default_tests: 1,
        has: |case| is_pair_of(case, Format::PandoraNemesis),
    },
    RowKind {
        tag: "Nem",
        name: Key::TestModRowNemesis,
        repeats: true,
        choices: &[],
        default_tests: 1,
        has: |case| case.broken.is_none() && case.format == Format::Nemesis && !case.kind.is_paired(),
    },
    RowKind {
        tag: "Nmx",
        name: Key::TestModRowNemx,
        repeats: true,
        choices: &[],
        default_tests: 1,
        has: |case| case.broken.is_none() && case.format == Format::Nemx && !case.kind.is_paired(),
    },
    RowKind {
        tag: "Pns",
        name: Key::TestModRowPandoraNemesis,
        repeats: true,
        choices: &[],
        default_tests: 1,
        has: |case| case.broken.is_none() && case.format == Format::PandoraNemesis && !case.kind.is_paired(),
    },
    RowKind {
        tag: "Ext",
        name: Key::TestModRowNemesisExt,
        repeats: true,
        choices: &[],
        default_tests: 1,
        has: |case| case.broken.is_none() && case.format == Format::NemesisExt,
    },
    RowKind {
        tag: "Pan",
        name: Key::TestModRowPandora,
        repeats: true,
        choices: &[],
        default_tests: 1,
        has: |case| case.broken.is_none() && case.format == Format::PandoraPatch,
    },
    RowKind {
        tag: "Broken",
        name: Key::TestModRowBroken,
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
