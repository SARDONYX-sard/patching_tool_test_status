//! Graph tables share one ordering for names, initial values and types.

use std::{borrow::Cow, fmt::Write as _};

use super::{Entry, Value, What, hkb, xml_lines};

/// The variables that each FNIS behavior has first. Then those of `AnimVar`.
const FIXED_VARIABLES: [(&str, Value); 2] = [("bAnimationDriven", Value::Bool(false)), ("IsFNIS", Value::Int32(0))];

pub(super) fn write_tables(out: &mut String, events: &[Cow<'_, str>], entries: &[Entry]) {
    let own_variables = entries.iter().filter_map(|entry| match &entry.what {
        What::Variable { name, value } => Some((name.as_str(), *value)),
        _ => None,
    });
    let variables: Vec<(&str, Value)> = FIXED_VARIABLES.into_iter().chain(own_variables).collect();

    write_strings(out, events, &variables);
    write_values(out, &variables);
    write_graph_data(out, events.len(), &variables);
}

fn write_strings(out: &mut String, events: &[Cow<'_, str>], variables: &[(&str, Value)]) {
    let names: Vec<&str> = variables.iter().map(|(name, _)| *name).collect();

    let _ = write!(
        out,
        xml_lines! {
            2 r##"<hkobject name="#0052" class="hkbBehaviorGraphStringData" signature="0xc713064e">"##,
              3 r#"<hkparam name="eventNames" numelements="{}">"#,
                raw "{}",
              3 "</hkparam>",
              3 r#"<hkparam name="attributeNames" numelements="1">"#,
                4 "<hkcstring>AttrWM</hkcstring>",
              3 "</hkparam>",
              3 r#"<hkparam name="variableNames" numelements="{}">"#,
                raw "{}",
              3 "</hkparam>",
              3 r#"<hkparam name="characterPropertyNames" numelements="0"></hkparam>"#,
            2 "</hkobject>",
        },
        events.len(),
        hkb::strings(events, 4),
        names.len(),
        hkb::strings(&names, 4)
    );
}

fn write_values(out: &mut String, variables: &[(&str, Value)]) {
    let _ = write!(
        out,
        xml_lines! {
            2 r##"<hkobject name="#0053" class="hkbVariableValueSet" signature="0x27812d8d">"##,
              3 r#"<hkparam name="wordVariableValues" numelements="{}">"#,
        },
        variables.len(),
    );

    for (_, value) in variables {
        let _ = write!(
            out,
            xml_lines! {
                4 "<hkobject>",
                  5 r#"<hkparam name="value">{}</hkparam>"#,
                4 "</hkobject>",
            },
            value.word()
        );
    }

    out.push_str(xml_lines! {
          3 "</hkparam>",
          3 r#"<hkparam name="quadVariableValues" numelements="0"></hkparam>"#,
          3 r#"<hkparam name="variantVariableValues" numelements="0"></hkparam>"#,
        2 "</hkobject>",
    });
}

fn write_graph_data(out: &mut String, event_count: usize, variables: &[(&str, Value)]) {
    let _ = write!(
        out,
        xml_lines! {
            0 "",
            2 r##"<hkobject name="#0054" class="hkbBehaviorGraphData" signature="0x95aca5d">"##,
              3 r#"<hkparam name="attributeDefaults" numelements="1">"#,
                4 "0.000000",
              3 "</hkparam>",
              3 r#"<hkparam name="variableInfos" numelements="{}">"#,
        },
        variables.len(),
    );

    for (_, value) in variables {
        let _ = write!(
            out,
            xml_lines! {
                4 "<hkobject>",
                  5 r#"<hkparam name="role">"#,
                    6 "<hkobject>",
                      7 r#"<hkparam name="role">ROLE_DEFAULT</hkparam>"#,
                      7 r#"<hkparam name="flags">0</hkparam>"#,
                    6 "</hkobject>",
                  5 "</hkparam>",
                  5 r#"<hkparam name="type">VARIABLE_TYPE_{}</hkparam>"#,
                4 "</hkobject>",
            },
            value.type_name()
        );
    }

    let _ = write!(
        out,
        xml_lines! {
              3 "</hkparam>",
              3 r#"<hkparam name="characterPropertyInfos" numelements="0"></hkparam>"#,
              3 r#"<hkparam name="eventInfos" numelements="{event_count}">"#,
                raw "{}",
              3 "</hkparam>",
              3 r#"<hkparam name="wordMinVariableValues" numelements="0"></hkparam>"#,
              3 r#"<hkparam name="wordMaxVariableValues" numelements="0"></hkparam>"#,
              3 r#"<hkparam name="variableInitialValues">#0053</hkparam>"#,
              3 r#"<hkparam name="stringData">#0052</hkparam>"#,
            2 "</hkobject>",
        },
        hkb::event_infos(event_count, 4),
        event_count = event_count
    );
}

pub(super) fn graph_and_root() -> &'static str {
    xml_lines! {
        2 r##"<hkobject name="#0055" class="hkbBehaviorGraph" signature="0xb1218f86">"##,
          3 r#"<hkparam name="variableBindingSet">null</hkparam>"#,
          3 r#"<hkparam name="userData">0</hkparam>"#,
          3 r#"<hkparam name="name">FNISBehavior.hkb</hkparam>"#,
          3 r#"<hkparam name="variableMode">VARIABLE_MODE_DISCARD_WHEN_INACTIVE</hkparam>"#,
          3 r#"<hkparam name="rootGenerator">#0056</hkparam>"#,
          3 r#"<hkparam name="data">#0054</hkparam>"#,
        2 "</hkobject>",
        0 "",
        2 r##"<hkobject name="#0051" class="hkRootLevelContainer" signature="0x2772c11e">"##,
          3 r#"<hkparam name="namedVariants" numelements="1">"#,
            4 "<hkobject>",
              5 r#"<hkparam name="name">hkbBehaviorGraph</hkparam>"#,
              5 r#"<hkparam name="className">hkbBehaviorGraph</hkparam>"#,
              5 r#"<hkparam name="variant">#0055</hkparam>"#,
            4 "</hkobject>",
          3 "</hkparam>",
        2 "</hkobject>",
    }
}
