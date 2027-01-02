//! Little-endian field values and Papyrus script properties.
/// Bytes of a field, little endian.
#[derive(Default)]
pub(super) struct Bytes(pub(super) Vec<u8>);

impl Bytes {
    pub(super) fn u8(mut self, value: u8) -> Self {
        self.0.push(value);
        self
    }
    pub(super) fn u16(mut self, value: u16) -> Self {
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }
    pub(super) fn i16(mut self, value: i16) -> Self {
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }
    pub(super) fn u32(mut self, value: u32) -> Self {
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }
    pub(super) fn i32(self, value: i32) -> Self {
        self.u32(value.cast_unsigned())
    }
    pub(super) fn f32(mut self, value: f32) -> Self {
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }
    pub(super) fn zeros(mut self, count: usize) -> Self {
        self.0.extend(std::iter::repeat_n(0, count));
        self
    }
    /// A `wstring` of scripts: `u16` length, then the letters without NUL.
    pub(super) fn wstring(self, text: &str) -> Self {
        let length = u16::try_from(text.len()).unwrap_or(u16::MAX);
        let mut out = self.u16(length);
        out.0.extend_from_slice(text.as_bytes());
        out
    }
}

/// A value of a script property.
pub(super) enum Property<'a> {
    Text(&'a str),
    Texts(&'a [String]),
    Int(i32),
    Float(f32),
    Bool(bool),
    Object(u32),
    Objects(&'a [u32]),
}

/// `VMAD`: one script with its properties. (version 5, objects as form ids of format 2)
pub(super) fn vmad(script: &str, properties: &[(&str, Property<'_>)]) -> Vec<u8> {
    let mut bytes = Bytes::default().i16(5).i16(2).u16(1).wstring(script).u8(0);
    bytes = bytes.u16(u16::try_from(properties.len()).unwrap_or(u16::MAX));
    for (name, value) in properties {
        bytes = bytes.wstring(name);
        bytes = match value {
            Property::Text(text) => bytes.u8(2).u8(1).wstring(text),
            Property::Texts(texts) => {
                let mut bytes = bytes.u8(12).u8(1).u32(u32::try_from(texts.len()).unwrap_or(u32::MAX));
                for text in *texts {
                    bytes = bytes.wstring(text);
                }
                bytes
            }
            Property::Float(value) => bytes.u8(4).u8(1).f32(*value),
            Property::Bool(value) => bytes.u8(5).u8(1).u8(u8::from(*value)),
            Property::Int(value) => bytes.u8(3).u8(1).u32(value.cast_unsigned()),
            // unused, alias (none), form id
            Property::Object(id) => bytes.u8(1).u8(1).u16(0).i16(-1).u32(*id),
            Property::Objects(ids) => {
                let mut bytes = bytes.u8(11).u8(1).u32(u32::try_from(ids.len()).unwrap_or(u32::MAX));
                for &id in *ids {
                    // unused, alias (none), form id
                    bytes = bytes.u16(0).i16(-1).u32(id);
                }
                bytes
            }
        };
    }
    bytes.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_script_with_a_text_property() {
        let bytes = vmad("S", &[("P", Property::Text("ab"))]);
        // version 5, format 2, 1 script "S", status 0, 1 property "P", type 2, status 1, "ab"
        assert_eq!(bytes, [5, 0, 2, 0, 1, 0, 1, 0, b'S', 0, 1, 0, 1, 0, b'P', 2, 1, 2, 0, b'a', b'b']);
    }
}
