//! Reading skeletons, and writing animations and behaviors as hkx files of Skyrim SE.
use std::{collections::HashMap, path::Path};

use hkx::{
    Document, Header, IdMaps, Name, ObjId, Value,
    schema::{HK2010, PointerSize},
    write_bytes,
};
use rig::{Animation, Skeleton};

use crate::{
    GameFiles,
    actors::ActorFiles,
    hkb::{NamedObject, Text},
};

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
    checked_bytes(hkx::read_xml(xml).map_err(|error| error.to_string())?)
}

/// All objects of a behavior, as a 64bit hkx file. They are in the file in the order that the game needs.
///
/// The checks are those of [`xml_to_hkx`].
///
/// # Errors
/// - Two objects have the same name.
/// - A pointer is to an object that is not there, or of the wrong class.
/// - There is no event or variable of a name.
pub fn objects_to_hkx(objects: Vec<NamedObject<'_>>) -> Result<Vec<u8>, String> {
    checked_bytes(document_of(objects)?)
}

/// Pointers by name become those of the document. Any object may point to any other, so all names come first.
fn document_of(objects: Vec<NamedObject<'_>>) -> Result<Document<'_>, String> {
    let mut document = Document::new(&HK2010, Header::skyrim_se());
    let mut ids = HashMap::with_capacity(objects.len());

    for NamedObject { name, .. } in &objects {
        let id = document.reserve(Name::Text(name.clone()));
        if ids.insert(name.clone(), id).is_some() {
            return Err(format!("two objects have the name {name}"));
        }
    }

    for NamedObject { name, mut object } in objects {
        for value in &mut object.fields {
            link(value, &mut document, &mut ids);
        }
        if let Some(&id) = ids.get(&name) {
            document.define(id, object);
        }
    }

    Ok(document)
}

fn link<'a>(value: &mut Value<'a>, document: &mut Document<'a>, ids: &mut HashMap<Text<'a>, ObjId>) {
    match value {
        Value::Named(name) => {
            // A name without an object is kept: the check then tells what points to it.
            let name = std::mem::take(name);
            let id = *ids.entry(name).or_insert_with_key(|name| document.reserve(Name::Text(name.clone())));
            *value = Value::Pointer(Some(id));
        }
        Value::Struct(values) => values.iter_mut().for_each(|value| link(value, document, ids)),
        Value::Array(values) => values.iter_mut().for_each(|value| link(value, document, ids)),
        _ => {}
    }
}

fn checked_bytes(document: Document<'_>) -> Result<Vec<u8>, String> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hkb;

    fn state(generator: &'static str) -> NamedObject<'static> {
        NamedObject::new("#0001", hkb::state_info("State", 0, generator, hkb::StateEvents::default()).unwrap())
    }

    fn clip(name: &'static str) -> NamedObject<'static> {
        NamedObject::new(name, hkb::clip_generator("Clip", "clip.hkx", None, true).unwrap())
    }

    #[test]
    fn an_object_may_point_to_a_later_one() {
        objects_to_hkx(vec![state("#0002"), clip("#0002")]).unwrap();
    }

    #[test]
    fn wrong_names_and_targets_are_errors() {
        for (objects, message) in [
            (vec![state("#0002")], "#0001 hkbStateMachineStateInfo.generator -> #0002: the object does not exist"),
            (vec![state("#0001")], "#0001 hkbStateMachineStateInfo.generator -> #0001: expected hkbGenerator"),
            (vec![clip("#0002"), clip("#0002")], "two objects have the name #0002"),
        ] {
            let error = objects_to_hkx(objects).unwrap_err();
            assert!(error.contains(message), "{error}");
        }
    }

    /// A patch leaves the number of an event to the patcher. A whole behavior must have the event.
    #[test]
    fn an_unknown_event_is_an_error() {
        let trigger = hkb::Trigger::new(0.0, hkb::Id::name("Missing"));
        let triggers = hkb::clip_triggers([trigger]).unwrap();
        let error = objects_to_hkx(vec![NamedObject::new("#0001", triggers)]).unwrap_err();
        assert!(error.contains("Missing"), "{error}");
    }
}
