//! The scripts: their sources from `scripts/source`, compiled by `papyrus_compiler`. The Creation Kit is not needed.
//!
//! ```text
//! <skyrim>/Data/Skyrim - Misc.bsa   scripts of the game, compiled: those that ours use are decompiled, to import
//! scripts/stubs                     scripts of other mods that ours call: only to compile
//! scripts/source/*.psc              -> Source/Scripts/*.psc, Scripts/*.pex
//! ```
//!
//! A compiled script does not have the default values of parameters. So ours give all arguments to the functions of
//! the game.
use std::{collections::BTreeMap, path::Path};

use behavior_patch::Files;
use bsa::Archive;
use papyrus_compiler::{CompileOptions, CompileRequest, Import, PexHeader, ScriptSource, SourceFile};
use papyrus_pex::PexFile;

const ARCHIVE: &str = "Skyrim - Misc.bsa";

/// The sources, in the mod as `Source/Scripts/*.psc`, compiled as `Scripts/*.pex`.
///
/// # Errors
/// The scripts of the game cannot be read, or a script does not compile.
pub fn add(sources: &Path, stubs: &Path, skyrim: &Path, files: &mut Files) -> Result<(), String> {
    let error = |path: &Path, error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let game = GameScripts::open(&skyrim.join("Data").join(ARCHIVE))?;

    let mut scripts = Vec::new();
    for entry in std::fs::read_dir(sources).map_err(|e| error(sources, &e))? {
        let path = entry.map_err(|e| error(sources, &e))?.path();
        if path.extension().is_none_or(|extension| extension != "psc") {
            continue;
        }
        let source = std::fs::read(&path).map_err(|e| error(&path, &e))?;
        let text = String::from_utf8(source.clone()).map_err(|e| error(&path, &e))?;
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        files.insert(format!("Source/Scripts/{stem}.psc"), source);
        scripts.push(SourceFile::new(path, text));
    }

    let request = CompileRequest {
        scripts,
        imports: vec![Import::Dir(stubs.to_owned()), Import::Scripts(&game)],
        flags: None,
        // Else the names of the user and of the computer are in the files.
        options: CompileOptions { header: PexHeader::reproducible(), ..CompileOptions::default() },
    };
    let mut errors = Vec::new();
    for result in request.compile() {
        match result {
            Ok(script) => {
                let pex = script.pex.to_bytes().map_err(|e| format!("{}: {e}", script.name))?;
                files.insert(format!("Scripts/{}.pex", script.name), pex);
            }
            Err(error) => errors.push(error.to_string()),
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(format!("the scripts do not compile:\n{}", errors.join("\n"))) }
}

/// The scripts of the game, decompiled when the compiler asks for them.
struct GameScripts {
    archive: Archive,
    /// The name of each script, and its file in the archive.
    files: BTreeMap<String, String>,
}

impl GameScripts {
    fn open(archive: &Path) -> Result<Self, String> {
        let archive = Archive::open(archive).map_err(|error| error.to_string())?;
        let files = archive
            .files()
            .filter_map(|(file, _)| {
                let (_, name) = file.strip_suffix(".pex")?.rsplit_once(['/', '\\'])?;
                Some((name.to_owned(), file.to_owned()))
            })
            .collect();
        Ok(Self { archive, files })
    }

    fn decompile(&self, file: &str) -> Result<String, String> {
        let bytes = self.archive.read(file).map_err(|error| error.to_string())?.unwrap_or_default();
        let pex = PexFile::from_bytes(&bytes).map_err(|error| error.to_string())?;
        Ok(papyrus_decompiler::decompile(&pex))
    }
}

impl ScriptSource for GameScripts {
    fn names(&self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }

    fn text(&self, name: &str) -> Option<String> {
        let file = self.files.get(name)?;
        // The scripts that use it then do not compile, as it is unknown: this tells why.
        self.decompile(file).inspect_err(|error| eprintln!("{file}: {error}")).ok()
    }
}
