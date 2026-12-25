//! Reading skeletons, and writing animations and behaviors as hkx files of Skyrim SE.
use std::path::Path;

use hkx::{
    Document, IdMaps, Value,
    schema::{HK2010, PointerSize},
    write_bytes,
};
use rig::{Animation, Skeleton};

use crate::{GameFiles, actors::ActorFiles};

/// The skeleton of an actor of the game.
///
/// # Errors
/// The file cannot be read, or has no skeleton.
pub fn read_skeleton(files: &GameFiles, actor: &ActorFiles) -> Result<Skeleton, String> {
    let name = actor.path(actor.skeleton);
    let bytes = files.read(&name)?;
    let document = hkx::read_bytes(&bytes).map_err(|error| format!("{name}: {error}"))?;
    rig_hkx::read_skeleton(&document).map_err(|error| format!("{name}: {error}"))
}

/// How long an animation file plays, in seconds.
///
/// # Errors
/// The file cannot be read, or has no animation.
pub fn animation_duration(path: &Path) -> Result<f32, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let document = hkx::read_bytes(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    let base = document.schema.find("hkaAnimation");
    let mut animations = document.objects().map(|(_, object)| object);
    let animation = animations.find(|object| base.is_some_and(|base| object.class.is_a(base)));
    match animation.and_then(|object| object.get("duration")) {
        Some(&Value::F32(duration)) => Ok(duration),
        _ => Err(format!("{}: no animation", path.display())),
    }
}

/// An animation file, 64bit.
///
/// # Errors
/// The animation does not fit to the skeleton.
pub fn animation_to_hkx(animation: &Animation, skeleton: &Skeleton) -> Result<Vec<u8>, String> {
    let mut document = rig_hkx::write_animation(animation, skeleton, &HK2010).map_err(|error| error.to_string())?;
    name_tracks(&mut document, skeleton);
    to_bytes(document)
}

/// The names of the bones as the names of the annotation tracks, as the animations of the game have them.
///
/// Those of an animation for two actors tell which tracks are of which actor (`PairedRoot`, `2_...`).
fn name_tracks(document: &mut Document<'_>, skeleton: &Skeleton) {
    let ids: Vec<_> = document.objects().map(|(id, _)| id).collect();
    for id in ids {
        let Some(object) = document.get_mut(id) else { continue };
        if object.class.name != "hkaSplineCompressedAnimation" {
            continue;
        }
        let Some(Value::Array(tracks)) = object.get_mut("annotationTracks") else { continue };
        for (track, bone) in tracks.iter_mut().zip(&skeleton.bones) {
            if let Value::Struct(fields) = track
                && let Some(name) = fields.first_mut()
            {
                *name = Value::String(Some(bone.name.clone().into()));
            }
        }
    }
}

/// A behavior written as XML (the format of hkxcmd), as a 64bit hkx file.
///
/// The same checks as `hkxc check` are done: a pointer to an object of the wrong class is an error.
///
/// # Errors
/// The XML is not valid, or has a problem that would crash the game.
pub fn xml_to_hkx(xml: &str) -> Result<Vec<u8>, String> {
    let document = hkx::read_xml(xml).map_err(|error| error.to_string())?;
    let problems = document.check();
    if !problems.is_empty() {
        let list: Vec<String> = problems.iter().map(ToString::to_string).collect();
        return Err(list.join("\n"));
    }
    to_bytes(document)
}

fn to_bytes(mut document: Document<'_>) -> Result<Vec<u8>, String> {
    document.sort_for_bytes();
    let header = document.header_for(PointerSize::Eight);
    write_bytes(&document, &header, &IdMaps::of(&document)).map_err(|error| error.to_string())
}
