//! The installer: `fomod/info.xml` and `fomod/ModuleConfig.xml`, next to the parts in the output folder.
//!
//! ```text
//! step 1  the patcher that will be run      d-merge | Nemesis | New Nemesis | Pandora | FNIS   (sets the flag `patcher`)
//! step 2  the formats to test               any of the parts; what the patcher cannot read is marked:
//!         - Pandora Nemesis syntax with Nemesis: not usable (Nemesis stops at it, ERR 2004)
//!         - a format the patcher does not read: "could be usable" (installed, it shows NG in game)
//! ```
//!
//! `core` (the scripts and the plugin) is always installed. The output folder is the package: zip it with the
//! parts and `fomod`.
use std::fmt::Write as _;

use behavior_patch::{Files, hkb::xml_lines};

/// A part of the mod, as an option.
struct Part {
    folder: &'static str,
    name: &'static str,
    description: &'static str,
    /// The patchers that read it: `dmerge`, `nemesis`, `nemx` (the rewritten Nemesis), `pandora`, `fnis`.
    read_by: &'static [&'static str],
    /// Patchers that it breaks: nothing of the others is patched then.
    breaks: &'static [&'static str],
    /// Selected unless the user changes it.
    recommended: bool,
}

/// `(flag, name with the version, description)`. The versions that the tests are made for: others may differ.
const PATCHERS: [(&str, &str, &str); 5] = [
    (
        "dmerge",
        "d-merge (later than v3.0.0-beta.1)",
        "Reads FNIS lists (also of creatures), Nemesis patches, and the Pandora syntax of animation data (not that of animation sets). Does not read Pandora patches, nor the .nemx patches of the new Nemesis: those tests are NG.",
    ),
    (
        "nemesis",
        "Nemesis (v0.84-beta)",
        "Reads Nemesis patches and FNIS lists of humans. Of these, pa, MD and RD are NG: it adds no animation set for pa, and the motion of MD and RD does not reach the clips. Stops at the Pandora syntax (ERR 2004) and at RD lines with degrees (ERR 1088).",
    ),
    (
        "nemx",
        "New Nemesis (2.0, the rewrite, with fixes: see the README)",
        "Reads only its own .nemx patches, and FNIS lists of humans. The published 2.0.0 does not have the fixes: b, s, so, o, pa and km are NG with it. It stops at ch and at a sequence with MD or RD, which the part FNIS has, and patches nothing then.",
    ),
    (
        "pandora",
        "Pandora (preview-8b682c9)",
        "Reads FNIS lists (not their MD and RD lines: the actors play, but do not move or turn), Nemesis patches, their Pandora syntax, and Pandora patches. Both parts, Nemesis and Pandora Nemesis syntax, can be installed, but pa and km are NG in one of them then. That is a bug of Pandora: if several Nemesis patches add animation sets to a project ($header$.txt), it keeps only those of the last one.",
    ),
    ("fnis", "FNIS (Behavior SE 7.6)", "Reads FNIS lists only."),
];

