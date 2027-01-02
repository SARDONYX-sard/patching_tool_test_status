//! `animationsetdatasinglefile.txt`: the animations that an actor may play, as sets of hashed file names.
//!
//! The game plays an animation of two actors only if a set of each actor has the file. The human has a set for each
//! event of `pa` and `km`, and a creature has the files in the set that it always has:
//!
//! ```text
//! DefaultMaleData\DefaultMale.txt   PlayerHugAStart.txt { event pa_HugA, 1 file }, NPCHugAStart.txt { event HugA, .. }
//! DraugrProjectData\DraugrProject.txt   Draugr_MTSolo.txt { no event, 42 files }
//! ```
//!
//! In a Nemesis patch (`<project>` with `~` for the folder):
//!
//! ```text
//! animationsetdatasinglefile/<project>/$header$.txt       the names of all sets, the new ones between the markers
//! animationsetdatasinglefile/<project>/<code>$<set>.txt   a new set
//! animationsetdatasinglefile/<project>/<set>.txt          a set of the game, the new files between the markers
//! ```
//!
//! The rewritten Nemesis takes each file for a set of that name, and adds the new names itself:
//!
//! ```text
//! meshes/animationsetdatasinglefile/<project>.txt/<set>.txt   a new set, or one of the game as above
//! ```
//!
//! It has a bug: after the first set of the game that a mod changes, it leaves out all other sets that mods have.
use std::collections::HashMap;

use crate::{GameFiles, Syntax};

/// A project: the names of its sets, and the text of each.
type Project = (Vec<String>, Vec<String>);

/// The file of the game.
#[derive(Debug, Default)]
pub struct AnimSets(HashMap<String, Project>);

/// Lines of the file, one after the other.
struct Reader<'a>(std::str::Lines<'a>);

impl<'a> Reader<'a> {
    fn line(&mut self) -> Result<&'a str, String> {
        self.0.next().ok_or_else(|| "the file ends too early".to_owned())
    }

    fn number(&mut self) -> Result<usize, String> {
        number(self.line()?)
    }

    /// A count, and that many lines.
    fn list(&mut self) -> Result<Vec<String>, String> {
        let count = self.number()?;
        (0..count).map(|_| Ok(self.line()?.to_owned())).collect()
    }

    /// `V3`, triggers, conditions, attacks (each with its clips), files. As one text: there are tens of thousands of
    /// lines, and nobody needs them one by one.
    fn set(&mut self) -> Result<String, String> {
        let mut out = String::new();
        let version = self.copy(&mut out)?;
        if version.trim() != "V3" {
            return Err(format!("`{version}` is no set"));
        }
        self.copy_list(1, &mut out)?;
        self.copy_list(3, &mut out)?;
        for _ in 0..number(self.copy(&mut out)?)? {
            self.copy(&mut out)?;
            self.copy(&mut out)?;
            self.copy_list(1, &mut out)?;
        }
        self.copy_list(3, &mut out)?;
        Ok(out)
    }

    /// A line, also added to `out`.
    fn copy(&mut self, out: &mut String) -> Result<&'a str, String> {
        let line = self.line()?;
        out.push_str(line);
        out.push('\n');
        Ok(line)
    }

    /// A count, and the elements, each of some lines.
    fn copy_list(&mut self, lines_of_each: usize, out: &mut String) -> Result<(), String> {
        for _ in 0..number(self.copy(out)?)? {
            for _ in 0..lines_of_each {
                self.copy(out)?;
            }
        }
        Ok(())
    }
}

fn number(line: &str) -> Result<usize, String> {
    line.trim().parse().map_err(|_| format!("`{line}` is no number"))
}

impl AnimSets {
    /// # Errors
    /// The file cannot be read, or is not of the format.
    pub fn read(files: &GameFiles) -> Result<Self, String> {
        let name = "meshes/animationsetdatasinglefile.txt";
        let text = files.read(name)?;
        Self::parse(&String::from_utf8_lossy(&text)).map_err(|error| format!("{name}: {error}"))
    }

