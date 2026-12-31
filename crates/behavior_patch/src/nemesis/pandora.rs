//! Native Pandora XML patches.

use std::fmt::Write as _;

use super::{Edits, Game, Machine, ModInfo, Syntax, Templates, by_actor, edits::Builder, stem};
use crate::{
    Addition, Files,
    hkb::{self, xml_lines},
};

/// A mod of Pandora: `Pandora_Engine/mod/<code>/info.xml` and `patches/<behavior>.xml`.
///
/// The same edits as [`super::nemesis_mod`], as `Append` of elements to the arrays, and `Insert` of the new objects.
/// Without the animation data: [`crate::Play::motion`] is not written.
///
/// # Errors
/// - An object to patch is not in the behaviors of the game.
/// - There is an [`Addition::Pair`]. The game plays it only if it is in an animation set, and those are not written
///   in this format.
pub fn pandora_mod(info: &ModInfo<'_>, additions: &[Addition], game: &Game) -> Result<Files, String> {
    for addition in additions {
        if let Addition::Pair(pair) = addition {
            return Err(format!("{}: a patch of Pandora cannot have pairs, use `nemesis_mod`", pair.event));
        }
    }

    let root = format!("Pandora_Engine/mod/{}", info.code);
    let mut files = Files::new();
    files.insert(format!("{root}/info.xml"), info_xml(info).into_bytes());

    let mut builder = Builder::new(Syntax::Pandora, info);
    for (actor, additions) in by_actor(additions) {
        let templates = game.templates(actor)?;
        let edits = builder.edits_of(actor, templates, &additions)?;

        let patch = master_patch(templates, &edits)?;
        files.insert(format!("{root}/patches/{}.xml", stem(actor.master)), patch.into_bytes());

        if !edits.animations.is_empty() {
            let patch = character_patch(templates, &edits);
            for (character, _) in &templates.characters {
                files.insert(format!("{root}/patches/{character}.xml"), patch.as_bytes().to_vec());
            }
        }
    }

    Ok(files)
}

fn info_xml(info: &ModInfo<'_>) -> String {
    let ModInfo { code, name, author, .. } = *info;
    let escape = |text: &str| text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (name, author) = (escape(name), escape(author));

    format!(
        xml_lines! {
            0 r#"<mod code="{}">"#,
              1 "<name>{}</name>",
              1 "<author>{}</author>",
              1 "<site>null</site>",
            0 "</mod>",
        },
        code, name, author
    )
}

fn character_patch(templates: &Templates, edits: &Edits) -> String {
    let body = hkb::strings(&edits.animations, 2);
    format!(
        xml_lines! {
            0 "<patch>",
              1 r#"<Append path="{}/animationNames">"#,
                raw "{}",
              1 "</Append>",
            0 "</patch>",
        },
        templates.character_data, body
    )
}

fn master_patch(templates: &Templates, edits: &Edits) -> Result<String, String> {
    let mut patch = String::from("<patch>\n");

    append_events(&mut patch, templates, edits);
    append_transitions(&mut patch, templates, &edits.machines)?;

    for Machine { name, states, .. } in &edits.machines {
        let _ = writeln!(patch, "\t<Append path=\"{name}/states\">{}</Append>", states.join(" "));
    }

    patch.push_str("\t<Insert path=\"\">\n");
    for (_, xml) in &edits.objects {
        for line in xml.lines() {
            let _ = writeln!(patch, "{}", line.strip_prefix('\t').unwrap_or(line));
        }
    }
    patch.push_str("\t</Insert>\n</patch>\n");

    Ok(patch)
}

fn append_events(patch: &mut String, templates: &Templates, edits: &Edits) {
    let _ = write!(
        patch,
        xml_lines! {
            1 r#"<Append path="{}/eventNames">"#,
              raw "{}",
            1 "</Append>",
            1 r#"<Append path="{}/eventInfos">"#,
              raw "{}",
            1 "</Append>",
        },
        templates.string_data,
        hkb::strings(&edits.events, 2),
        templates.graph_data,
        hkb::event_infos(edits.events.len(), 2)
    );
}

fn append_transitions(patch: &mut String, templates: &Templates, machines: &[Machine]) -> Result<(), String> {
    for machine in machines {
        if machine.transitions.is_empty() {
            continue;
        }

        let target = templates.wildcards(machine.name)?;
        let _ = writeln!(patch, xml_lines!(1 r#"<Append path="{}/transitions">"#), target);

        for transition in &machine.transitions {
            for line in hkb::transition(transition).lines() {
                let _ = writeln!(patch, xml_lines!(2 "{}"), line);
            }
        }

        patch.push_str(xml_lines!(1 "</Append>",));
    }

    Ok(())
}
