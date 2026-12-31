//! Stream text and binary fields into the plugin document.
use std::fmt::Write as _;

use localization::Locale;
/// XML of the crate `esp`.
pub(super) struct Xml<'a> {
    pub(super) out: String,
    pub(super) depth: usize,
    /// Of the texts for people.
    pub(super) locale: &'a Locale,
}

impl Xml<'_> {
    pub(super) fn line(&mut self, text: impl std::fmt::Display) {
        let _ = writeln!(self.out, "{:indent$}{text}", "", indent = self.depth.saturating_mul(2));
    }
    pub(super) fn open_group(&mut self, kind: u32, label: &str) {
        self.line(format_args!("<group type=\"{kind}\" label=\"{label}\">"));
        self.depth = self.depth.saturating_add(1);
    }
    pub(super) fn open_record(&mut self, kind: &str, id: u32, flags: u32) {
        self.line(format_args!("<record type=\"{kind}\" id=\"{id:08x}\" flags=\"{flags:08x}\" version=\"44\">"));
        self.depth = self.depth.saturating_add(1);
    }
    pub(super) fn close(&mut self, tag: &str) {
        self.depth = self.depth.saturating_sub(1);
        self.line(format_args!("</{tag}>"));
    }
    pub(super) fn data(&mut self, kind: &str, bytes: &[u8]) {
        self.start_field("data", kind);
        for (i, byte) in bytes.iter().enumerate() {
            if i > 0 && i % 4 == 0 {
                self.out.push(' ');
            }
            let _ = write!(self.out, "{byte:02x}");
        }
        self.out.push_str("</data>\n");
    }

    pub(super) fn text(&mut self, kind: &str, text: &str) {
        self.start_field("text", kind);
        for ch in text.chars() {
            match ch {
                '&' => self.out.push_str("&amp;"),
                '<' => self.out.push_str("&lt;"),
                '>' => self.out.push_str("&gt;"),
                _ => self.out.push(ch),
            }
        }
        self.out.push_str("</text>\n");
    }

    fn start_field(&mut self, tag: &str, kind: &str) {
        let _ = write!(self.out, r#"{:indent$}<{tag} type="{kind}">"#, "", indent = self.depth.saturating_mul(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fields_escape_once_and_group_four_bytes() {
        let mut xml = Xml { out: String::new(), depth: 1, locale: &Locale::english() };
        xml.text("FULL", "<a&b>");
        xml.data("DATA", &[0, 1, 2, 3, 255]);
        assert_eq!(
            xml.out.lines().collect::<Vec<_>>(),
            [r#"  <text type="FULL">&lt;a&amp;b&gt;</text>"#, r#"  <data type="DATA">00010203 ff</data>"#]
        );
    }
}
