//! Commands for writing a mod and describing its JSON input.
mod actors;
mod generator;
mod mod_file;

use std::path::{Path, PathBuf};

pub use actors::actors;
use behavior_patch::Files;
use generator::Generator;
use mod_file::{Format, ModFile};

pub const EXAMPLE: &str = include_str!("example.json");

pub fn schema() -> Result<(), String> {
    let schema = schemars::schema_for!(ModFile);
    println!("{}", serde_json::to_string_pretty(&schema).map_err(|error| error.to_string())?);
    Ok(())
}

#[derive(Debug, clap::Args)]
#[command(after_help = "Input schema: patch_gen schema > mod.schema.json")]
pub struct Options {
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

pub fn run(args: &Options) -> Result<(), String> {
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
