//! Behaviors of the game, read from the files of the user: nothing of them is in this repository.
//!
//! Nemesis patches are whole objects of a behavior, with the lines of a mod between markers. So the objects
//! that a patch changes are copied from the behavior of the game when the mod is made.
//!
//! ```text
//! meshes/actors/character/behaviors/0_master.hkx
//!   -> XML with the object IDs of hkxcmd (`#0340`), which Nemesis and Pandora use
//! ```
use crate::{GameFiles, hkb::xml_lines};

/// One behavior file as XML.
#[derive(Debug)]
pub struct Behavior {
    xml: String,
}

impl Behavior {
    /// # Errors
    /// The file cannot be read, or is no hkx file.
    pub fn read(files: &GameFiles, name: &str) -> Result<Self, String> {
        let error = |error: &dyn std::fmt::Display| format!("{name}: {error}");
        let bytes = files.read(name)?;
        let mut document = hkx::read_bytes(&bytes).map_err(|e| error(&e))?;
        document.sort_for_xml();
        hkxcmd_ids::assign_ids(&mut document).map_err(|e| error(&e))?;
        let xml = hkx::write_xml(&document).map_err(|e| error(&e))?;
        Ok(Self { xml })
    }

    /// The text of the object `name` (e.g. `#0340`), from `<hkobject` to `</hkobject>`.
    #[must_use]
    pub fn object(&self, name: &str) -> Option<&str> {
        // Objects are at the depth of 2 tabs; the structs in their fields are deeper.
        const CLOSE: &str = xml_lines! {
            0 "",
            2 "</hkobject>"
        };
        let tag = self.xml.find(&format!("<hkobject name=\"{name}\""))?;
        // From the start of the line, with the tabs in front.
        let text = &self.xml[start_of_line(&self.xml, tag)..];
        let length = text.find(CLOSE)?.saturating_add(CLOSE.len());
        text.get(..length)
    }

    /// The value of a field that is no array, e.g. `wildcardTransitions` -> `#0341`.
    #[must_use]
    pub fn field(&self, object: &str, field: &str) -> Option<&str> {
        let (_, rest) = self.object(object)?.split_once(&format!("<hkparam name=\"{field}\">"))?;
        let (value, _) = rest.split_once("</hkparam>")?;
        Some(value.trim())
    }

    /// The name of the first object of a class: e.g. the first `hkbStateMachine` of the graph.
    #[must_use]
    pub fn first_of_class(&self, class: &str) -> Option<&str> {
        let (before, _) = self.xml.split_once(&format!("class=\"{class}\""))?;
        let (_, name) = before.rsplit_once("<hkobject name=\"")?;
        let (name, _) = name.split_once('"')?;
        Some(name)
    }

    /// The index of a string of an array, e.g. the event `IdleForceDefaultState` of `eventNames`.
    #[must_use]
    pub fn index_in(&self, object: &str, field: &str, value: &str) -> Option<usize> {
        let (_, rest) = self.object(object)?.split_once(&format!("<hkparam name=\"{field}\""))?;
        let (array, _) = rest.split_once("</hkparam>")?;
        let mut strings =
            array.lines().filter_map(|line| line.trim().strip_prefix("<hkcstring>")?.strip_suffix("</hkcstring>"));
        strings.position(|string| string == value)
    }
}

/// Where the line with the byte `at` starts.
fn start_of_line(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |newline| newline.saturating_add(1))
}

