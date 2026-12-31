//! Animation data for clips with motion and animation sets for pairs.

use std::{borrow::Cow, fmt::Write as _};

use super::{Patches, Syntax, edits::roles};
use crate::{
    Motion, Pair, Play,
    actors::ActorFiles,
    anim_sets::{self, AnimSets},
};

/// The clips with a motion.
///
/// ```text
/// Syntax::Nemesis, Ext   animationdatasinglefile/DefaultMale~1/<clip>~mymod$0.txt, mymod$0.txt
/// Syntax::Pandora        animationdatasinglefile/DefaultMale/<clip>.txt (the id is in it), mymod$0.txt
/// Syntax::Nemx           meshes/animationdatasinglefile/DefaultMale.txt~1.txt/<clip>~mymod$0.txt, mymod$0.txt
/// ```
///
/// The second `.txt` of [`Syntax::Nemx`]: that Nemesis cuts what is after the last dot off, also of a folder. It says
/// nothing about `DefaultMale.txt~1`, but leaves its files out, and it crashes at `DefaultMale~1`.
///
/// The number of a clip and of its motion is that of its animation in `animationNames`, in the files of the game.
/// Patchers write any that is free for `mymod$0`; only the rewritten Nemesis wants a number, and has a macro for it.
pub(super) fn add_anim_data(patches: &mut Patches<'_>, actor: &ActorFiles, plays: &[&Play]) -> Result<(), String> {
    let Patches { root, code, syntax, .. } = patches;
    let with_motion = plays.iter().filter_map(|play| Some((play, play.motion.as_ref()?)));

    for (index, (play, motion)) in with_motion.enumerate() {
        if *syntax == Syntax::Nemx && !play.registers {
            return Err(format!("{}: `{}` is of the game, and has a motion already", play.event, play.animation));
        }

        let file_id = format!("{code}${index}");
        let lines = motion_lines(motion);

        for (project, character) in actor.anim_data.iter().zip(actor.characters) {
            let folder = data_folder(*syntax, project);
            let clip_file = if *syntax == Syntax::Pandora {
                Cow::Borrowed(play.clip.as_str())
            } else {
                Cow::Owned(format!("{}~{file_id}", play.clip))
            };

            let clip_id = if *syntax == Syntax::Nemx {
                Cow::Owned(animation_order(&actor.path(character), &play.animation))
            } else {
                Cow::Borrowed(file_id.as_str())
            };

            let clip = format!("{}\n{clip_id}\n1\n0\n0\n0\n", play.clip);
            let motion = format!("{clip_id}\n{}\n{}", play.duration, lines);

            patches.files.insert(format!("{root}/{folder}/{clip_file}.txt"), clip.into_bytes());
            patches.files.insert(format!("{root}/{folder}/{file_id}.txt"), motion.into_bytes());
        }
    }
    Ok(())
}

fn data_folder(syntax: Syntax, project: &str) -> String {
    match syntax {
        Syntax::Pandora => {
            let name = project.split('~').next().unwrap_or(project);
            format!("animationdatasinglefile/{name}")
        }
        Syntax::Nemesis | Syntax::Ext => format!("animationdatasinglefile/{project}"),
        Syntax::Nemx => {
            let project = project.replace('~', ".txt~");
            format!("meshes/animationdatasinglefile/{project}.txt")
        }
    }
}

/// The macro of the rewritten Nemesis for the index of an animation in the `animationNames` of a character file.
fn animation_order(character: &str, animation: &str) -> String {
    format!("$@AnimationOrder[{}][{animation}]$", character.replace('/', "\\"))
}

/// The number of moves and the moves, `<time> <x> <y> <z>`; the same of the turns, as quaternions.
fn motion_lines(motion: &Motion) -> String {
    let mut out = format!("{}\n", motion.moves.len());
    for (time, [x, y, z]) in &motion.moves {
        let _ = writeln!(out, "{time} {x} {y} {z}");
    }

    let _ = writeln!(out, "{}", motion.turns.len());
    for (time, degrees) in &motion.turns {
        let _ = writeln!(out, "{time} {}", crate::quaternion(*degrees));
    }

    out
}

/// `DefaultMale~1` of the animation data is `DefaultMaleData~DefaultMale` in the animation sets.
fn sets_project(project: &str) -> String {
    let project = project.split('~').next().unwrap_or(project);
    format!("{project}Data~{project}")
}

/// The animations of pairs in the sets of an actor: see [`anim_sets`].
pub(super) fn add_anim_sets(
    patches: &mut Patches<'_>,
    actor: &ActorFiles,
    pairs: &[&Pair],
    sets: &AnimSets,
) -> Result<(), String> {
    let Patches { files, root, code, syntax } = patches;
    let is_nemx = *syntax == Syntax::Nemx;
    let Some(place) = actor.pairs.filter(|_| !pairs.is_empty()) else { return Ok(()) };

    let existing = place.set.map(|set| {
        let animations: Vec<_> = pairs.iter().map(|pair| pair.animation.clone()).collect();
        (set, animations)
    });
    let prefix = if is_nemx { String::new() } else { format!("{code}$") };

    for project in actor.anim_data {
        let project = sets_project(project);
        let folder = if is_nemx {
            format!("{root}/meshes/animationsetdatasinglefile/{project}.txt")
        } else {
            format!("{root}/animationsetdatasinglefile/{project}")
        };

        if let Some((set, animations)) = &existing {
            let mark = |lines: &str| syntax.marked(code, lines);
            let text = sets.with_files(&project, set, actor.folder, animations, mark)?;
            files.insert(format!("{folder}/{set}.txt"), text.into_bytes());
            continue;
        }

        let mut names = Vec::new();
        for pair in pairs {
            for &role in roles(actor, pair) {
                let event = pair.event_of(role);
                let set = anim_sets::new_set(&event, actor.folder, &pair.animation);
                files.insert(format!("{folder}/{prefix}{event}.txt"), set.into_bytes());
                names.push(event);
            }
        }

        if !is_nemx {
            files.insert(format!("{folder}/$header$.txt"), sets.header(&project, code, &names)?.into_bytes());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_motion_as_lines() {
        let motion = Motion { moves: vec![(1.25, [0.0, 60.0, 0.0]), (3.0, [0.0; 3])], turns: vec![(3.0, 0.0)] };
        assert_eq!(motion_lines(&motion), "2\n1.25 0 60 0\n3 0 0 0\n1\n3 0 0 0 1\n");
    }

    #[test]
    fn each_syntax_preserves_the_expected_project_suffix() {
        let project = "DefaultMale~1";
        assert_eq!(data_folder(Syntax::Pandora, project), "animationdatasinglefile/DefaultMale");
        assert_eq!(data_folder(Syntax::Nemesis, project), "animationdatasinglefile/DefaultMale~1");
        assert_eq!(data_folder(Syntax::Nemx, project), "meshes/animationdatasinglefile/DefaultMale.txt~1.txt");
    }
}
