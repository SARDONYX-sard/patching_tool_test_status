//! Graph tables share one ordering for names, initial values and types.

use std::borrow::Cow;

use super::{Entry, NamedObject, Value, What};
use crate::hkb::ObjectBuilder;

/// The variables that each FNIS behavior has first. Then those of `AnimVar`.
const FIXED_VARIABLES: [(&str, Value); 2] = [("bAnimationDriven", Value::Bool(false)), ("IsFNIS", Value::Int32(0))];

const STRINGS: &str = "#0052";
const VALUES: &str = "#0053";
const DATA: &str = "#0054";
const GRAPH: &str = "#0055";

pub(super) fn add_tables<'a>(
    out: &mut Vec<NamedObject<'a>>,
    events: &[Cow<'a, str>],
    entries: &'a [Entry],
) -> Result<(), String> {
    let own_variables = entries.iter().filter_map(|entry| match &entry.what {
        What::Variable { name, value } => Some((name.as_str(), *value)),
        _ => None,
    });
    let variables: Vec<(&str, Value)> = FIXED_VARIABLES.into_iter().chain(own_variables).collect();

    let strings = ObjectBuilder::new("hkbBehaviorGraphStringData")?
        .texts("eventNames", events.iter().cloned())?
        .texts("attributeNames", ["AttrWM"])?
        .texts("variableNames", variables.iter().map(|(name, _)| *name))?;
    out.push(NamedObject::new(STRINGS, strings.build()));

    let word =
        |(_, value): &(&str, Value)| Ok(ObjectBuilder::new("hkbVariableValue")?.int("value", value.word())?.build());
    let words = variables.iter().map(word).collect::<Result<Vec<_>, String>>()?;
    let values = ObjectBuilder::new("hkbVariableValueSet")?.objects("wordVariableValues", words)?;
    out.push(NamedObject::new(VALUES, values.build()));

    let event_info = ObjectBuilder::new("hkbEventInfo")?.build();
    let infos = variables.iter().map(|(_, value)| variable_info(*value)).collect::<Result<Vec<_>, _>>()?;
    let data = ObjectBuilder::new("hkbBehaviorGraphData")?
        .reals("attributeDefaults", &[0.0])?
        .objects("variableInfos", infos)?
        .objects("eventInfos", std::iter::repeat_n(event_info, events.len()))?
        .pointer("variableInitialValues", Some(VALUES.into()))?
        .pointer("stringData", Some(STRINGS.into()))?;
    out.push(NamedObject::new(DATA, data.build()));

    Ok(())
}

fn variable_info(value: Value) -> Result<hkx::Object<'static>, String> {
    let role = ObjectBuilder::new("hkbRoleAttribute")?.names("role", "ROLE_DEFAULT")?.build();
    let info = ObjectBuilder::new("hkbVariableInfo")?
        .object("role", role)?
        .names("type", &format!("VARIABLE_TYPE_{}", value.type_name()))?;
    Ok(info.build())
}

pub(super) fn add_graph_and_root(out: &mut Vec<NamedObject<'_>>) -> Result<(), String> {
    let graph = ObjectBuilder::new("hkbBehaviorGraph")?
        .text("name", "FNISBehavior.hkb")?
        .names("variableMode", "VARIABLE_MODE_DISCARD_WHEN_INACTIVE")?
        .pointer("rootGenerator", Some("#0056".into()))?
        .pointer("data", Some(DATA.into()))?;
    out.push(NamedObject::new(GRAPH, graph.build()));

    let variant = ObjectBuilder::new("hkRootLevelContainerNamedVariant")?
        .text("name", "hkbBehaviorGraph")?
        .text("className", "hkbBehaviorGraph")?
        .pointer("variant", Some(GRAPH.into()))?;
    let root = ObjectBuilder::new("hkRootLevelContainer")?.objects("namedVariants", [variant.build()])?;
    out.push(NamedObject::new("#0051", root.build()));

    Ok(())
}