/// An object as Nemesis has it in its templates: without the comments of fields that are not written, and
/// with one pointer for each line.
#[must_use]
pub fn nemesis_object(object: &str) -> String {
    let mut out = String::with_capacity(object.len());
    for line in object.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("<!--") && trimmed.ends_with("SERIALIZE_IGNORED -->") {
            continue;
        }
        let is_pointers = !trimmed.is_empty() && trimmed.split_whitespace().all(|word| word.starts_with('#'));
        if is_pointers {
            let indent = line.strip_suffix(line.trim_start()).unwrap_or_default();
            for pointer in trimmed.split_whitespace() {
                out.push_str(indent);
                out.push_str(pointer);
                out.push('\n');
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Where the closing tag of the array `field` starts, in bytes: elements added there are its last ones.
fn end_of_array(object: &str, field: &str) -> Result<usize, String> {
    let open = format!("<hkparam name=\"{field}\" numelements=");
    let start = object.find(&open).ok_or_else(|| format!("no array `{field}`"))?;
    // The closing tag is on its own line after the elements, as deep as the opening one. The structs of
    // the elements have their own, deeper ones.
    let close = format!("\n{}</hkparam>", &object[start_of_line(object, start)..start]);
    let found = object[start..].find(&close).ok_or_else(|| format!("`{field}` is not closed"))?;
    // After the newline.
    Ok(start.saturating_add(found).saturating_add(1))
}

/// `object` with `block` (new elements between the markers of a mod) at the end of the array `field`.
///
/// # Errors
/// The object has no such array.
pub fn nemesis_append(object: &str, field: &str, block: &str) -> Result<String, String> {
    let (before, after) = object.split_at(end_of_array(object, field)?);
    Ok([before, block, after].concat())
}

/// The same edit as [`nemesis_append`] for the rewritten Nemesis, which needs only the place of it:
///
/// ```text
/// <hkobject name="#0106" class="hkbBehaviorGraphStringData" signature="0xc713064e">
/// <!-- GOTO ^1219^ -->          the line of the object that `block` comes after. That with `<hkobject` is 1
/// block
/// <!-- GOTOEND -->
/// ```
///
/// The lines are those of the templates (`.nemx`) of that Nemesis: as [`nemesis_object`] has them, but an empty array
/// is closed on a line of its own, and the newline in a string is one (the troll has an event with it).
///
/// # Errors
/// The object has no such array.
pub fn nemx_append(object: &str, field: &str, block: &str) -> Result<String, String> {
    let before = &object[..end_of_array(object, field)?];
    let more_lines = ["numelements=\"0\"></hkparam>", "&#10;"].map(|text| before.matches(text).count());
    let line = more_lines.into_iter().fold(before.lines().count(), usize::saturating_add);
    let opening = object.lines().next().unwrap_or_default();
    Ok(format!("{opening}\n<!-- GOTO ^{line}^ -->\n{block}<!-- GOTOEND -->\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OBJECT: &str = xml_lines! {
        2 r##"<hkobject name="#0340" class="hkbStateMachine" signature="0x816c1dcb">"##,
          3 "<!-- memSizeAndFlags SERIALIZE_IGNORED -->",
          3 r#"<hkparam name="states" numelements="3">"#,
            4 "#0001 #0002",
            4 "#0003",
          3 "</hkparam>",
        2 "</hkobject>"
    };

    #[test]
    fn appends_after_the_structs_of_the_elements() {
        let object = xml_lines! {
            2 r##"<hkobject name="#0108" class="hkbBehaviorGraphData" signature="0x95aca5d">"##,
              3 r#"<hkparam name="eventInfos" numelements="1">"#,
                4 "<hkobject>",
                  5 r#"<hkparam name="flags">0</hkparam>"#,
                4 "</hkobject>",
              3 "</hkparam>",
            2 "</hkobject>"
        };
        let patched = nemesis_append(object, "eventInfos", "new\n").unwrap();
        assert!(
            patched.ends_with(xml_lines! {
                        4 "</hkobject>",
                0 "new",
                      3 "</hkparam>",
                    2 "</hkobject>"
            }),
            "{patched}"
        );

        let opening = object.lines().next().unwrap();
        let patched = nemx_append(object, "eventInfos", "new\n").unwrap();
        assert_eq!(patched, format!("{opening}\n<!-- GOTO ^5^ -->\nnew\n<!-- GOTOEND -->\n"));

        let after_empty = xml_lines! {
            0 "",
            3 r#"<hkparam name="wordVariables" numelements="0"></hkparam>"#,
        };
        let patched = nemx_append(&object.replacen('\n', after_empty, 1), "eventInfos", "new\n").unwrap();
        assert!(patched.contains("GOTO ^7^"), "{patched}");
    }

    #[test]
    fn as_nemesis_has_it() {
        let object = nemesis_object(OBJECT);
        assert!(!object.contains("SERIALIZE_IGNORED"));
        assert!(object.contains(xml_lines! {
            4 "#0001",
            4 "#0002",
            4 "#0003",
        }));

        let patched = nemesis_append(&object, "states", xml_lines!(4 "#mymod$0",)).unwrap();
        assert!(
            patched.contains(xml_lines! {
                  4 "#0003",
                  4 "#mymod$0",
                3 "</hkparam>"
            }),
            "{patched}"
        );
    }
}
