//! Writes the animations of a mod as a mod of FNIS, Nemesis or Pandora. `patch_gen --help` has the commands.
//!
//! The `test_mod_gen` feature adds `testmod` and `verify` for Patching Tool Test Status.
mod generate;
#[cfg(feature = "test_mod_gen")]
mod verify;

#[cfg(feature = "test_mod_gen")]
use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// Writes the animations of a Skyrim SE mod as a mod of FNIS, Nemesis or Pandora.
///
/// A JSON file says what the mod adds: which actors play which animation on which event.
#[derive(Debug, Parser)]
#[command(version, after_help = "To start: patch_gen example > mymod.json, then patch_gen generate mymod.json")]
struct Args {
    /// Translation JSON for the report or test mod. Omit to use built-in English.
    #[cfg(feature = "test_mod_gen")]
    #[arg(long, global = true, value_name = "PATH")]
    lang: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Check the behaviors in a patcher's output directory
    #[cfg(feature = "test_mod_gen")]
    Verify(verify::Options),
    /// Write the files of a mod, one folder for each format
    Generate(generate::Options),
    /// List the actors that a mod can have; or print one as JSON, to describe another one like it
    Actors {
        /// e.g. `troll`
        name: Option<String>,
    },
    /// Print an example of the JSON file
    Example,
    /// Print the JSON Schema for the input of `generate`
    Schema,
    /// Make the mod Patching Tool Test Status
    #[cfg(feature = "test_mod_gen")]
    #[command(name = "testmod")]
    TestMod(test_mod_gen::Options),
}

fn main() {
    let args = Args::parse();
    #[cfg(feature = "test_mod_gen")]
    let locale = match args.lang.as_deref().map(localization::Locale::read).transpose() {
        Ok(locale) => locale.unwrap_or_else(localization::Locale::english),
        Err(error) => {
            if let Command::Verify(options) = &args.command {
                std::process::exit(verify::input_error(options, error));
            }
            eprintln!("error: {error}");
            std::process::exit(2);
        }
    };
    let result = match args.command {
        #[cfg(feature = "test_mod_gen")]
        Command::Verify(options) => std::process::exit(verify::run(&options, &locale)),
        Command::Generate(args) => generate::run(&args),
        Command::Actors { name } => generate::actors(name.as_deref()),
        Command::Schema => generate::schema(),
        Command::Example => {
            print!("{}", generate::EXAMPLE);
            Ok(())
        }
        #[cfg(feature = "test_mod_gen")]
        Command::TestMod(options) => test_mod_gen::generate(&options, &locale),
    };
    if let Err(error) = result {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    #[test]
    fn the_command_line_is_valid() {
        super::Args::command().debug_assert();
    }

    #[test]
    fn the_test_mod_commands_ship_together() {
        let cli = super::Args::command();
        assert!(cli.find_subcommand("dist").is_none());
        for name in ["testmod", "verify"] {
            assert_eq!(cli.find_subcommand(name).is_some(), cfg!(feature = "test_mod_gen"), "{name}");
        }
    }
}
