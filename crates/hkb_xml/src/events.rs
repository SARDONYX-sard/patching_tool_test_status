use std::fmt::Write as _;

use hkx::Object;

use super::{Id, ObjectBuilder, Text};

/// Events with payloads (the name of a [`string_payload`]), sent when a state is entered or left.
pub fn event_properties<'a>(
    events: impl IntoIterator<Item = (Id<'a>, Option<Text<'a>>)>,
) -> Result<Object<'a>, String> {
    let events = events.into_iter().map(|(id, payload)| event_property(id, payload)).collect::<Result<Vec<_>, _>>()?;
    Ok(ObjectBuilder::new("hkbStateMachineEventPropertyArray")?.objects("events", events)?.build())
}

pub(super) fn event_property<'a>(id: Id<'a>, payload: Option<Text<'a>>) -> Result<Object<'a>, String> {
    Ok(ObjectBuilder::new("hkbEventProperty")?.event("id", id)?.pointer("payload", payload)?.build())
}

/// e.g. the `AnimObject` of `AnimObjLoad`.
pub fn string_payload<'a>(data: impl Into<Text<'a>>) -> Result<Object<'a>, String> {
    Ok(ObjectBuilder::new("hkbStringEventPayload")?.text("data", data)?.build())
}

/// The elements of `eventInfos` for new events: `{ flags: 0 }` each.
#[must_use]
pub fn event_infos(count: usize, depth: usize) -> String {
    let tabs = "\t".repeat(depth);
    let mut out = String::new();
    for _ in 0..count {
        let _ = writeln!(out, "{tabs}<hkobject>\n{tabs}\t<hkparam name=\"flags\">0</hkparam>\n{tabs}</hkobject>");
    }
    out
}

/// `<hkcstring>` lines.
#[must_use]
pub fn strings<S: AsRef<str>>(values: &[S], depth: usize) -> String {
    let tabs = "\t".repeat(depth);
    let mut out = String::new();
    for value in values {
        let _ = writeln!(out, "{tabs}<hkcstring>{}</hkcstring>", value.as_ref());
    }
    out
}
