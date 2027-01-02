//! From the JSON file of a mod to the files of each format.
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use behavior_patch::{
    Addition, Files, Game, GameFiles, ModInfo, Pair, PairKind, Play, Syntax,
    actors::{ALL, ActorFiles, CHARACTER},
    fnis::{self, Animation, Entry, ListKind, Step, Value, What},
    hkx_io, nemesis,
};

mod validate;
use super::mod_file::{Format, Item, ItemType, ModFile, MotionDef, SentDef};

/// A mod, ready to be written.
pub struct Generator {
    file: ModFile,
    actors: Vec<&'static ActorFiles>,
    /// With the folder of the JSON file.
    source: Option<PathBuf>,
}

/// The files of one format.
#[derive(Debug)]
pub struct Output {
    pub files: Files,
    /// How many of `animations` are in it.
    pub animations: usize,
}

impl Generator {
    /// `folder`: that of the JSON file.
    ///
    /// # Errors
    /// All problems that can be seen without the files of the game, one in each line.
    pub fn new(json: &str, folder: &Path) -> Result<Self, String> {
        // PowerShell 5 writes a byte order mark.
        let json = json.trim_start_matches('\u{feff}');
        let mut file: ModFile = serde_json::from_str(json).map_err(|error| error.to_string())?;
        let mut actors: Vec<&'static ActorFiles> = Vec::new();
        for actor in std::mem::take(&mut file.actors) {
            if actor.name == CHARACTER.name {
                return Err("`actors`: `character` cannot be described in another way".to_owned());
            }
            actors.push(actor.leak());
        }
        // Those of the file first: they win.
        actors.extend(ALL);
        let source = file.source.as_ref().map(|source| folder.join(source));
        let generator = Self { file, actors, source };
        let mut problems = generator.problems();
        for &format in &generator.file.formats {
            for (item, name) in generator.items(format) {
                problems.extend(generator.problems_in(format, item).into_iter().map(|what| format!("{name}: {what}")));
            }
        }
        problems.sort();
        problems.dedup();
        if problems.is_empty() { Ok(generator) } else { Err(problems.join("\n")) }
    }

    pub fn formats(&self) -> &[Format] {
        &self.file.formats
    }

    fn namespace(&self) -> &str {
        self.file.namespace.as_ref().unwrap_or(&self.file.code)
    }

