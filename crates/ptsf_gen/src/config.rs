//! The settings: from the command line, then from a JSON file, then the defaults.
use std::path::{Path, PathBuf};

use clap::Parser;
use serde::{Deserialize, Serialize};

const AFTER_HELP: &str = r#"Before the first run:
  1. Install the Creation Kit: the scripts are compiled with its Papyrus compiler, and with the
     sources of the game in `<skyrim>/Data/Scripts/Source` (unpack `Data/Scripts.zip`).
  2. Unpack the animations of the game, with `hkxc` of serde-hkx-enhanced:
     hkxc bsa unpack "<skyrim>/Data/Skyrim - Animations.bsa" -o target/vanilla

Settings file (all keys are optional; a path is relative to the folder of the file):
  {
    "skyrim": "D:/Steam/steamapps/common/Skyrim Special Edition",
    "vanilla": "target/vanilla",
    "scripts": "scripts",
    "out": "dist",
    "work": "target/build"
  }
An option of the command line wins over the file. To start from the settings that are used now:
  ptsf_gen --print-config > ptsf.json
  ptsf_gen --config ptsf.json"#;

/// Makes the Skyrim SE mod "Patching Tool Test Status" from the files of your game.
///
/// The mod shows in the game whether a behavior patcher (FNIS, Nemesis, Pandora, d-merge) did its work.
#[derive(Debug, Default, Parser)]
#[command(version, after_long_help = AFTER_HELP, after_help = "`--help` also shows the settings file and what is needed before the first run.")]
pub struct Args {
    /// Read the settings from this JSON file
    #[arg(short, long, value_name = "FILE")]
    config: Option<PathBuf>,

    #[command(flatten)]
    settings: Settings,

    /// Print the settings that would be used as JSON, and make nothing
    #[arg(long)]
    pub print_config: bool,
}

/// What can be set, on the command line and in the file.
#[derive(Debug, Default, clap::Args, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    /// The game, with the Papyrus compiler of the Creation Kit [default: as the registry of Windows has it]
    #[arg(short, long, value_name = "DIR")]
    skyrim: Option<PathBuf>,

    /// The unpacked `Skyrim - Animations.bsa`: the folder that has `meshes` [default: target/vanilla]
    #[arg(long, value_name = "DIR")]
    vanilla: Option<PathBuf>,

    /// The folder `scripts` of this repository [default: scripts]
    #[arg(long, value_name = "DIR")]
    scripts: Option<PathBuf>,

    /// Where the mod goes. The folders of its parts in it (`core`, `fnis`, ...) are replaced [default: dist]
    #[arg(short, long, value_name = "DIR")]
    out: Option<PathBuf>,

    /// For files that are needed only while the mod is made [default: target/build]
    #[arg(long, value_name = "DIR")]
    work: Option<PathBuf>,
}

/// The settings to use.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Config {
    pub skyrim: PathBuf,
    pub vanilla: PathBuf,
    pub scripts: PathBuf,
    pub out: PathBuf,
    pub work: PathBuf,
}

impl Args {
    /// # Errors
    /// The file cannot be read, or has a key that is not known; or the game is not found.
    pub fn config(self) -> Result<Config, String> {
        let file = match &self.config {
            Some(path) => {
                let error = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
                let json = std::fs::read_to_string(path).map_err(|e| error(&e))?;
                let folder = path.parent().unwrap_or(Path::new(""));
                Settings::from_json(&json, folder).map_err(|e| error(&e))?
            }
            None => Settings::default(),
        };
        let args = self.settings;
        let skyrim = args.skyrim.or(file.skyrim).or_else(installed_skyrim);
        Ok(Config {
            skyrim: skyrim.ok_or("Skyrim Special Edition was not found: give its folder with --skyrim")?,
            vanilla: args.vanilla.or(file.vanilla).unwrap_or_else(|| "target/vanilla".into()),
            scripts: args.scripts.or(file.scripts).unwrap_or_else(|| "scripts".into()),
            out: args.out.or(file.out).unwrap_or_else(|| "dist".into()),
            work: args.work.or(file.work).unwrap_or_else(|| "target/build".into()),
        })
    }
}

impl Settings {
    /// `folder`: the one of the file, that its paths are relative to.
    fn from_json(json: &str, folder: &Path) -> Result<Self, serde_json::Error> {
        // PowerShell 5 writes a byte order mark.
        let mut settings: Self = serde_json::from_str(json.trim_start_matches('\u{feff}'))?;
        let Self { skyrim, vanilla, scripts, out, work } = &mut settings;
        for path in [skyrim, vanilla, scripts, out, work].into_iter().flatten() {
            *path = folder.join(&*path);
        }
        Ok(settings)
    }
}

impl Config {
    /// Says what is missing before anything is written.
    ///
    /// # Errors
    /// A folder that is needed is not there.
    pub fn check(&self) -> Result<(), String> {
        let needed = [
            (self.vanilla.join("meshes"), "unpack `Skyrim - Animations.bsa` and give its folder with --vanilla"),
            (self.scripts.join("source"), "give the folder `scripts` of the repository with --scripts"),
        ];
        for (folder, help) in needed {
            if !folder.is_dir() {
                return Err(format!("no folder {}: {help} (see --help)", folder.display()));
            }
        }
        Ok(())
    }
}

/// Where the launcher of the game says that it is.
fn installed_skyrim() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let key = r"HKLM\SOFTWARE\WOW6432Node\Bethesda Softworks\Skyrim Special Edition";
    let output = std::process::Command::new("reg").args(["query", key, "/v", "installed path"]).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let (_, path) = text.split_once("REG_SZ")?;
    Some(PathBuf::from(path.trim())).filter(|path| path.is_dir())
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;

    #[test]
    fn the_command_line_is_valid() {
        Args::command().debug_assert();
    }

    #[test]
    fn the_command_line_wins_over_the_file_and_the_file_over_the_defaults() {
        let file = std::env::temp_dir().join(format!("ptsf_gen_{}.json", std::process::id()));
        std::fs::write(&file, "\u{feff}{ \"skyrim\": \"game\", \"out\": \"from_file\" }").unwrap();
        let args = ["ptsf_gen", "--out", "from_args", "--config", file.to_str().unwrap()];
        let config = Args::parse_from(args).config();
        std::fs::remove_file(&file).unwrap();

        let expected = Config {
            skyrim: std::env::temp_dir().join("game"),
            vanilla: "target/vanilla".into(),
            scripts: "scripts".into(),
            out: "from_args".into(),
            work: "target/build".into(),
        };
        assert_eq!(config.unwrap(), expected);
    }

    #[test]
    fn a_key_that_is_not_known_is_an_error() {
        let error = Settings::from_json(r#"{ "skirim": "game" }"#, Path::new("")).unwrap_err();
        assert!(error.to_string().contains("unknown field `skirim`"), "{error}");
    }

    #[test]
    fn the_example_of_the_help_is_valid() {
        let start = AFTER_HELP.find('{').unwrap();
        let end = AFTER_HELP.find('}').unwrap();
        let settings = Settings::from_json(&AFTER_HELP[start..=end], Path::new("")).unwrap();
        assert_eq!(settings.out, Some("dist".into()));
    }
}
