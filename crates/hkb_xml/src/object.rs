//! Sets the fields of objects by name, as the types of the class table.

use std::borrow::Cow;

use hkx::{
    Object, Value, parse_names,
    schema::{Class, Field, HK2010, Kind, Shape},
    xml::values::{Limits, integer},
};

/// Borrowed from what the caller adds, or a name that was made.
pub type Text<'a> = Cow<'a, str>;

/// An object and the name that others point to it with, e.g. `#0100` or `#mymod$0`.
///
/// Its pointers are names too ([`Value::Named`]): in a patch they may be objects of the game.
#[derive(Debug, Clone)]
pub struct NamedObject<'a> {
    pub name: Text<'a>,
    pub object: Object<'a>,
}

impl<'a> NamedObject<'a> {
    #[must_use]
    pub fn new(name: impl Into<Text<'a>>, object: Object<'a>) -> Self {
        Self { name: name.into(), object }
    }
}

/// An event or a variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Id<'a> {
    /// Its position in a whole behavior.
    Index(i32),
    /// The patcher finds the position in the merged behavior. Without the macro: `MyWave`, not `$eventID[MyWave]$`.
    Name(Text<'a>),
}

impl<'a> Id<'a> {
    #[must_use]
    pub fn name(name: impl Into<Text<'a>>) -> Self {
        Self::Name(name.into())
    }
}

/// Makes an object. The fields that are not set are zero, null or empty.
///
/// # Errors
/// Each method fails if the class has no such field, or one of another type.
#[derive(Debug)]
pub struct ObjectBuilder<'a>(Object<'a>);

impl<'a> ObjectBuilder<'a> {
    pub fn new(class: &str) -> Result<Self, String> {
        let class = HK2010.find(class).ok_or_else(|| format!("no class `{class}`"))?;
        Ok(Self(Object::new(class)))
    }

