//! Writes single objects as the XML of patches. [`hkx::write_xml`] writes only whole files.

use std::fmt::Write as _;

use hkx::{
    Object, Value,
    schema::{Class, Field, Kind, Shape},
    xml::write::element_text,
};

use super::NamedObject;

/// How the patcher wants the name of an event or variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdMacro {
    /// `$eventID[name]$`, `$variableID[name]$`
    Standard,
    /// `$@EventID[name]$`, `$@VariableID[name]$`: the rewritten Nemesis.
    Nemx,
}

/// Appends an object. `depth`: the tabs before `<hkobject`.
///
/// # Errors
/// A value does not have the type of its field.
pub fn write_object(
    out: &mut String,
    NamedObject { name, object }: &NamedObject<'_>,
    macros: IdMacro,
    depth: usize,
) -> Result<(), String> {
    let Class { name: class, signature, .. } = object.class;

    indent(out, depth);
    let _ = writeln!(out, r#"<hkobject name="{name}" class="{class}" signature="{signature:#x}">"#);
    write_fields(out, object.class, &object.fields, macros, depth.saturating_add(1))?;
    indent(out, depth);
    out.push_str("</hkobject>\n");
    Ok(())
}

/// Appends an element of an array of structs: an object without a name.
///
/// # Errors
/// A value does not have the type of its field.
pub fn write_element(out: &mut String, object: &Object<'_>, macros: IdMacro, depth: usize) -> Result<(), String> {
    write_struct(out, object.class, &object.fields, macros, depth)
}

fn write_struct(
    out: &mut String,
    class: &Class,
    values: &[Value<'_>],
    macros: IdMacro,
    depth: usize,
) -> Result<(), String> {
    indent(out, depth);
    out.push_str("<hkobject>\n");
    write_fields(out, class, values, macros, depth.saturating_add(1))?;
    indent(out, depth);
    out.push_str("</hkobject>\n");
    Ok(())
}

fn write_fields(
    out: &mut String,
    class: &Class,
    values: &[Value<'_>],
    macros: IdMacro,
    depth: usize,
) -> Result<(), String> {
    for (field, value) in class.fields.iter().zip(values).filter(|(field, _)| !field.ignored) {
        indent(out, depth);
        let _ = write!(out, r#"<hkparam name="{}""#, field.name);

        write_value(out, field, value, macros, depth)
            .map_err(|error| format!("{}.{}: {error}", class.name, field.name))?;

        out.push_str("</hkparam>\n");
    }
    Ok(())
}

/// From the end of the opening tag to the closing one.
fn write_value(
    out: &mut String,
    field: &Field,
    value: &Value<'_>,
    macros: IdMacro,
    depth: usize,
) -> Result<(), String> {
    let inner = depth.saturating_add(1);

    if field.shape == Shape::One {
        out.push('>');
        if field.kind != Kind::Struct {
            return write_single(out, field, value, macros);
        }
        out.push('\n');
        write_item(out, field, value, macros, inner)?;
        indent(out, depth);
        return Ok(());
    }

    let Value::Array(elements) = value else { return Err("is no array of values".into()) };
    let _ = write!(out, r#" numelements="{}">"#, elements.len());
    if elements.is_empty() {
        return Ok(());
    }

    out.push('\n');
    for element in elements {
        write_item(out, field, element, macros, inner)?;
    }
    indent(out, depth);
    Ok(())
}

/// On lines of its own. Nemesis has one pointer in each.
fn write_item(out: &mut String, field: &Field, value: &Value<'_>, macros: IdMacro, depth: usize) -> Result<(), String> {
    if let (Some(class), Value::Struct(values)) = (field.class, value) {
        return write_struct(out, class, values, macros, depth);
    }

    let (open, close) = if field.kind == Kind::String { ("<hkcstring>", "</hkcstring>") } else { ("", "") };
    indent(out, depth);
    out.push_str(open);
    write_single(out, field, value, macros)?;
    out.push_str(close);
    out.push('\n');
    Ok(())
}

fn write_single(out: &mut String, field: &Field, value: &Value<'_>, macros: IdMacro) -> Result<(), String> {
    match (macros, value) {
        (IdMacro::Nemx, Value::EventId(name)) => {
            let _ = write!(out, "$@EventID[{name}]$");
        }
        (IdMacro::Nemx, Value::VariableId(name)) => {
            let _ = write!(out, "$@VariableID[{name}]$");
        }
        // An `ObjId` has no name without its document.
        (_, Value::Pointer(Some(_))) => return Err("the target has no name".into()),
        _ => out.push_str(&element_text(field, value).ok_or("the value has the wrong type")?),
    }
    Ok(())
}

fn indent(out: &mut String, depth: usize) {
    out.extend(std::iter::repeat_n('\t', depth));
}
