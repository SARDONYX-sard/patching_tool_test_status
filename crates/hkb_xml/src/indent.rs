//! Literal indentation for hkxcmd and installer XML.

/// Build a string literal at compile time. Each number is the line's tab depth (0 to 12).
/// A trailing comma ends the last line with a newline. A raw fragment supplies
/// its own indentation and line endings, as when inserting a formatted list.
///
/// ```rust
/// use hkb_xml::xml_lines;
/// let xml = xml_lines!(0 "<a>", 1 "value", 0 "</a>");
/// assert_eq!(xml, "<a>\n\tvalue\n</a>");
/// ```
#[macro_export]
macro_rules! xml_lines {
    () => { "" };
    (raw $fragment:literal, $($rest:tt)*) => {
        concat!($fragment, $crate::xml_lines!($($rest)*))
    };
    ($depth:tt $line:literal, $($rest:tt)*) => {
        concat!($crate::xml_lines!(@tabs $depth), $line, "\n", $crate::xml_lines!($($rest)*))
    };
    ($depth:tt $line:literal) => {
        concat!($crate::xml_lines!(@tabs $depth), $line)
    };
    (@tabs 0) => { "" };
    (@tabs 1) => { concat!($crate::xml_lines!(@tabs 0), "\t") };
    (@tabs 2) => { concat!($crate::xml_lines!(@tabs 1), "\t") };
    (@tabs 3) => { concat!($crate::xml_lines!(@tabs 2), "\t") };
    (@tabs 4) => { concat!($crate::xml_lines!(@tabs 3), "\t") };
    (@tabs 5) => { concat!($crate::xml_lines!(@tabs 4), "\t") };
    (@tabs 6) => { concat!($crate::xml_lines!(@tabs 5), "\t") };
    (@tabs 7) => { concat!($crate::xml_lines!(@tabs 6), "\t") };
    (@tabs 8) => { concat!($crate::xml_lines!(@tabs 7), "\t") };
    (@tabs 9) => { concat!($crate::xml_lines!(@tabs 8), "\t") };
    (@tabs 10) => { concat!($crate::xml_lines!(@tabs 9), "\t") };
    (@tabs 11) => { concat!($crate::xml_lines!(@tabs 10), "\t") };
    (@tabs 12) => { concat!($crate::xml_lines!(@tabs 11), "\t") };
}

#[cfg(test)]
mod tests {
    #[test]
    fn nested_fragment_keeps_its_own_indentation_and_newline() {
        let body = xml_lines!(2 "<child/>",);
        let xml = format!(xml_lines!(1 "<root>", raw "{}", 1 "</root>"), body);
        assert_eq!(xml, format!("\t<root>\n{}<child/>\n\t</root>", "\t".repeat(2)));
    }

    #[test]
    fn deepest_installer_field_has_twelve_tabs() {
        assert_eq!(xml_lines!(12 "value",), format!("{}value\n", "\t".repeat(12)));
    }
}