    #[must_use]
    pub fn build(self) -> Object<'a> {
        self.0
    }

    pub fn bool(self, name: &str, value: bool) -> Result<Self, String> {
        self.set(name, Kind::Bool, Shape::One, Value::Bool(value))
    }

    pub fn real(self, name: &str, value: f32) -> Result<Self, String> {
        self.set(name, Kind::F32, Shape::One, Value::F32(value))
    }

    pub fn reals(self, name: &str, values: &[f32]) -> Result<Self, String> {
        self.set(name, Kind::F32, Shape::Array, Value::Array(values.iter().copied().map(Value::F32).collect()))
    }

    /// As the integer type of the field.
    pub fn int(self, name: &str, value: i32) -> Result<Self, String> {
        let field = self.field(name)?;
        let value = integer(field.kind, i128::from(value), Limits::Exact)
            .ok_or_else(|| self.error(name, &format!("{value} does not fit in {}", field.kind)))?;
        self.set(name, field.kind, Shape::One, value)
    }

    /// An item of an enum, or flags: `FLAG_A|FLAG_B`.
    pub fn names(self, name: &str, items: &str) -> Result<Self, String> {
        let field = self.field(name)?;
        let names = field.names.ok_or_else(|| self.error(name, "is no enum"))?;
        let value = parse_names(field.kind, names, items).map_err(|error| self.error(name, &error))?;
        self.set(name, field.kind, Shape::One, value)
    }

    pub fn text(self, name: &str, value: impl Into<Text<'a>>) -> Result<Self, String> {
        self.set(name, Kind::String, Shape::One, string(value))
    }

    pub fn texts<T: Into<Text<'a>>>(self, name: &str, values: impl IntoIterator<Item = T>) -> Result<Self, String> {
        self.set(name, Kind::String, Shape::Array, Value::Array(values.into_iter().map(string).collect()))
    }

    /// `None`: null.
    pub fn pointer(self, name: &str, target: Option<Text<'a>>) -> Result<Self, String> {
        self.set(name, Kind::Pointer, Shape::One, target.map_or(Value::Pointer(None), Value::Named))
    }

    pub fn pointers(self, name: &str, targets: Vec<Text<'a>>) -> Result<Self, String> {
        let targets = targets.into_iter().map(Value::Named).collect();
        self.set(name, Kind::Pointer, Shape::Array, Value::Array(targets))
    }

    pub fn event(self, name: &str, id: Id<'a>) -> Result<Self, String> {
        self.id(name, id, Value::EventId)
    }

    pub fn variable(self, name: &str, id: Id<'a>) -> Result<Self, String> {
        self.id(name, id, Value::VariableId)
    }

    pub fn object(self, name: &str, object: Object<'a>) -> Result<Self, String> {
        self.check_class(name, object.class)?;
        self.set(name, Kind::Struct, Shape::One, Value::Struct(object.fields))
    }

    pub fn objects(self, name: &str, objects: impl IntoIterator<Item = Object<'a>>) -> Result<Self, String> {
        let element = |object: Object<'a>| {
            self.check_class(name, object.class)?;
            Ok(Value::Struct(object.fields))
        };
        let elements = objects.into_iter().map(element).collect::<Result<_, String>>()?;
        self.set(name, Kind::Struct, Shape::Array, Value::Array(elements))
    }

    fn id(self, name: &str, id: Id<'a>, macro_of: fn(Text<'a>) -> Value<'a>) -> Result<Self, String> {
        match id {
            Id::Index(index) => self.set(name, Kind::I32, Shape::One, Value::I32(index)),
            Id::Name(id) => self.set(name, Kind::I32, Shape::One, macro_of(id)),
        }
    }

    fn set(mut self, name: &str, kind: Kind, shape: Shape, value: Value<'a>) -> Result<Self, String> {
        let field = self.field(name)?;
        if (field.kind, field.shape) != (kind, shape) {
            return Err(self.error(name, &format!("is {} ({:?}), not {kind} ({shape:?})", field.kind, field.shape)));
        }
        if let Some(slot) = self.0.get_mut(name) {
            *slot = value;
        }
        Ok(self)
    }

    fn field(&self, name: &str) -> Result<&'static Field, String> {
        let found = self.0.class.field(name).map(|(_, field)| field);
        found.ok_or_else(|| self.error(name, "no such field"))
    }

    fn check_class(&self, name: &str, class: &'static Class) -> Result<(), String> {
        match self.field(name)?.class {
            Some(expected) if expected == class => Ok(()),
            _ => Err(self.error(name, &format!("cannot have a {}", class.name))),
        }
    }

    fn error(&self, field: &str, message: &str) -> String {
        format!("{}.{field}: {message}", self.0.class.name)
    }
}

fn string<'a>(value: impl Into<Text<'a>>) -> Value<'a> {
    Value::String(Some(value.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip() -> ObjectBuilder<'static> {
        ObjectBuilder::new("hkbClipGenerator").unwrap()
    }

    #[test]
    fn errors_name_the_class_and_the_field() {
        assert!(ObjectBuilder::new("hkbClip").unwrap_err().contains("hkbClip"));
        for (result, field) in [
            (clip().bool("speed", true), "speed"),
            (clip().bool("playbackSpeed", true), "playbackSpeed"),
            (clip().int("animationBindingIndex", 40_000), "animationBindingIndex"),
            (clip().names("mode", "MODE_BACKWARDS"), "mode"),
            (clip().names("startTime", "MODE_LOOPING"), "startTime"),
            (clip().pointers("triggers", Vec::new()), "triggers"),
        ] {
            let error = result.unwrap_err();
            assert!(error.starts_with(&format!("hkbClipGenerator.{field}: ")), "{error}");
        }

        let machine = ObjectBuilder::new("hkbStateMachine").unwrap();
        let error = machine.object("eventToSendWhenStateOrTransitionChanges", clip().build()).unwrap_err();
        assert!(error.contains("cannot have a hkbClipGenerator"), "{error}");
    }
}
