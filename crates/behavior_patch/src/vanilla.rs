//! Behaviors of the game, read from the files of the user: nothing of them is in this repository.
//!
//! Nemesis patches are whole objects of a behavior, with the lines of a mod between markers. So the objects
//! that a patch changes are copied from the behavior of the game when the mod is made.
//!
//! ```text
//! <vanilla dir>/meshes/actors/character/behaviors/0_master.hkx
//!   -> XML with the object IDs of hkxcmd (`#0340`), which Nemesis and Pandora use
//! ```
use std::path::Path;

/// One behavior file as XML.
#[derive(Debug)]
pub struct Behavior {
    xml: String,
}

impl Behavior {
    /// # Errors
    /// The file cannot be read, or is no hkx file.
    pub fn read(path: &Path) -> Result<Self, String> {
        let error = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
        let bytes = std::fs::read(path).map_err(|e| error(&e))?;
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
        const CLOSE: &str = "\n\t\t</hkobject>";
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

/// `object` with `lines` added at the end of the array `field`, between the markers of a Nemesis mod.
///
/// # Errors
/// The object has no such array.
pub fn nemesis_append(object: &str, field: &str, code: &str, lines: &str) -> Result<String, String> {
    let open = format!("<hkparam name=\"{field}\" numelements=");
    let start = object.find(&open).ok_or_else(|| format!("no array `{field}`"))?;
    // The closing tag is on its own line after the elements, as deep as the opening one. The structs of
    // the elements have their own, deeper ones.
    let close = format!("\n{}</hkparam>", &object[start_of_line(object, start)..start]);
    let found = object[start..].find(&close).ok_or_else(|| format!("`{field}` is not closed"))?;
    // After the newline.
    let (before, after) = object.split_at(start.saturating_add(found).saturating_add(1));
    let mut out = String::with_capacity(object.len().saturating_add(lines.len()).saturating_add(64));
    out.push_str(before);
    out.push_str("<!-- MOD_CODE ~");
    out.push_str(code);
    out.push_str("~ OPEN -->\n");
    out.push_str(lines);
    if !lines.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("<!-- CLOSE -->\n");
    out.push_str(after);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OBJECT: &str = "\t\t<hkobject name=\"#0340\" class=\"hkbStateMachine\" signature=\"0x816c1dcb\">
\t\t\t<!-- memSizeAndFlags SERIALIZE_IGNORED -->
\t\t\t<hkparam name=\"states\" numelements=\"3\">
\t\t\t\t#0001 #0002
\t\t\t\t#0003
\t\t\t</hkparam>
\t\t</hkobject>";

    #[test]
    fn appends_after_the_structs_of_the_elements() {
        let object = "\t\t<hkobject name=\"#0108\" class=\"hkbBehaviorGraphData\" signature=\"0x95aca5d\">
\t\t\t<hkparam name=\"eventInfos\" numelements=\"1\">
\t\t\t\t<hkobject>
\t\t\t\t\t<hkparam name=\"flags\">0</hkparam>
\t\t\t\t</hkobject>
\t\t\t</hkparam>
\t\t</hkobject>";
        let patched = nemesis_append(object, "eventInfos", "mymod", "new\n").unwrap();
        let expected = "\t\t\t\t</hkobject>\n<!-- MOD_CODE ~mymod~ OPEN -->\nnew\n<!-- CLOSE -->\n\t\t\t</hkparam>\n\t\t</hkobject>";
        assert!(patched.ends_with(expected), "{patched}");
    }

    #[test]
    fn as_nemesis_has_it() {
        let object = nemesis_object(OBJECT);
        assert!(!object.contains("SERIALIZE_IGNORED"));
        assert!(object.contains("\t\t\t\t#0001\n\t\t\t\t#0002\n\t\t\t\t#0003\n"));

        let patched = nemesis_append(&object, "states", "mymod", "\t\t\t\t#mymod$0").unwrap();
        let expected =
            "\t\t\t\t#0003\n<!-- MOD_CODE ~mymod~ OPEN -->\n\t\t\t\t#mymod$0\n<!-- CLOSE -->\n\t\t\t</hkparam>";
        assert!(patched.contains(expected), "{patched}");
    }
}
