use std::fmt::Write as _;

use super::{close, open, param};

/// An event at a time of a clip.
#[derive(Debug, Clone)]
pub struct Trigger {
    /// Seconds. Negative and `relative_to_end` for a time before the end.
    pub local_time: f32,
    pub event: String,
    pub relative_to_end: bool,
    /// The name of an `hkbStringEventPayload`.
    pub payload: Option<String>,
}

impl Trigger {
    /// `time`: seconds from the start.
    #[must_use]
    pub const fn new(time: f32, event: String) -> Self {
        Self { local_time: time, event, relative_to_end: false, payload: None }
    }

    /// `time`: seconds from the end, negative.
    #[must_use]
    pub const fn before_end(time: f32, event: String) -> Self {
        Self { local_time: time, event, relative_to_end: true, payload: None }
    }
}

#[must_use]
pub fn clip_generator(
    name: &str,
    clip_name: &str,
    animation: &str,
    triggers: Option<&str>,
    single_play: bool,
) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbClipGenerator", "0x333b85b9");
    param(&mut out, "variableBindingSet", "null");
    param(&mut out, "userData", 0);
    param(&mut out, "name", clip_name);
    param(&mut out, "animationName", animation);
    param(&mut out, "triggers", triggers.unwrap_or("null"));
    param(&mut out, "cropStartAmountLocalTime", "0.000000");
    param(&mut out, "cropEndAmountLocalTime", "0.000000");
    param(&mut out, "startTime", "0.000000");
    param(&mut out, "playbackSpeed", "1.000000");
    param(&mut out, "enforcedDuration", "0.000000");
    param(&mut out, "userControlledTimeFraction", "0.000000");
    param(&mut out, "animationBindingIndex", -1);
    param(&mut out, "mode", if single_play { "MODE_SINGLE_PLAY" } else { "MODE_LOOPING" });
    param(&mut out, "flags", 0);
    close(&mut out);
    out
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
#[must_use]
pub fn synchronized_clip(name: &str, event: &str, clip: &str, role: PairRole) -> String {
    let mut out = String::new();
    open(&mut out, name, "BSSynchronizedClipGenerator", "0xd83bea64");
    param(&mut out, "variableBindingSet", "null");
    param(&mut out, "userData", 0);
    param(&mut out, "name", event);
    param(&mut out, "pClipGenerator", clip);
    // `&#9216;`: no string, as hkxcmd writes it.
    param(&mut out, "SyncAnimPrefix", if role == PairRole::First { "&#9216;" } else { "2_" });
    param(&mut out, "bSyncClipIgnoreMarkPlacement", "false");
    param(&mut out, "fGetToMarkTime", "0.000000");
    param(&mut out, "fMarkErrorThreshold", "0.100000");
    param(&mut out, "bLeadCharacter", role == PairRole::Second);
    param(&mut out, "bReorientSupportChar", "true");
    param(&mut out, "bApplyMotionFromRoot", "false");
    param(&mut out, "sAnimationBindingIndex", -1);
    close(&mut out);
    out
}

#[must_use]
pub fn clip_triggers(name: &str, triggers: &[Trigger]) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbClipTriggerArray", "0x59c23a0f");
    let _ = writeln!(out, xml_lines!(3 r#"<hkparam name="triggers" numelements="{}">"#), triggers.len());
    for trigger in triggers {
        let _ = write!(
            out,
            xml_lines! {
                4 "<hkobject>",
                  5 r#"<hkparam name="localTime">{:.6}</hkparam>"#,
                  5 r#"<hkparam name="event">"#,
                    6 "<hkobject>",
                      7 r#"<hkparam name="id">{}</hkparam>"#,
                      7 r#"<hkparam name="payload">{}</hkparam>"#,
                    6 "</hkobject>",
                  5 "</hkparam>",
                  5 r#"<hkparam name="relativeToEndOfClip">{}</hkparam>"#,
                  5 r#"<hkparam name="acyclic">false</hkparam>"#,
                  5 r#"<hkparam name="isAnnotation">false</hkparam>"#,
                4 "</hkobject>",
            },
            trigger.local_time,
            trigger.event,
            trigger.payload.as_deref().unwrap_or("null"),
            trigger.relative_to_end
        );
    }
    out.push_str(xml_lines!(3 "</hkparam>",));
    close(&mut out);
    out
}
