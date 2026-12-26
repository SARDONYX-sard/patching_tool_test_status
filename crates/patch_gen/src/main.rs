//! Writes the animations of a mod as a mod of FNIS, Nemesis or Pandora. `patch_gen --help` has the commands.
//!
//! With the feature `dist` there is one more, which makes the mod Patching Tool Test Status (`cargo dist`).
mod generate;
mod mod_file;

use std::path::{Path, PathBuf};

use behavior_patch::{Files, actors};
use clap::{Parser, Subcommand};
use generate::Generator;
use mod_file::{ActorDef, Format};

const EXAMPLE: &str = include_str!("example.json");

/// Writes the animations of a Skyrim SE mod as a mod of FNIS, Nemesis or Pandora.
///
/// A JSON file says what the mod adds: which actors play which animation on which event.
#[derive(Debug, Parser)]
#[command(version, after_help = "To start: patch_gen example > mymod.json, then patch_gen generate mymod.json")]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Write the files of a mod, one folder for each format
    Generate(Generate),
    /// List the actors that a mod can have; or print one as JSON, to describe another one like it
    Actors {
        /// e.g. `troll`
        name: Option<String>,
    },
    /// Print an example of the JSON file
    Example,
    /// Make the mod Patching Tool Test Status
    #[cfg(feature = "dist")]
    Dist(ptsf_gen::Options),
}

const GENERATE_HELP: &str = r#"Keys of the JSON file:
  name, author     of the mod
  code             4 to 6 letters or digits: the folder of the patch, and in its ids
  namespace        the folder in `animations`, and the name of the FNIS files [default: code]
  first_state_id   the ids of new states count up from it [default: made from code]
  formats          fnis, nemesis, pandora, pandora_nemesis, nemesis_ext, nemx
  source           a folder with the animation files, to copy them into the mod. A file in
                   `<source>/<actor>/` is used before one in `<source>/`
  animations       see below
  actors           actors that are not in `patch_gen actors`
  variables        FNIS AnimVar: { "name", "value", "actors" }
  alternates       FNIS alternate animations: { "prefix", "actors",
                   "groups": [{ "name", "slots", "files" }] }

Keys of an animation:
  type             play [default], paired, kill_move; only in FNIS: sequence, offset_arm,
                   furniture, chair
  actors           [default: character]. Of a pair: the second actor, the first is a human
  event            starts it. Of a pair: `pa_<event>` for the first actor
  file             in `Animations\<namespace>\`; or instead
  path             any path, e.g. "Animations\\mt_idle.hkx" (fnis: in Animations)
  steps            instead of event and file, for more than one: [{ "event", "file" }]
  duration         in seconds [default: that of the file in `source`]
  sends            events that the animation sends: [{ "event", "time", "payload" }].
                   payload: a text, e.g. the object of AnimObjDraw (not for fnis)
  motion           moves the actor: { "moves": [{ "time", "to": [right, forward, up] }],
                   "turns": [{ "time", "degrees" }] }
  clip             the name of the clip [default: <event>_Clip]. Not used by fnis
  register         false: the game or another mod already has `path` in its list
  object           an AnimObject, shown while it plays: for play and chair
  formats          only in these [default: all of the mod]

What a format cannot have is an error, and nothing is written."#;

#[derive(Debug, clap::Args)]
#[command(after_long_help = GENERATE_HELP, after_help = "`--help` has all keys of the JSON file.")]
struct Generate {
    /// The JSON file, see `patch_gen example`
    file: PathBuf,

    /// Where the folders of the formats go
    #[arg(short, long, value_name = "DIR", default_value = "out")]
    out: PathBuf,

    /// Only these formats of the file
    #[arg(short, long, value_enum, value_delimiter = ',')]
    format: Vec<Format>,

    /// The folder of the game [default: as the registry of Windows has it]. Also `Skyrim - Animations.bsa` itself, or a
    /// folder with its unpacked `meshes`. All formats but fnis read the behaviors of the game from it
    #[arg(short, long, value_name = "PATH")]
    skyrim: Option<PathBuf>,

    /// Replace the folders of the formats if they are there
    #[arg(long)]
    force: bool,
}

fn main() {
    let result = match Args::parse().command {
        Command::Generate(args) => generate(&args),
        Command::Actors { name } => actors(name.as_deref()),
        Command::Example => {
            print!("{EXAMPLE}");
            Ok(())
        }
        #[cfg(feature = "dist")]
        Command::Dist(options) => ptsf_gen::generate(&options),
    };
    if let Err(error) = result {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn generate(args: &Generate) -> Result<(), String> {
    let error = |error: &dyn std::fmt::Display| format!("{}: {error}", args.file.display());
    let json = std::fs::read_to_string(&args.file).map_err(|e| error(&e))?;
    let folder = args.file.parent().unwrap_or(Path::new(""));
    let generator =
        Generator::new(&json, folder).map_err(|problems| format!("{}:\n{problems}", args.file.display()))?;

    if let Some(format) = args.format.iter().find(|format| !generator.formats().contains(format)) {
        return Err(error(&format!("`{}` is not in its `formats`", format.name())));
    }
    let mut formats = if args.format.is_empty() { generator.formats().to_vec() } else { args.format.clone() };
    formats.sort_unstable();
    formats.dedup();

    // All of it is made before anything is written.
    let mut outputs = Vec::new();
    for format in formats {
        let folder = args.out.join(format.name());
        if folder.exists() && !args.force {
            return Err(format!("{} is there: remove it, or replace it with --force", folder.display()));
        }
        let output =
            generator.output(format, args.skyrim.as_deref()).map_err(|error| format!("{}: {error}", format.name()))?;
        outputs.push((format, folder, output));
    }
    for (format, folder, output) in outputs {
        write(&folder, &output.files)?;
        let (animations, files) = (output.animations, output.files.len());
        println!("{}: {animations} animations, {files} files in {}", format.name(), folder.display());
    }
    Ok(())
}

fn write(folder: &Path, files: &Files) -> Result<(), String> {
    let error = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    if folder.exists() {
        std::fs::remove_dir_all(folder).map_err(|e| error(folder, e))?;
    }
    for (path, bytes) in files {
        let path = folder.join(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| error(parent, e))?;
        }
        std::fs::write(&path, bytes).map_err(|e| error(&path, e))?;
    }
    Ok(())
}

fn actors(name: Option<&str>) -> Result<(), String> {
    if let Some(name) = name {
        let actor = actors::ALL.into_iter().find(|actor| actor.name == name);
        let actor = ActorDef::from(actor.ok_or_else(|| format!("no actor `{name}`: see `patch_gen actors`"))?);
        println!("{}", serde_json::to_string_pretty(&actor).map_err(|error| error.to_string())?);
        return Ok(());
    }
    println!("{:<24} {:<8} {:<6} folder", "name", "nemesis", "pairs");
    for actor in actors::ALL {
        let yes = |yes| if yes { "yes" } else { "-" };
        let (nemesis, pairs) = (yes(actor.nemesis_knows_characters), yes(actor.pairs.is_some()));
        println!("{:<24} {nemesis:<8} {pairs:<6} {}", actor.name, actor.folder);
    }
    println!(
        "\nnemesis: the formats `nemesis` and `pandora_nemesis` can add animations to it\n\
         pairs:   `paired` and `kill_move` work in the formats of Nemesis"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    #[test]
    fn the_command_line_is_valid() {
        super::Args::command().debug_assert();
    }
}
