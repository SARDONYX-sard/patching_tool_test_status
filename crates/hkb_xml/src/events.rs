use std::fmt::Write as _;

use super::{close, open, param};

/// Events with payloads (`null`, or an `hkbStringEventPayload`), sent when a state is entered or left.
#[must_use]
pub fn event_properties(name: &str, events: &[(impl std::fmt::Display, &str)]) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbStateMachineEventPropertyArray", "0xb07b4388");
    let _ = writeln!(out, xml_lines!(3 r#"<hkparam name="events" numelements="{}">"#), events.len());
    for (id, payload) in events {
        let _ = write!(
            out,
            xml_lines! {
                4 "<hkobject>",
                  5 r#"<hkparam name="id">{id}</hkparam>"#,
                  5 r#"<hkparam name="payload">{payload}</hkparam>"#,
                4 "</hkobject>",
            },
            id = id,
            payload = payload
        );
    }
    out.push_str(xml_lines!(3 "</hkparam>",));
    close(&mut out);
    out
}

/// e.g. the `AnimObject` of `AnimObjLoad`.
#[must_use]
pub fn string_payload(name: &str, data: &str) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbStringEventPayload", "0xed04256a");
    param(&mut out, "data", data);
    close(&mut out);
    out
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
