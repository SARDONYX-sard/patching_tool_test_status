use hkx::Object;

use super::{Id, ObjectBuilder, Text, events::event_property};

/// An event at a time of a clip.
#[derive(Debug, Clone)]
pub struct Trigger<'a> {
    /// Seconds. Negative and `relative_to_end` for a time before the end.
    pub local_time: f32,
    pub event: Id<'a>,
    pub relative_to_end: bool,
    /// The name of an `hkbStringEventPayload`.
    pub payload: Option<Text<'a>>,
}

impl<'a> Trigger<'a> {
    /// `time`: seconds from the start.
    #[must_use]
    pub const fn new(time: f32, event: Id<'a>) -> Self {
        Self { local_time: time, event, relative_to_end: false, payload: None }
    }

    /// `time`: seconds from the end, negative.
    #[must_use]
    pub const fn before_end(time: f32, event: Id<'a>) -> Self {
        Self { local_time: time, event, relative_to_end: true, payload: None }
    }
}

/// `triggers`: the name of [`clip_triggers`].
pub fn clip_generator<'a>(
    clip_name: impl Into<Text<'a>>,
    animation: impl Into<Text<'a>>,
    triggers: Option<Text<'a>>,
    single_play: bool,
) -> Result<Object<'a>, String> {
    let clip = ObjectBuilder::new("hkbClipGenerator")?
        .text("name", clip_name)?
        .text("animationName", animation)?
        .pointer("triggers", triggers)?
        .real("playbackSpeed", 1.0)?
        .int("animationBindingIndex", -1)?
        .names("mode", if single_play { "MODE_SINGLE_PLAY" } else { "MODE_LOOPING" })?;
    Ok(clip.build())
}

/// Which actor of an animation for two a [`synchronized_clip`] plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairRole {
    /// The one that starts it: the tracks without a prefix.
    First,
    /// Its target: the tracks `2_...`.
    Second,
}

/// The clip of one actor of an animation for two, with the fields that FNIS gives it.
pub fn synchronized_clip<'a>(
    event: impl Into<Text<'a>>,
    clip: impl Into<Text<'a>>,
    role: PairRole,
) -> Result<Object<'a>, String> {
    let sync = ObjectBuilder::new("BSSynchronizedClipGenerator")?
        .text("name", event)?
        .pointer("pClipGenerator", Some(clip.into()))?
        .real("fMarkErrorThreshold", 0.1)?
        .bool("bLeadCharacter", role == PairRole::Second)?
        .bool("bReorientSupportChar", true)?
        .int("sAnimationBindingIndex", -1)?;

    // The first actor has no string, which is not the same as an empty one.
    let sync = if role == PairRole::Second { sync.text("SyncAnimPrefix", "2_")? } else { sync };
    Ok(sync.build())
}

pub fn clip_triggers<'a>(triggers: impl IntoIterator<Item = Trigger<'a>>) -> Result<Object<'a>, String> {
    let triggers = triggers.into_iter().map(clip_trigger).collect::<Result<Vec<_>, _>>()?;
    Ok(ObjectBuilder::new("hkbClipTriggerArray")?.objects("triggers", triggers)?.build())
}

fn clip_trigger(trigger: Trigger<'_>) -> Result<Object<'_>, String> {
    let element = ObjectBuilder::new("hkbClipTrigger")?
        .real("localTime", trigger.local_time)?
        .object("event", event_property(trigger.event, trigger.payload)?)?
        .bool("relativeToEndOfClip", trigger.relative_to_end)?;
    Ok(element.build())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{IdMacro, NamedObject, write_object};

    /// What Nemesis and Pandora read. Each field is there, also those with a default.
    #[test]
    fn xml_of_a_clip() {
        let clip = clip_generator("Wave_Clip", r"Animations\MyMod\wave.hkx", Some("#mymod$2".into()), true).unwrap();

        let mut xml = String::new();
        write_object(&mut xml, &NamedObject::new("#mymod$1", clip), IdMacro::Standard, 2).unwrap();

        let expected = xml_lines! {
            2 r##"<hkobject name="#mymod$1" class="hkbClipGenerator" signature="0x333b85b9">"##,
              3 r#"<hkparam name="variableBindingSet">null</hkparam>"#,
              3 r#"<hkparam name="userData">0</hkparam>"#,
              3 r#"<hkparam name="name">Wave_Clip</hkparam>"#,
              3 r#"<hkparam name="animationName">Animations\MyMod\wave.hkx</hkparam>"#,
              3 r##"<hkparam name="triggers">#mymod$2</hkparam>"##,
              3 r#"<hkparam name="cropStartAmountLocalTime">0.000000</hkparam>"#,
              3 r#"<hkparam name="cropEndAmountLocalTime">0.000000</hkparam>"#,
              3 r#"<hkparam name="startTime">0.000000</hkparam>"#,
              3 r#"<hkparam name="playbackSpeed">1.000000</hkparam>"#,
              3 r#"<hkparam name="enforcedDuration">0.000000</hkparam>"#,
              3 r#"<hkparam name="userControlledTimeFraction">0.000000</hkparam>"#,
              3 r#"<hkparam name="animationBindingIndex">-1</hkparam>"#,
              3 r#"<hkparam name="mode">MODE_SINGLE_PLAY</hkparam>"#,
              3 r#"<hkparam name="flags">0</hkparam>"#,
            2 "</hkobject>",
        };
        assert_eq!(xml, expected);
    }
}