    /// Read a merged animationsetdatasinglefile.
    ///
    /// # Errors
    /// The file has invalid counts or incomplete sets.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut reader = Reader(text.lines());
        let projects = reader.list()?;
        let mut all = HashMap::with_capacity(projects.len());
        for project in projects {
            let names = reader.list()?;
            let sets = (0..names.len()).map(|_| reader.set()).collect::<Result<_, _>>()?;
            all.insert(project, (names, sets));
        }
        Ok(Self(all))
    }

    /// Does the event's set contain the animation's three hashes? Creature sets may have no event.
    #[must_use]
    pub fn contains_animation(&self, project: &str, event: Option<&str>, folder: &str, animation: &str) -> bool {
        let hashes = format!("\n{}\n", file(folder, animation).join("\n"));
        let project = format!("{project}Data\\{project}.txt");
        self.0.iter().any(|(name, (_, sets))| {
            name.eq_ignore_ascii_case(&project)
                && sets.iter().any(|set| {
                    set.contains(&hashes)
                        && event.is_none_or(|event| {
                            let mut lines = set.lines().skip(1);
                            let count = lines.next().and_then(|n| n.parse().ok()).unwrap_or_default();
                            lines.take(count).any(|e| e.eq_ignore_ascii_case(event))
                        })
                })
        })
    }

    /// `$header$.txt` of a project with new sets at the end. `project`: e.g. `DefaultMaleData~DefaultMale`.
    ///
    /// # Errors
    /// There is no such project.
    pub fn header(&self, project: &str, code: &str, new: &[String]) -> Result<String, String> {
        let (names, _) = self.project(project)?;
        let new: Vec<String> = new.iter().map(|name| format!("{name}.txt")).collect();
        let new = Syntax::Nemesis.marked(code, &new.join("\n"));
        Ok(format!("{}\n{}\n{new}", names.len(), names.join("\n")))
    }

    /// A set of the game with the files of `animations` (e.g. `Animations\MyMod\x.hkx`) of `folder` added.
    ///
    /// The number of files stays that of the game: patchers count them. `mark` puts lines between the markers of the mod.
    ///
    /// # Errors
    /// There is no such set.
    pub fn with_files(
        &self,
        project: &str,
        set: &str,
        folder: &str,
        animations: &[String],
        mark: impl Fn(&str) -> String,
    ) -> Result<String, String> {
        let (names, sets) = self.project(project)?;
        let file_name = format!("{set}.txt");
        let found = names.iter().zip(sets).find(|(name, _)| name.eq_ignore_ascii_case(&file_name));
        let (_, text) = found.ok_or_else(|| format!("{project} has no set {set}"))?;
        let new: Vec<String> = animations.iter().flat_map(|animation| file(folder, animation)).collect();
        Ok(format!("{text}{}", mark(&new.join("\n"))))
    }

    fn project(&self, project: &str) -> Result<&Project, String> {
        let key = format!("{}.txt", project.replace('~', "\\"));
        self.0.get(&key).ok_or_else(|| format!("no animation sets of {key}"))
    }
}

/// A new set: one animation, for one event.
#[must_use]
pub fn new_set(event: &str, folder: &str, animation: &str) -> String {
    format!("V3\n1\n{event}\n0\n0\n1\n{}\n", file(folder, animation).join("\n"))
}

/// The three lines of a file: the hashes of the folder and of the name, and that of `hkx`.
fn file(folder: &str, animation: &str) -> [String; 3] {
    let (sub_folder, name) = animation.rsplit_once('\\').unwrap_or(("", animation));
    let path = format!("meshes\\{folder}\\{sub_folder}").replace('/', "\\");
    let name = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    [hash(&path).to_string(), hash(name).to_string(), "7891816".to_owned()]
}

/// CRC32 of the text in lower case, without the inversions before and after.
fn hash(text: &str) -> u32 {
    let mut crc = 0_u32;
    for byte in text.bytes() {
        crc ^= u32::from(byte.to_ascii_lowercase());
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str =
        "1\nAData\\A.txt\n2\nX.txt\nY.txt\nV3\n0\n0\n1\nattack\n0\n1\nclip\n1\n1\n2\n3\nV3\n1\ngo\n0\n0\n0\n";

    #[test]
    fn sets_with_additions() {
        let sets = AnimSets::parse(FILE).unwrap();
        let header = sets.header("AData~A", "mymod", &["Z".to_owned()]).unwrap();
        assert_eq!(header, "2\nX.txt\nY.txt\n<!-- MOD_CODE ~mymod~ OPEN -->\nZ.txt\n<!-- CLOSE -->\n");
        let mark = |lines: &str| Syntax::Nemesis.marked("mymod", lines);
        let set = sets.with_files("AData~A", "X", "actors/a", &["Animations\\M\\m.hkx".to_owned()], mark).unwrap();
        assert!(set.starts_with("V3\n0\n0\n1\nattack\n0\n1\nclip\n1\n1\n2\n3\n<!-- MOD_CODE ~mymod~ OPEN -->\n"));
        assert!(set.ends_with("\n7891816\n<!-- CLOSE -->\n"));
        assert!(sets.header("BData~B", "mymod", &[]).is_err());
    }

    /// `pa_HugA` of the game: `meshes\actors\character\animations`, `paired_huga`.
    #[test]
    fn hashes_as_in_the_game() {
        let lines = file("actors/character", "Animations\\Paired_HugA.hkx");
        assert_eq!(lines, ["3064642194", "2461741890", "7891816"]);
    }
}
