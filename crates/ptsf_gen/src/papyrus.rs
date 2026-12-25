//! The scripts: their sources from `scripts/source`, compiled by the Papyrus compiler of the game.
//!
//! ```text
//! <skyrim>/Papyrus Compiler/PapyrusCompiler.exe   (comes with the Creation Kit)
//! <skyrim>/Data/Scripts/Source                     sources of the game, to import
//! scripts/stubs                                    scripts of other mods that ours call: only to compile
//! ```
use std::path::{Path, PathBuf};

use behavior_patch::Files;

/// The sources, in the mod as `Source/Scripts/*.psc`, compiled as `Scripts/*.pex`.
///
/// # Errors
/// The compiler is not there, or a script does not compile.
pub fn add(sources: &Path, stubs: &Path, skyrim: &Path, build: &Path, files: &mut Files) -> Result<(), String> {
    let error = |path: &Path, error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let compiler = skyrim.join("Papyrus Compiler").join("PapyrusCompiler.exe");
    if !compiler.is_file() {
        return Err(format!("no Papyrus compiler at {}: give the game folder with --skyrim", compiler.display()));
    }
    let imports = skyrim.join("Data").join("Scripts").join("Source");
    let out = build.join("pex");
    std::fs::create_dir_all(&out).map_err(|e| error(&out, &e))?;

    let windows = |path: &Path| -> PathBuf { std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()) };
    let output = std::process::Command::new(&compiler)
        .arg(windows(sources))
        .arg("-all")
        .arg(format!("-f={}", imports.join("TESV_Papyrus_Flags.flg").display()))
        .arg(format!("-i={};{};{}", windows(sources).display(), windows(stubs).display(), imports.display()))
        .arg(format!("-o={}", windows(&out).display()))
        .output()
        .map_err(|e| error(&compiler, &e))?;
    let log = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() || log.contains("failed") && !log.contains("0 failed") {
        return Err(format!("the scripts do not compile:\n{log}{}", String::from_utf8_lossy(&output.stderr)));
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