const PARTS: [Part; 12] = [
    Part {
        folder: "fnis",
        name: "FNIS",
        description: "FNIS lists of all kinds (b, s, so, o, ofa, fu, fuo, pa, km, AnimVar, the MD and RD lines, and alternate animations) for humans; b, s, MD and RD for creatures. Most animations raise the right arm, or the head. With d-merge, the alternate animations need Open Animation Replacer and Dyn FNIS AA Functions.",
        read_by: &["dmerge", "nemesis", "nemx", "pandora", "fnis"],
        breaks: &[],
        recommended: true,
    },
    Part {
        folder: "fnis_ch",
        name: "FNIS chair (ch)",
        description: "An FNIS list with ch: animations of an actor who sits on a chair of the game, eats and moves its arms. The new Nemesis without fixes stops at it, and patches nothing then.",
        read_by: &["dmerge", "nemesis", "nemx", "pandora", "fnis"],
        breaks: &[],
        recommended: true,
    },
    Part {
        folder: "fnis_options",
        name: "FNIS options",
        description: "An FNIS list with options that few mods use: fu with -AV (a variable that is on while the actor sits), -h (the head follows you) and -st (the object stays), fu whose MD lifts the actor, and pa with an object for each actor (/2). Not tried with Nemesis v0.84. Pandora ignores -AV and the MD lines.",
        read_by: &["dmerge", "nemx", "pandora", "fnis"],
        breaks: &[],
        recommended: true,
    },
    Part {
        folder: "fnis_rd_z",
        name: "FNIS RD in degrees",
        description: "An FNIS list whose RD lines have one number, the angle in degrees, where those of the part FNIS have a quaternion. The actor must turn in the same way. Nemesis stops at it with ERR 1088, and patches nothing then.",
        read_by: &["dmerge", "nemx", "fnis"],
        breaks: &["nemesis"],
        recommended: true,
    },
    Part {
        folder: "nemesis",
        name: "Nemesis",
        description: "A Nemesis patch (code ptsfn): the left arm goes up, and the animation data moves the actor forward and back. Also pa and km of two humans, and of a human and a draugr.",
        read_by: &["dmerge", "nemesis", "pandora"],
        breaks: &[],
        recommended: true,
    },
    Part {
        folder: "nemx",
        name: "New Nemesis (.nemx)",
        description: "A patch of the rewritten Nemesis (nemesis_engine/mods, code ptsfr), where each behavior is one file at its path, so that creatures get animations of their own too: the right arm forward, and the actor moves forward and back. Also pa and km of two humans, and of a human and a draugr. Only the new Nemesis reads it.",
        read_by: &["nemx"],
        breaks: &[],
        recommended: true,
    },
    Part {
        folder: "pandora",
        name: "Pandora patch",
        description: "A patch of Pandora's own format (Pandora_Engine, code ptsfp): both arms go up. Only Pandora reads it.",
        read_by: &["pandora"],
        breaks: &[],
        recommended: true,
    },
    Part {
        folder: "pns",
        name: "Pandora Nemesis syntax",
        description: "A Nemesis patch (code ptsfs) whose animation data is in the syntax of Pandora: both arms forward, and the actor moves forward and back. Also pa and km of two humans, and of a human and a draugr. Nemesis stops at it with ERR 2004, and patches nothing then.",
        read_by: &["dmerge", "pandora"],
        breaks: &["nemesis"],
        recommended: true,
    },
    Part {
        folder: "nemesis_ext",
        name: "Nemesis Ext",
        description: "A Nemesis patch in Nemesis_EngineExt (code ptsfe), where each file has its whole path, so that creatures get animations of their own too: the left arm forward, and the actor moves forward and back. Only d-merge reads it.",
        read_by: &["dmerge"],
        breaks: &[],
        recommended: true,
    },
    Part {
        folder: "creature_paired",
        name: "Creature pa and km (new)",
        description: "pa and km by a human, with a creature as the second actor (troll, draugr, falmer, giant, spriggan, bear, wolf, sabre cat, hagraven, frostbite spider, dwarven centurion, gargoyle, chaurus hunter, riekling, boar, ash hopper, lurker, ballista): lines in the FNIS lists of the human and of the creatures. Only a d-merge with this feature reads those of the creatures; FNIS has no such lines.",
        read_by: &["dmerge"],
        breaks: &["fnis"],
        recommended: true,
    },
    Part {
        folder: "broken",
        name: "Broken on purpose",
        description: "Cases that must fail: X1, an animation that is not registered (does the done event come anyway?), and X2, a state without a transition to it.",
        read_by: &["dmerge", "nemesis", "pandora"],
        breaks: &[],
        recommended: false,
    },
    Part {
        folder: "broken_file",
        name: "Broken: missing animation file",
        description: "An FNIS list with an animation that is not there. A patcher may stop at it (d-merge does), so install it only to see the message of the patcher.",
        read_by: &["dmerge", "nemesis", "pandora", "fnis"],
        breaks: &[],
        recommended: false,
    },
];

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// `info.xml` and `ModuleConfig.xml`, of the folder `fomod`.
#[must_use]
pub fn files() -> Files {
    let mut files = Files::new();
    let info = format!(
        xml_lines! {
            0 r#"<?xml version="1.0" encoding="utf-8"?>"#,
            0 "<fomod>",
              1 "<Name>Patching Tool Test Status</Name>",
              1 "<Author>Patching Tool Test Status</Author>",
              1 "<Version>{}</Version>",
              1 "<Description>Tests of behavior patchers (FNIS, Nemesis, Pandora, d-merge) in the game: coc PTSFTestCell, and look: the actors play by themselves.</Description>",
            0 "</fomod>",
        },
        env!("CARGO_PKG_VERSION")
    );
    files.insert("info.xml".to_owned(), info.into_bytes());
    files.insert("ModuleConfig.xml".to_owned(), module_config().into_bytes());
    files
}