    fn actor(&self, name: &str) -> Result<&'static ActorFiles, String> {
        let found = self.actors.iter().find(|actor| actor.name == name);
        found.copied().ok_or_else(|| format!("no actor `{name}`: see `patch_gen actors`, or describe it in `actors`"))
    }

    /// The animations of a format, and how a message names them.
    fn items(&self, format: Format) -> impl Iterator<Item = (&Item, String)> {
        let items = self.file.animations.iter().enumerate();
        items.filter(move |(_, item)| item.formats.as_ref().is_none_or(|only| only.contains(&format))).map(
            |(index, item)| {
                let event = steps_of(item).next().map_or("", |step| step.event);
                (item, format!("animations[{index}] `{event}`"))
            },
        )
    }

    /// `game`: the folder of the game, its archive or the unpacked `meshes`. Default: the installed one. All formats but
    /// `fnis` need it.
    ///
    /// # Errors
    /// A file is missing, or the behaviors of the game are not as expected.
    pub fn output(&self, format: Format, game: Option<&Path>) -> Result<Output, String> {
        let animations = self.items(format).count();
        let mut files = if format == Format::Fnis { self.fnis()? } else { self.patch(format, game)? };
        self.copy_animations(format, &mut files)?;
        Ok(Output { files, animations })
    }

    fn fnis(&self) -> Result<Files, String> {
        // By the name of the actor: a list has one kind of actor.
        let mut lists: BTreeMap<&str, (&ActorFiles, Vec<Entry>)> = BTreeMap::new();
        let mut add = |actor: &'static ActorFiles, comment: &str, what: What| {
            let list = lists.entry(actor.name).or_insert_with(|| (actor, Vec::new()));
            list.1.push(Entry { comment: comment.to_owned(), what });
        };
        for variable in &self.file.variables {
            for actor in &variable.actors {
                let what = What::Variable { name: variable.name.clone(), value: Value::Int32(variable.value) };
                add(self.actor(actor)?, &variable.name, what);
            }
        }
        for (item, name) in self.items(Format::Fnis) {
            for actor in item.actors.iter().map(|actor| self.actor(actor)) {
                let actor = actor?;
                let animation = self.list_animation(item, actor).map_err(|error| format!("{name}: {error}"))?;
                let event = steps_of(item).next().map_or("", |step| step.event);
                // Only a creature pair needs a second owned copy for the human list.
                if matches!(animation.kind, ListKind::Paired | ListKind::KillMove) && !actor.is_character() {
                    add(&CHARACTER, event, What::Animation(animation.clone()));
                }
                add(actor, event, What::Animation(animation));
            }
        }
        for alternate in &self.file.alternates {
            for actor in &alternate.actors {
                let groups = alternate.groups.iter().map(|group| (group.name.clone(), group.slots)).collect();
                add(
                    self.actor(actor)?,
                    &alternate.prefix,
                    What::Alternate { prefix: alternate.prefix.clone(), groups },
                );
            }
        }
        let mut files = Files::new();
        for (actor, entries) in lists.into_values() {
            files.extend(fnis::fnis_mod(self.namespace(), &self.file.name, actor, &entries)?);
        }
        Ok(files)
    }

    fn list_animation(&self, item: &Item, actor: &ActorFiles) -> Result<Animation, String> {
        let kind = match item.kind {
            ItemType::Play if item.object.is_some() => ListKind::Object,
            ItemType::Play => ListKind::Basic,
            ItemType::Paired => ListKind::Paired,
            ItemType::KillMove => ListKind::KillMove,
            ItemType::Sequence => ListKind::Sequence,
            ItemType::OffsetArm => ListKind::OffsetArm,
            ItemType::Furniture => ListKind::Furniture,
            ItemType::Chair => ListKind::Chair,
        };
        // Only the lines of pairs have it.
        let is_pair = matches!(kind, ListKind::Paired | ListKind::KillMove);
        let duration = if is_pair { self.duration(item, actor)? } else { item.duration.unwrap_or_default() };
        let steps = steps_of(item).enumerate();
        let steps = steps.map(|(index, StepRef { event, file })| Step {
            event: event.to_owned(),
            file: item.path.as_deref().and_then(list_file).unwrap_or_else(|| file.to_owned()),
            // Of a chair, only the first animation has it.
            object: item.object.as_ref().filter(|_| index == 0).cloned(),
            ..Step::default()
        });
        Ok(Animation {
            kind,
            steps: steps.collect(),
            duration,
            sends: item.sends.iter().map(SentDef::to_sent).collect(),
            motion: item.motion.as_ref().map(MotionDef::to_motion),
            z_angles: false,
            known: !item.register,
            in_archive: false,
        })
    }

    fn patch(&self, format: Format, game: Option<&Path>) -> Result<Files, String> {
        let mut additions = Vec::new();
        let mut actors: Vec<&'static ActorFiles> = Vec::new();
        for (item, name) in self.items(format) {
            for actor in &item.actors {
                let actor = self.actor(actor)?;
                additions.push(self.addition(item, actor).map_err(|error| format!("{name}: {error}"))?);
                actors.push(actor);
                if matches!(item.kind, ItemType::Paired | ItemType::KillMove) {
                    actors.push(&CHARACTER);
                }
            }
        }
        if additions.is_empty() {
            return Err(format!("no animation is in the format `{}`", format.name()));
        }
        let files = GameFiles::find(game).map_err(|error| format!("{error} (--skyrim)"))?;
        let game = Game::read(&files, actors)?;
        let info = ModInfo {
            code: &self.file.code,
            name: &self.file.name,
            author: &self.file.author,
            first_state_id: self.file.first_state_id.unwrap_or_else(|| first_state_id(&self.file.code)),
        };
        match format {
            Format::Pandora => nemesis::pandora_mod(&info, &additions, &game),
            Format::PandoraNemesis => nemesis::nemesis_mod(&info, &additions, &game, Syntax::Pandora),
            Format::NemesisExt => nemesis::nemesis_mod(&info, &additions, &game, Syntax::Ext),
            Format::Nemx => nemesis::nemesis_mod(&info, &additions, &game, Syntax::Nemx),
            Format::Nemesis | Format::Fnis => nemesis::nemesis_mod(&info, &additions, &game, Syntax::Nemesis),
        }
    }

    fn addition(&self, item: &Item, actor: &'static ActorFiles) -> Result<Addition, String> {
        let step = steps_of(item).next().ok_or("no animation")?;
        let animation = match &item.path {
            Some(path) => path.replace('/', "\\"),
            None => fnis::animation_path(self.namespace(), &step.file.replace('/', "\\")),
        };
        let duration = self.duration(item, actor)?;
        let sends = item.sends.iter().map(SentDef::to_sent).collect();
        Ok(match item.kind {
            ItemType::Paired | ItemType::KillMove => {
                let kind = if item.kind == ItemType::Paired { PairKind::Paired } else { PairKind::KillMove };
                Addition::Pair(Pair { second: actor, kind, event: step.event.to_owned(), animation, duration, sends })
            }
            _ => {
                let mut play = Play::new(actor, step.event, &animation, duration);
                if let Some(clip) = &item.clip {
                    play.clip.clone_from(clip);
                }
                play.sends = sends;
                play.motion = item.motion.as_ref().map(MotionDef::to_motion);
                play.registers = item.register;
                play.object.clone_from(&item.object);
                Addition::Play(play)
            }
        })
    }

    /// As the JSON file says, or as long as the animation of the actor.
    fn duration(&self, item: &Item, actor: &ActorFiles) -> Result<f32, String> {
        if let Some(duration) = item.duration {
            return Ok(duration);
        }
        let file =
            steps_of(item).next_back().filter(|_| item.path.is_none()).and_then(|step| self.find(actor, step.file));
        let file = file.ok_or("needs `duration`, or its `file` in `source`")?;
        let duration = hkx_io::animation_duration(&file)?;
        if item.sends.iter().any(|sent| sent.time > duration) {
            return Err(format!("a `time` is not within the {duration} seconds of {}", file.display()));
        }
        Ok(duration)
    }

    /// The file of an actor in `source`.
    fn find(&self, actor: &ActorFiles, file: &str) -> Option<PathBuf> {
        let source = self.source.as_ref()?;
        [source.join(actor.name).join(file), source.join(file)].into_iter().find(|path| path.is_file())
    }

    fn copy_animations(&self, format: Format, files: &mut Files) -> Result<(), String> {
        if self.source.is_none() {
            return Ok(());
        }
        let mut wanted = Vec::new();
        for (item, _) in self.items(format).filter(|(item, _)| item.path.is_none()) {
            let is_pair = matches!(item.kind, ItemType::Paired | ItemType::KillMove);
            for (actor, step) in item.actors.iter().flat_map(|a| steps_of(item).map(move |step| (a, step))) {
                let actor = self.actor(actor)?;
                wanted.push((actor, actor.folder, step.file));
                // Both actors have the file.
                if is_pair && !actor.is_character() {
                    wanted.push((actor, CHARACTER.folder, step.file));
                }
            }
        }
        if format == Format::Fnis {
            for alternate in &self.file.alternates {
                for actor in &alternate.actors {
                    let actor = self.actor(actor)?;
                    let names = alternate.groups.iter().flat_map(|group| &group.files);
                    wanted.extend(names.map(|file| (actor, actor.folder, file.as_str())));
                }
            }
        }
        for (actor, folder, file) in wanted {
            let path = self.find(actor, file).ok_or_else(|| {
                let source = self.source.clone().unwrap_or_default();
                format!("no `{file}` in {}, nor in its folder `{}`", source.display(), actor.name)
            })?;
            let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
            let to = format!("meshes/{folder}/animations/{}/{}", self.namespace(), file.replace('\\', "/"));
            if files.get(&to).is_some_and(|known| *known != bytes) {
                return Err(format!("{to}: two actors have another file of this name there"));
            }
            files.insert(to, bytes);
        }
        Ok(())
    }
}

