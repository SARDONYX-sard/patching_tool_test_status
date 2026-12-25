//! Files of the game, from its archive: nothing has to be unpacked.
use std::path::{Path, PathBuf};

use bsa::Archive;

const ANIMATIONS: &str = "Skyrim - Animations.bsa";

/// Where the behaviors, skeletons and animations of the game are read from.
#[derive(Debug)]
pub enum GameFiles {
    /// `Skyrim - Animations.bsa`. Only the files that are asked for are read.
    Archive(Box<Archive>),
    /// A folder with the unpacked `meshes`.
    Folder(PathBuf),
}

impl GameFiles {
    /// `path`: the folder of the game or its `Data`, the archive, or a folder with the unpacked `meshes`.
    ///
    /// The archive is used even if there are `meshes` beside it: those are of mods.
    ///
    /// # Errors
    /// It is none of these, or the archive cannot be read.
    pub fn open(path: &Path) -> Result<Self, String> {
        let archives = [path.to_path_buf(), path.join(ANIMATIONS), path.join("Data").join(ANIMATIONS)];
        if let Some(archive) = archives.into_iter().find(|path| path.is_file()) {
            return Ok(Self::Archive(Box::new(Archive::open(archive).map_err(|error| error.to_string())?)));
        }
        if path.join("meshes").is_dir() {
            return Ok(Self::Folder(path.to_path_buf()));
        }
        Err(format!("{}: neither the game with `{ANIMATIONS}`, nor a folder with `meshes`", path.display()))
    }

    /// Those of `path`, or of the installed game.
    ///
    /// # Errors
    /// The game is not found, or see [`Self::open`].
    pub fn find(path: Option<&Path>) -> Result<Self, String> {
        match path {
            Some(path) => Self::open(path),
            None => Self::open(&installed_skyrim().ok_or("Skyrim Special Edition was not found: give its folder")?),
        }
    }

    /// `name`: e.g. `meshes/actors/troll/behaviors/trollbehavior.hkx`. Upper and lower case are the same.
    ///
    /// # Errors
    /// There is no such file, or it cannot be read.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        match self {
            Self::Archive(archive) => {
                let bytes = archive.read(name).map_err(|error| error.to_string())?;
                Ok(bytes.ok_or_else(|| format!("{name}: not in {}", archive.path().display()))?.into_owned())
            }
            Self::Folder(folder) => {
                let path = folder.join(name);
                std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
            }
        }
    }
}

/// The folder of the installed game, as its launcher wrote it into the registry of Windows.
#[must_use]
pub fn installed_skyrim() -> Option<PathBuf> {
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
    use super::*;

    #[test]
    fn a_folder_without_the_game_is_an_error() {
        let error = GameFiles::open(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap_err();
        assert!(error.contains(ANIMATIONS), "{error}");
    }

    /// Needs the game; without it, it does nothing.
    #[test]
    fn files_are_read_from_the_archive() {
        let Ok(files) = GameFiles::find(None) else { return };
        assert!(matches!(files, GameFiles::Archive(_)));
        assert!(files.read("meshes/Actors/Troll/Behaviors/TrollBehavior.hkx").unwrap().len() > 1000);
        assert!(files.read("meshes/nothing.hkx").unwrap_err().starts_with("meshes/nothing.hkx: not in "));
    }
}
