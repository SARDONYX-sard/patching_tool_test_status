//! Makes the mod Patching Tool Test Status from nothing but the files of the game of the user.
//!
//! It is the command `testmod` of `patch_gen`, see [`Options`].
//!
//! Each part is a folder of `--out`, like a mod of Mod Organizer, and an option of the fomod:
//!
//! ```text
//! dist/core      the scripts, and the plugin in the language of `--lang`
//! dist/fnis      FNIS lists, behaviors and animations
//! dist/fnis_options  an FNIS list with options that few mods use: a patcher may not know them
//! dist/fnis_rd_z an FNIS list with the angles of `RD` in degrees: Nemesis stops at it
//! dist/fnis_ch   an FNIS list with a chair (`ch`): the rewritten Nemesis stops at it without fixes
//! dist/nemesis   Nemesis patches and animations
//! dist/nemx      patches of the rewritten Nemesis, and animations
//! dist/pandora   Pandora patches and animations
//! dist/pns       Nemesis patches with Pandora syntax, and animations
//! dist/broken    cases broken on purpose
//! dist/broken_file  an FNIS list with a missing animation: a patcher may stop at it
//! dist/creature_paired  `pa` and `km` of a human and a creature: the lines of the creatures, that only d-merge
//!                reads, and those of the human
//! dist/fomod     the installer: `dist` is the package
//! ```
mod dist;
mod fomod;
#[cfg(test)]
mod locale;
mod note;
mod papyrus;
mod plugin;

pub use dist::{Options, generate};
use test_mod_cases::{all_cases, cases_table, part_of};
pub use test_mod_cases::{kind, spec, verification_table};