/// Borrow one inline step or the declared sequence. Only the output format needs owned strings.
struct StepRef<'a> {
    event: &'a str,
    file: &'a str,
}
fn steps_of(item: &Item) -> impl DoubleEndedIterator<Item = StepRef<'_>> {
    let inline = item
        .event
        .as_deref()
        .map(|event| StepRef { event, file: item.file.as_deref().or(item.path.as_deref()).unwrap_or_default() });
    let sequence = if inline.is_some() { &[][..] } else { item.steps.as_slice() };
    inline.into_iter().chain(sequence.iter().map(|step| StepRef { event: &step.event, file: &step.file }))
}
/// A path of the game as a line of a list has it, from the folder of the mod: `Animations\mt_idle.hkx` ->
/// `..\mt_idle.hkx`.
fn list_file(path: &str) -> Option<String> {
    let path = path.replace('/', "\\");
    let (folder, file) = path.split_once('\\')?;
    folder.eq_ignore_ascii_case("animations").then(|| format!("..\\{file}"))
}

/// Far from the ids of the game and of FNIS, and most likely not that of another mod: there are 65536, each with room
/// for 4096 states.
fn first_state_id(code: &str) -> i32 {
    // FNV-1a
    let hash = code.bytes().fold(0x811c_9dc5_u32, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193));
    let [low, high, ..] = hash.to_le_bytes();
    // The low 16 bits select the block. Leave the low 12 bits free for 4096 states.
    // For example, block 0xABCD starts at 0x4ABC_D000.
    let block = i32::from(u16::from_le_bytes([low, high]));
    0x4000_0000 | (block << 12)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::generate::{EXAMPLE, mod_file::ActorDef};

    fn read(json: &str) -> Result<Generator, String> {
        Generator::new(json, Path::new(""))
    }

    /// The error of a mod with one animation.
    fn error_of(formats: &str, animation: &str) -> String {
        let json = format!(r#"{{ "name": "A", "code": "mymod", "formats": {formats}, "animations": [{animation}] }}"#);
        read(&json).err().unwrap_or_default()
    }

    #[test]
    fn the_example_is_valid_and_makes_the_lists_of_fnis() {
        let mut generator = read(EXAMPLE).unwrap();
        generator.source = None; // The files are not there.
        let output = generator.output(Format::Fnis, None).unwrap();
        let list = |path: &str| String::from_utf8(output.files[path].clone()).unwrap();
        let human = list("meshes/actors/character/animations/MyMod/FNIS_MyMod_List.txt");
        assert!(human.contains("b -a,TMyWaveDone/1.80 MyWave wave.hkx\n"), "{human}");
        assert!(human.contains("km -a,D4.0 MyKill kill.hkx\n"), "{human}");
        assert!(human.contains("s -a MyDance1 dance1.hkx\n+ -a MyDance2 dance2.hkx\n"), "{human}");
        let troll = list("meshes/actors/troll/animations/MyMod/FNIS_MyMod_troll_List.txt");
        assert!(
            troll.contains("b -a MyRoar roar.hkx\nMD 3.00 0 120 0\nRD 3.00 0 0 0.70710677 0.70710677\n"),
            "{troll}"
        );
        assert!(output.files.contains_key("meshes/actors/troll/behaviors/FNIS_MyMod_troll_Behavior.hkx"));
    }

    #[test]
    fn what_a_format_cannot_have_is_an_error() {
        let error = error_of(r#"["pandora"]"#, r#"{ "type": "paired", "event": "A", "file": "a.hkx", "duration": 1 }"#);
        assert!(error.contains("`A`: a Pandora patch cannot have animations of two actors"), "{error}");
        let error =
            error_of(r#"["nemesis"]"#, r#"{ "actors": ["troll"], "event": "A", "file": "a.hkx", "duration": 1 }"#);
        assert!(error.contains("Nemesis cannot add animations to `troll`"), "{error}");
        let error = error_of(r#"["fnis"]"#, r#"{ "event": "A", "path": "Other\\a.hkx", "duration": 1 }"#);
        assert!(error.contains("FNIS plays only files in `Animations`"), "{error}");
        let motion = r#"{ "event": "A", "file": "a.hkx", "motion": { "turns": [{ "time": 2, "degrees": 9 }, { "time": 1, "degrees": 0 }] } }"#;
        assert!(error_of(r#"["fnis"]"#, motion).contains("must be later"));
        let motion = r#"{ "event": "A", "path": "Animations\\Eat.hkx", "register": false, "duration": 1, "motion": { "turns": [] } }"#;
        assert!(error_of(r#"["nemx"]"#, motion).contains("has one already"));
        // Unless the animation is not for this format.
        let json = r#"{ "type": "paired", "event": "A", "file": "a.hkx", "duration": 1, "formats": ["fnis"] }"#;
        assert_eq!(error_of(r#"["fnis", "pandora"]"#, json), "");
    }

    #[test]
    fn a_list_plays_an_animation_of_the_game() {
        let json = r#"{ "name": "A", "code": "mymod", "formats": ["fnis"], "animations": [
            { "event": "Wave", "path": "Animations\\IdleWave.hkx", "register": false },
            { "event": "Other", "path": "animations/Their/a.hkx" }
        ] }"#;
        let files = read(json).unwrap().output(Format::Fnis, None).unwrap().files;
        let list = &files["meshes/actors/character/animations/mymod/FNIS_mymod_List.txt"];
        let list = String::from_utf8_lossy(list);
        assert!(list.contains("b -a,k Wave ..\\IdleWave.hkx\n"), "{list}");
        assert!(list.contains("b -a Other ..\\Their\\a.hkx\n"), "{list}");
    }

    /// Needs the game; without it, it does nothing.
    #[test]
    fn a_patch_has_objects_and_payloads() {
        if GameFiles::find(None).is_err() {
            return;
        }
        let json = r#"{ "name": "A", "code": "mymod", "formats": ["nemesis", "pandora", "nemx"], "animations": [{
            "event": "Eat", "path": "Animations\\Eat.hkx", "duration": 2, "object": "AnimObjectBread",
            "sends": [{ "event": "AnimObjDraw", "time": 1, "payload": "AnimObjectGoblet" }, { "event": "EatDone", "time": 1.5 }]
        }] }"#;
        let nemx = "nemesis_engine/mods/mymod/meshes/actors/character/behaviors/0_master.nemx";
        for (format, objects, unequip) in [
            (Format::Nemesis, "0_master/", "$eventID[AnimObjectUnequip]$"),
            (Format::Pandora, "0_master.xml", "$eventID[AnimObjectUnequip]$"),
            (Format::Nemx, nemx, "$@EventID[AnimObjectUnequip]$"),
        ] {
            let files = read(json).unwrap().output(format, None).unwrap().files;
            let master = files.iter().filter(|(path, _)| path.contains(objects));
            let text: String = master.map(|(_, bytes)| String::from_utf8_lossy(bytes)).collect();
            for part in [">AnimObjectBread<", ">AnimObjectGoblet<", ">Animations\\Eat.hkx<", unequip] {
                assert!(text.contains(part), "{part} in {format:?}");
            }
        }
    }

    #[test]
    fn a_folder_without_the_game_is_an_error() {
        let error = read(EXAMPLE).unwrap().output(Format::Nemesis, Some(Path::new("nowhere"))).unwrap_err();
        assert!(error.contains("--skyrim"), "{error}");
    }

    #[test]
    fn mistakes_are_told_all_at_once() {
        let error = error_of(
            r#"["fnis"]"#,
            r#"{ "actors": ["trol"], "event": "A B", "file": "../a.hkx", "duration": 1, "sends": [{ "event": "C", "time": 2 }] }"#,
        );
        for part in ["no actor `trol`", "`A B`: no spaces", "`../a.hkx`", "not within the `duration`"] {
            assert!(error.contains(part), "{part} is not in: {error}");
        }
        let twice = r#"{ "event": "A", "file": "a.hkx" }, { "event": "a", "file": "b.hkx" }"#;
        assert!(error_of(r#"["fnis"]"#, twice).contains("has the event `a` twice"));
        assert!(error_of(r#"["fnis"]"#, r#"{ "evnt": "A" }"#).contains("unknown field `evnt`"));
    }

    #[test]
    fn an_actor_can_be_described_in_the_file() {
        let mut actor = serde_json::to_value(ActorDef::from(ALL[1])).unwrap();
        actor["name"] = "my_beast".into();
        actor["folder"] = "actors/mybeast".into();
        let json = serde_json::json!({
            "name": "A", "code": "mymod", "formats": ["fnis"], "actors": [actor],
            "animations": [{ "actors": ["my_beast"], "event": "A", "file": "a.hkx" }],
        });
        let output = read(&json.to_string()).unwrap().output(Format::Fnis, None).unwrap();
        let list = "meshes/actors/mybeast/animations/mymod/FNIS_mymod_my_beast_List.txt";
        assert!(output.files.contains_key(list), "{:?}", output.files.keys());
    }

    #[test]
    fn state_ids_depend_on_the_code_and_leave_room() {
        let ids = ["mymod", "mymoe", "abcd", "ptsfn"].map(first_state_id);
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
        assert!(ids.iter().all(|id| (0x4000_0000..0x5000_0000).contains(id) && id % 0x1000 == 0), "{ids:x?}");
    }
}
