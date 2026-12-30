//! The scripts: their sources from `scripts/source`, compiled by `papyrus_compiler`. The Creation Kit is not needed.
//!
//! ```text
//! <skyrim>/Data/Skyrim - Misc.bsa   scripts of the game, compiled
//!   -> <build>/game_scripts/*.psc   decompiled, to import
//! scripts/stubs                     scripts of other mods that ours call: only to compile
//! scripts/source/*.psc              -> <build>/pex/*.pex
//! ```
//!
//! A compiled script does not have the default values of parameters. So ours give all arguments to the functions of
//! the game.
use std::path::Path;

use behavior_patch::Files;
use bsa::Archive;
use papyrus_pex::PexFile;

const ARCHIVE: &str = "Skyrim - Misc.bsa";

/// The sources, in the mod as `Source/Scripts/*.psc`, compiled as `Scripts/*.pex`.
///
/// # Errors
/// The scripts of the game cannot be read, or a script does not compile.
pub fn add(sources: &Path, stubs: &Path, skyrim: &Path, build: &Path, files: &mut Files) -> Result<(), String> {
    let error = |path: &Path, error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let game_scripts = build.join("game_scripts");
    decompile_game_scripts(&skyrim.join("Data").join(ARCHIVE), &game_scripts)?;

    let out = build.join("pex");
    let imports = [sources, stubs, &game_scripts].map(|path| path.display().to_string()).join(";");
    let arguments = [
        sources.display().to_string(),
        "-all".to_owned(),
        "-quiet".to_owned(),
        format!("-import={imports}"),
        format!("-output={}", out.display()),
        // Else the names of the user and of the computer are in the files.
        "-user=".to_owned(),
        "-computer=".to_owned(),
        // The same sources make the same files.
        "-time=0".to_owned(),
        "-sourcetime=0".to_owned(),
    ];
    if papyrus_compiler::cli::run(&arguments) != 0 {
        return Err("the scripts do not compile: see above".to_owned());
    }

    for entry in std::fs::read_dir(sources).map_err(|e| error(sources, &e))? {
        let path = entry.map_err(|e| error(sources, &e))?.path();
        if path.extension().is_none_or(|extension| extension != "psc") {
            continue;
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let source = std::fs::read(&path).map_err(|e| error(&path, &e))?;
        files.insert(format!("Source/Scripts/{stem}.psc"), source);
        let pex_path = out.join(format!("{stem}.pex"));
        let pex = std::fs::read(&pex_path).map_err(|e| error(&pex_path, &e))?;
        files.insert(format!("Scripts/{stem}.pex"), pex);
    }
    Ok(())
}

/// All scripts of the game as sources in `out`: the compiler reads those that ours use.
fn decompile_game_scripts(archive: &Path, out: &Path) -> Result<(), String> {
    let archive = Archive::open(archive).map_err(|error| error.to_string())?;
    std::fs::create_dir_all(out).map_err(|error| format!("{}: {error}", out.display()))?;
    for (name, _) in archive.files() {
        let Some((_, stem)) = name.strip_suffix(".pex").and_then(|name| name.rsplit_once(['/', '\\'])) else {
            continue;
        };
        let bytes = archive.read(name).map_err(|error| error.to_string())?.unwrap_or_default();
        let pex = PexFile::from_bytes(&bytes).map_err(|error| format!("{name}: {error}"))?;
        let path = out.join(format!("{stem}.psc"));
        std::fs::write(&path, papyrus_decompiler::decompile(&pex))
            .map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(())
}
