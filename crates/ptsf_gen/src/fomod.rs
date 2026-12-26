//! The installer: `fomod/info.xml` and `fomod/ModuleConfig.xml`, next to the parts in the output folder.
//!
//! ```text
//! step 1  the language of the test cell      English | one of `locales`  (which plugin)
//! step 2  the patcher that will be run      d-merge | Nemesis | New Nemesis | Pandora | FNIS   (sets the flag `patcher`)
//! step 3  the formats to test               any of the parts; what the patcher cannot read is marked:
//!         - Pandora Nemesis syntax with Nemesis: not usable (Nemesis stops at it, ERR 2004)
//!         - a format the patcher does not read: "could be usable" (installed, it shows NG in game)
//! ```
//!
//! `core` (the scripts) is always installed. The output folder is the package: zip it with the
//! parts and `fomod`.
use std::fmt::Write as _;

use behavior_patch::Files;

use crate::locale::Locale;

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
        "Reads FNIS lists (also of creatures), Nemesis patches, and the Pandora syntax of animation data (not that of animation sets).",
    ),
    (
        "nemesis",
        "Nemesis (v0.84-beta)",
        "Reads Nemesis patches and FNIS lists of humans. Of these, pa, MD and RD are NG: it adds no animation set for pa, and the motion of MD and RD does not reach the clips. Stops at the Pandora syntax (ERR 2004) and at RD lines with degrees (ERR 1088).",
    ),
    (
        "nemx",
        "New Nemesis (2.0, the rewrite)",
        "Reads only its own .nemx patches, and FNIS lists of humans. Of these, only ofa, fu and fuo can play: b, s, so and o have no state in the game's behavior, pa and km no animation set. Stops at ch, and at a sequence with MD or RD (FNIS Flyer).",
    ),
    (
        "pandora",
        "Pandora (preview-dd1fc50)",
        "Reads FNIS lists (not their MD and RD lines: the actors play, but do not move or turn), Nemesis patches, their Pandora syntax, and Pandora patches. Both parts, Nemesis and Pandora Nemesis syntax, can be installed, but pa and km are NG in one of them then. That is a bug of Pandora: if several Nemesis patches add animation sets ($header$.txt), it keeps only those of the last one.",
    ),
    ("fnis", "FNIS (Behavior SE 7.6)", "Reads FNIS lists only."),
];

const PARTS: [Part; 13] = [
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
        description: "An FNIS list with ch: animations of an actor who sits on a chair of the game, eats and moves its arms. The new Nemesis stops at it (invalid XML structure), and patches nothing then.",
        read_by: &["dmerge", "nemesis", "pandora", "fnis"],
        breaks: &["nemx"],
        recommended: true,
    },
    Part {
        folder: "fnis_options",
        name: "FNIS options",
        description: "An FNIS list with options that few mods use: fu with -AV (a variable that is on while the actor sits), -h (the head follows you) and -st (the object stays), fu whose MD lifts the actor, and pa with an object for each actor (/2). Not tried with Nemesis v0.84. The new Nemesis does -AV and -h. Pandora ignores -AV and the MD lines.",
        read_by: &["dmerge", "nemx", "pandora", "fnis"],
        breaks: &[],
        recommended: true,
    },
    Part {
        folder: "fnis_rd_z",
        name: "FNIS RD in degrees",
        description: "An FNIS list whose RD lines have one number, the angle in degrees, where those of the part FNIS have a quaternion. The actor must turn in the same way. Nemesis stops at it with ERR 1088, and patches nothing then.",
        read_by: &["dmerge", "fnis"],
        breaks: &["nemesis"],
        recommended: true,
    },
    Part {
        folder: "fnis_flyer",
        name: "FNIS Flyer",
        description: "An FNIS list with the namespace and events of FNIS Flyer, and MD and RD lines: the actor must move and turn, or that mod cannot fly. Do not install it together with the real FNIS Flyer: its list and behavior have the same paths, so one of the two takes the place of the other. The new Nemesis stops at it (animation order not found), and patches nothing then.",
        read_by: &["dmerge", "nemesis", "fnis"],
        breaks: &["nemx"],
        recommended: false,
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
pub fn files(locales: &[Locale]) -> Files {
    let mut files = Files::new();
    let info = "<?xml version=\"1.0\" encoding=\"utf-8\"?>
<fomod>
\t<Name>Patching Tool Test Status</Name>
\t<Author>Patching Tool Test Status</Author>
\t<Version>0.1.0</Version>
\t<Description>Tests of behavior patchers (FNIS, Nemesis, Pandora, d-merge) in the game: coc PTSFTestCell, and look: the actors play by themselves.</Description>
</fomod>
";
    files.insert("info.xml".to_owned(), info.as_bytes().to_vec());
    files.insert("ModuleConfig.xml".to_owned(), module_config(locales).into_bytes());
    files
}

/// Of a group with one choice: the first is the default.
const fn default_type(index: usize) -> &'static str {
    if index == 0 { "Recommended" } else { "Optional" }
}

