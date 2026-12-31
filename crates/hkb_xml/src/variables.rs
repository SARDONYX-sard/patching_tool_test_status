use hkx::Object;

use super::{Id, NamedObject, ObjectBuilder, Text};

/// The variable that lets the motion of an animation (`animationdatasinglefile.txt`) move and turn the actor.
/// Without it the AI and the player's keys do, and the motion is not used.
pub const ANIMATION_DRIVEN: &str = "bAnimationDriven";

/// A state uses the outer generator. Its modifier points at the variable binding set.
#[derive(Debug)]
pub struct AnimationDriven<'a> {
    pub generator: NamedObject<'a>,
    pub modifier: NamedObject<'a>,
    pub bindings: NamedObject<'a>,
}

/// Wrap a clip or state machine so its active state drives a variable.
/// Allocate IDs in serialization order using the caller's naming convention.
pub fn animation_driven<'a>(
    mut next_name: impl FnMut() -> String,
    event: &str,
    child: impl Into<Text<'a>>,
    variable: Id<'a>,
) -> Result<AnimationDriven<'a>, String> {
    let generator = next_name();
    let modifier = next_name();
    let bindings = next_name();

    let outer = modifier_generator(event, modifier.clone(), child)?;
    let active = active_modifier(event, bindings.clone())?;
    let bound = variable_bindings([("bIsActive0", variable)])?;

    Ok(AnimationDriven {
        generator: NamedObject::new(generator, outer),
        modifier: NamedObject::new(modifier, active),
        bindings: NamedObject::new(bindings, bound),
    })
}

fn modifier_generator<'a>(event: &str, modifier: String, child: impl Into<Text<'a>>) -> Result<Object<'a>, String> {
    let generator = ObjectBuilder::new("hkbModifierGenerator")?
        .int("userData", 1)?
        .text("name", format!("{event}_MG"))?
        .pointer("modifier", Some(modifier.into()))?
        .pointer("generator", Some(child.into()))?;
    Ok(generator.build())
}

fn active_modifier<'a>(event: &str, bindings: String) -> Result<Object<'a>, String> {
    let modifier = ObjectBuilder::new("BSIsActiveModifier")?
        .pointer("variableBindingSet", Some(bindings.into()))?
        .int("userData", 2)?
        .text("name", format!("{event}_IsActive"))?
        .bool("enable", true)?;
    Ok(modifier.build())
}

/// Fields of an object that a variable has the value of, or gets it from: `(field, variable)`.
pub fn variable_bindings<'a>(bindings: impl IntoIterator<Item = (&'a str, Id<'a>)>) -> Result<Object<'a>, String> {
    let binding = |(field, variable)| {
        let binding = ObjectBuilder::new("hkbVariableBindingSetBinding")?
            .text("memberPath", field)?
            .variable("variableIndex", variable)?
            .int("bitIndex", -1)?
            .names("bindingType", "BINDING_TYPE_VARIABLE")?;
        Ok(binding.build())
    };
    let bindings = bindings.into_iter().map(binding).collect::<Result<Vec<_>, String>>()?;

    let set = ObjectBuilder::new("hkbVariableBindingSet")?
        .objects("bindings", bindings)?
        .int("indexOfBindingToEnable", -1)?;
    Ok(set.build())
}

#[cfg(test)]
mod tests {
    use hkx::Value;

    use super::*;

    #[test]
    fn wrapper_links_the_child_modifier_and_variable() {
        let mut names = 1..;
        let next = || format!("#{}", names.next().unwrap());
        let driven = animation_driven(next, "Wave", "#clip", Id::Index(42)).unwrap();

        let points_to = |object: &NamedObject<'_>, field: &str, name: &str| {
            assert_eq!(object.object.get(field), Some(&Value::Named(name.to_owned().into())), "{field}");
        };
        assert_eq!(driven.generator.name, "#1");
        points_to(&driven.generator, "generator", "#clip");
        points_to(&driven.generator, "modifier", &driven.modifier.name);
        points_to(&driven.modifier, "variableBindingSet", &driven.bindings.name);

        let Some(Value::Array(bindings)) = driven.bindings.object.get("bindings") else { panic!("no bindings") };
        let [Value::Struct(binding)] = bindings.as_slice() else { panic!("{bindings:?}") };
        assert!(binding.contains(&Value::I32(42)), "{binding:?}");
    }
}