fn module_config() -> String {
    let mut out = String::from(xml_lines! {
        0 r#"<?xml version="1.0" encoding="utf-8"?>"#,
        0 r#"<config xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="http://qconsulting.ca/fo3/ModConfig5.0.xsd">"#,
          1 "<moduleName>Patching Tool Test Status</moduleName>",
          1 "<requiredInstallFiles>",
            2 r#"<folder source="core" destination="" />"#,
          1 "</requiredInstallFiles>",
          1 r#"<installSteps order="Explicit">"#,
            2 r#"<installStep name="Patcher">"#,
              3 r#"<optionalFileGroups order="Explicit">"#,
                4 r#"<group name="The patcher you will run" type="SelectExactlyOne">"#,
                  5 r#"<plugins order="Explicit">"#,
    });
    // None is recommended: the mod tests all of them alike. Only what the chosen one reads is, in the next step.
    for (flag, name, description) in &PATCHERS {
        let _ = write!(
            out,
            xml_lines! {
                6 r#"<plugin name="{name}">"#,
                  7 "<description>{}</description>",
                  7 "<conditionFlags>",
                    8 r#"<flag name="patcher">{flag}</flag>"#,
                  7 "</conditionFlags>",
                  7 "<typeDescriptor>",
                    8 r#"<type name="Optional" />"#,
                  7 "</typeDescriptor>",
                6 "</plugin>",
            },
            escape(description),
            name = name,
            flag = flag
        );
    }
    out.push_str(xml_lines! {
              5 "</plugins>",
            4 "</group>",
          3 "</optionalFileGroups>",
        2 "</installStep>",
        2 r#"<installStep name="Formats">"#,
          3 r#"<optionalFileGroups order="Explicit">"#,
            4 r#"<group name="Formats to test" type="SelectAny">"#,
              5 r#"<plugins order="Explicit">"#,
    });
    for part in &PARTS {
        let _ = write!(
            out,
            xml_lines! {
                6 r#"<plugin name="{}">"#,
                  7 "<description>{}</description>",
                  7 "<files>",
                    8 r#"<folder source="{}" destination="" />"#,
                  7 "</files>",
                  raw "{}",
                6 "</plugin>",
            },
            escape(part.name),
            escape(part.description),
            part.folder,
            type_descriptor(part)
        );
    }
    out.push_str(xml_lines! {
                  5 "</plugins>",
                4 "</group>",
              3 "</optionalFileGroups>",
            2 "</installStep>",
          1 "</installSteps>",
        0 "</config>",
    });
    out
}

/// By the patcher of step 1: not usable if it breaks the patcher, "could be usable" if it is not read.
fn type_descriptor(part: &Part) -> String {
    let default = if part.recommended { "Recommended" } else { "Optional" };
    let mut patterns = String::new();
    for (flag, _, _) in PATCHERS {
        let kind = match (part.breaks.contains(&flag), part.read_by.contains(&flag)) {
            (true, _) => "NotUsable",
            (false, false) => "CouldBeUsable",
            (false, true) => continue,
        };
        let _ = write!(
            patterns,
            xml_lines! {
                10 "<pattern>",
                  11 r#"<dependencies operator="And">"#,
                    12 r#"<flagDependency flag="patcher" value="{flag}" />"#,
                  11 "</dependencies>",
                  11 r#"<type name="{kind}" />"#,
                10 "</pattern>",
            },
            flag = flag,
            kind = kind
        );
    }
    format!(
        xml_lines! {
            7 "<typeDescriptor>",
              8 "<dependencyType>",
                9 r#"<defaultType name="{default}" />"#,
                9 "<patterns>",
                  raw "{patterns}",
                9 "</patterns>",
              8 "</dependencyType>",
            7 "</typeDescriptor>",
        },
        default = default,
        patterns = patterns
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts that are there for every patcher must not stop any of them: else nothing at all can be tested.
    #[test]
    fn the_parts_for_all_patchers_break_none() {
        for part in PARTS.iter().filter(|part| part.recommended && part.breaks.is_empty()) {
            assert!(!matches!(part.folder, "pns" | "fnis_rd_z" | "creature_paired"), "{}", part.folder);
        }
        let config = module_config();
        for name in ["Pandora Nemesis syntax", "FNIS RD in degrees", "Creature pa and km (new)"] {
            let part = config.split(&format!("<plugin name=\"{name}\">")).nth(1).unwrap();
            let part = part.split("</plugin>").next().unwrap();
            assert!(part.contains("NotUsable"), "{name}");
        }
    }

    #[test]
    fn no_patcher_is_recommended() {
        let config = module_config();
        let patchers = config.split("<installStep name=\"Patcher\">").nth(1).unwrap();
        let patchers = patchers.split("</installStep>").next().unwrap();

        assert_eq!(patchers.matches("<type name=\"Optional\" />").count(), PATCHERS.len());
        assert!(!patchers.contains("Recommended"));
    }

    #[test]
    fn pandora_nemesis_syntax_is_not_usable_with_nemesis() {
        let config = module_config();
        let pns = config.split("<plugin name=\"Pandora Nemesis syntax\">").nth(1).unwrap();
        let pns = pns.split("</plugin>").next().unwrap();
        assert!(pns.contains(xml_lines! {
            0 r#"value="nemesis" />"#,
                      11 "</dependencies>",
                      11 r#"<type name="NotUsable" />"#
        }));
        assert!(pns.contains("source=\"pns\""));
    }
}