fn module_config(locales: &[Locale]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>
<config xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:noNamespaceSchemaLocation=\"http://qconsulting.ca/fo3/ModConfig5.0.xsd\">
\t<moduleName>Patching Tool Test Status</moduleName>
\t<requiredInstallFiles>
\t\t<folder source=\"core\" destination=\"\" />
\t</requiredInstallFiles>
\t<installSteps order=\"Explicit\">
\t\t<installStep name=\"Language\">
\t\t\t<optionalFileGroups order=\"Explicit\">
\t\t\t\t<group name=\"Language of the test cell\" type=\"SelectExactlyOne\">
\t\t\t\t\t<plugins order=\"Explicit\">
",
    );
    for (index, locale) in locales.iter().enumerate() {
        let name = escape(locale.get("English"));
        let description = escape(locale.get("The explanations of the tests in the game are in English."));
        let _ = write!(
            out,
            "\t\t\t\t\t\t<plugin name=\"{name}\">
\t\t\t\t\t\t\t<description>{description}</description>
\t\t\t\t\t\t\t<files>
\t\t\t\t\t\t\t\t<folder source=\"{}\" destination=\"\" />
\t\t\t\t\t\t\t</files>
\t\t\t\t\t\t\t<typeDescriptor>
\t\t\t\t\t\t\t\t<type name=\"{}\" />
\t\t\t\t\t\t\t</typeDescriptor>
\t\t\t\t\t\t</plugin>
",
            locale.part(),
            default_type(index)
        );
    }
    out.push_str(
        "\t\t\t\t\t</plugins>
\t\t\t\t</group>
\t\t\t</optionalFileGroups>
\t\t</installStep>
\t\t<installStep name=\"Patcher\">
\t\t\t<optionalFileGroups order=\"Explicit\">
\t\t\t\t<group name=\"The patcher you will run\" type=\"SelectExactlyOne\">
\t\t\t\t\t<plugins order=\"Explicit\">
",
    );
    for (index, (flag, name, description)) in PATCHERS.iter().enumerate() {
        let kind = default_type(index);
        let _ = write!(
            out,
            "\t\t\t\t\t\t<plugin name=\"{name}\">
\t\t\t\t\t\t\t<description>{}</description>
\t\t\t\t\t\t\t<conditionFlags>
\t\t\t\t\t\t\t\t<flag name=\"patcher\">{flag}</flag>
\t\t\t\t\t\t\t</conditionFlags>
\t\t\t\t\t\t\t<typeDescriptor>
\t\t\t\t\t\t\t\t<type name=\"{kind}\" />
\t\t\t\t\t\t\t</typeDescriptor>
\t\t\t\t\t\t</plugin>
",
            escape(description)
        );
    }
    out.push_str(
        "\t\t\t\t\t</plugins>
\t\t\t\t</group>
\t\t\t</optionalFileGroups>
\t\t</installStep>
\t\t<installStep name=\"Formats\">
\t\t\t<optionalFileGroups order=\"Explicit\">
\t\t\t\t<group name=\"Formats to test\" type=\"SelectAny\">
\t\t\t\t\t<plugins order=\"Explicit\">
",
    );
    for part in &PARTS {
        let _ = write!(
            out,
            "\t\t\t\t\t\t<plugin name=\"{}\">
\t\t\t\t\t\t\t<description>{}</description>
\t\t\t\t\t\t\t<files>
\t\t\t\t\t\t\t\t<folder source=\"{}\" destination=\"\" />
\t\t\t\t\t\t\t</files>
{}\t\t\t\t\t\t</plugin>
",
            escape(part.name),
            escape(part.description),
            part.folder,
            type_descriptor(part)
        );
    }
    out.push_str(
        "\t\t\t\t\t</plugins>
\t\t\t\t</group>
\t\t\t</optionalFileGroups>
\t\t</installStep>
\t</installSteps>
</config>
",
    );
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
            "\t\t\t\t\t\t\t\t\t\t<pattern>
\t\t\t\t\t\t\t\t\t\t\t<dependencies operator=\"And\">
\t\t\t\t\t\t\t\t\t\t\t\t<flagDependency flag=\"patcher\" value=\"{flag}\" />
\t\t\t\t\t\t\t\t\t\t\t</dependencies>
\t\t\t\t\t\t\t\t\t\t\t<type name=\"{kind}\" />
\t\t\t\t\t\t\t\t\t\t</pattern>
"
        );
    }
    format!(
        "\t\t\t\t\t\t\t<typeDescriptor>
\t\t\t\t\t\t\t\t<dependencyType>
\t\t\t\t\t\t\t\t\t<defaultType name=\"{default}\" />
\t\t\t\t\t\t\t\t\t<patterns>
{patterns}\t\t\t\t\t\t\t\t\t</patterns>
\t\t\t\t\t\t\t\t</dependencyType>
\t\t\t\t\t\t\t</typeDescriptor>
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts that are there for every patcher must not stop any of them: else nothing at all can be tested.
    #[test]
    fn the_parts_for_all_patchers_break_none() {
        for part in PARTS.iter().filter(|part| part.recommended && part.breaks.is_empty()) {
            assert!(
                !matches!(part.folder, "pns" | "fnis_rd_z" | "fnis_ch" | "fnis_flyer" | "creature_paired"),
                "{}",
                part.folder
            );
        }
        let config = module_config(&[Locale::english()]);
        for name in ["Pandora Nemesis syntax", "FNIS RD in degrees", "FNIS chair (ch)", "FNIS Flyer"] {
            let part = config.split(&format!("<plugin name=\"{name}\">")).nth(1).unwrap();
            let part = part.split("</plugin>").next().unwrap();
            assert!(part.contains("NotUsable"), "{name}");
        }
    }

    #[test]
    fn pandora_nemesis_syntax_is_not_usable_with_nemesis() {
        let config = module_config(&[Locale::english()]);
        let pns = config.split("<plugin name=\"Pandora Nemesis syntax\">").nth(1).unwrap();
        let pns = pns.split("</plugin>").next().unwrap();
        assert!(pns.contains("value=\"nemesis\" />\n\t\t\t\t\t\t\t\t\t\t\t</dependencies>\n\t\t\t\t\t\t\t\t\t\t\t<type name=\"NotUsable\" />"));
        assert!(pns.contains("source=\"pns\""));
    }
}
