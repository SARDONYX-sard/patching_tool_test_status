use std::fmt::Write as _;

use super::{close, open, param};

/// The variable that lets the motion of an animation (`animationdatasinglefile.txt`) move and turn the actor.
/// Without it the AI and the player's keys do, and the motion is not used.
pub const ANIMATION_DRIVEN: &str = "bAnimationDriven";

/// The XML and its object ID travel together, including when written to separate patch files.
#[derive(Debug)]
pub struct NamedObject {
    pub name: String,
    pub xml: String,
}

/// A state uses the outer generator. Its modifier points at the variable binding set.
#[derive(Debug)]
pub struct AnimationDriven {
    pub generator: NamedObject,
    pub modifier: NamedObject,
    pub bindings: NamedObject,
}

/// Wrap a clip or state machine so its active state drives a variable.
/// Allocate IDs in serialization order using the caller's naming convention.
#[must_use]
pub fn animation_driven(
    mut next_name: impl FnMut() -> String,
    event: &str,
    child: &str,
    variable: &str,
) -> AnimationDriven {
    let generator = next_name();
    let modifier = next_name();
    let bindings = next_name();
    AnimationDriven {
        generator: NamedObject { xml: modifier_generator(&generator, event, &modifier, child), name: generator },
        modifier: NamedObject { xml: active_modifier(&modifier, event, &bindings), name: modifier },
        bindings: NamedObject { xml: variable_bindings(&bindings, &[("bIsActive0", variable)]), name: bindings },
    }
}

fn modifier_generator(name: &str, event: &str, modifier: &str, child: &str) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbModifierGenerator", "0x1f81fae6");
    param(&mut out, "variableBindingSet", "null");
    param(&mut out, "userData", 1);
    param(&mut out, "name", format_args!("{event}_MG"));
    param(&mut out, "modifier", modifier);
    param(&mut out, "generator", child);
    close(&mut out);
    out
}

fn active_modifier(name: &str, event: &str, bindings: &str) -> String {
    let mut out = String::new();
    open(&mut out, name, "BSIsActiveModifier", "0xb0fde45a");
    param(&mut out, "variableBindingSet", bindings);
    param(&mut out, "userData", 2);
    param(&mut out, "name", format_args!("{event}_IsActive"));
    param(&mut out, "enable", "true");
    for index in 0..5 {
        param(&mut out, format_args!("bIsActive{index}"), "false");
        param(&mut out, format_args!("bInvertActive{index}"), "false");
    }
    close(&mut out);
    out
}

/// Fields of an object that a variable has the value of, or gets it from: `(field, index of the variable)`.
#[must_use]
pub fn variable_bindings(name: &str, bindings: &[(&str, &str)]) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbVariableBindingSet", "0x338ad4ff");
    let _ = writeln!(out, xml_lines!(3 r#"<hkparam name="bindings" numelements="{}">"#), bindings.len());
    for (field, variable) in bindings {
        let _ = write!(
            out,
            xml_lines! {
                4 "<hkobject>",
                  5 r#"<hkparam name="memberPath">{field}</hkparam>"#,
                  5 r#"<hkparam name="variableIndex">{variable}</hkparam>"#,
                  5 r#"<hkparam name="bitIndex">-1</hkparam>"#,
                  5 r#"<hkparam name="bindingType">BINDING_TYPE_VARIABLE</hkparam>"#,
                4 "</hkobject>",
            },
            field = field,
            variable = variable
        );
    }
    out.push_str(xml_lines!(3 "</hkparam>",));
    param(&mut out, "indexOfBindingToEnable", -1);
    close(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapper_links_the_child_modifier_and_variable() {
        let mut names = 1..;
        let driven = animation_driven(|| format!("#{}", names.next().unwrap()), "Wave", "#clip", "42");
        assert_eq!(driven.generator.name, "#1");
        assert!(driven.generator.xml.contains(r#"name="generator">#clip<"#));
        assert!(driven.generator.xml.contains(&format!(r#"name="modifier">{}<"#, driven.modifier.name)));
        assert!(driven.modifier.xml.contains(&format!(r#"name="variableBindingSet">{}<"#, driven.bindings.name)));
        assert!(driven.bindings.xml.contains(r#"name="variableIndex">42<"#));
    }
}
