use super::*;
use crate::{Motion, Sent, actors::CHARACTER, hkb::xml_lines};

/// With an event at the end, and a file for each step: `wave.hkx`, or `wave1.hkx`, ...
pub(super) fn animation(kind: ListKind, steps: usize) -> Animation {
    let step = |index: usize| match (steps, index) {
        (1, _) => Step { event: "Wave".into(), file: "wave.hkx".into(), ..Step::default() },
        (_, 0) => Step { event: "Wave".into(), file: "wave1.hkx".into(), ..Step::default() },
        _ => {
            let number = index.saturating_add(1);
            Step { event: format!("Wave{number}"), file: format!("wave{number}.hkx"), ..Step::default() }
        }
    };
    Animation {
        kind,
        steps: (0..steps).map(step).collect(),
        duration: 3.0,
        sends: vec![Sent::new("Wave_done", 2.7)],
        motion: None,
        z_angles: false,
        known: false,
        in_archive: false,
    }
}

/// With an `AnimObject` in some of its steps.
fn with_objects(mut animation: Animation, objects: &[Option<&str>]) -> Animation {
    for (step, object) in animation.steps.iter_mut().zip(objects) {
        step.object = object.map(str::to_owned);
    }
    animation
}

fn lines_of(animation: Animation) -> Vec<String> {
    lines(&What::Animation(animation))
}

#[test]
fn lines_of_the_list() {
    assert_eq!(lines_of(animation(ListKind::Basic, 1)), ["b -a,TWave_done/2.70 Wave wave.hkx"]);
    assert_eq!(
        lines_of(animation(ListKind::Sequence, 2)),
        ["s -a Wave wave1.hkx", "+ -a,TWave_done/2.70 Wave2 wave2.hkx"]
    );
    assert_eq!(lines_of(animation(ListKind::KillMove, 1)), ["km -a,D3.0,TWave_done/2.70 Wave wave.hkx"]);
}

#[test]
fn object_flags_depend_on_kind_and_step() {
    let bread = Some("AnimObjectBread");
    assert_eq!(
        lines_of(with_objects(animation(ListKind::Object, 1), &[bread])),
        ["o -a,TWave_done/2.70 Wave wave.hkx AnimObjectBread"]
    );
    assert_eq!(
        lines_of(with_objects(Animation { sends: Vec::new(), ..animation(ListKind::Chair, 2) }, &[bread])),
        ["ch -o Wave wave1.hkx AnimObjectBread", "+ Wave2 wave2.hkx"]
    );
    assert_eq!(
        lines_of(with_objects(animation(ListKind::FurnitureObject, 3), &[None, bread, bread])),
        [
            "fuo -a Wave wave1.hkx",
            "+ -o Wave2 wave2.hkx AnimObjectBread",
            "+ -a,o,TWave_done/2.70 Wave3 wave3.hkx AnimObjectBread"
        ]
    );
}

#[test]
fn known_and_archived_flags_precede_triggers() {
    assert_eq!(
        lines_of(Animation { known: true, in_archive: true, ..animation(ListKind::Basic, 1) }),
        ["b -a,k,bsa,TWave_done/2.70 Wave wave.hkx"]
    );
}

#[test]
fn motion_follows_each_step() {
    let motion = Some(Motion { moves: vec![(1.25, [0.0, 60.0, 0.0])], turns: vec![(3.0, 90.0)] });
    assert_eq!(
        lines_of(Animation { motion: motion.clone(), ..animation(ListKind::Basic, 1) }),
        ["b -a,TWave_done/2.70 Wave wave.hkx", "MD 1.25 0 60 0", "RD 3.00 0 0 0.70710677 0.70710677"]
    );

    // Each step has its own.
    assert_eq!(
        lines_of(Animation { motion: motion.clone(), ..animation(ListKind::Sequence, 2) })
            .iter()
            .map(|line| &line[..2])
            .collect::<Vec<_>>(),
        ["s ", "MD", "RD", "+ ", "MD", "RD"]
    );
    assert_eq!(lines_of(Animation { motion, z_angles: true, ..animation(ListKind::Basic, 1) })[2], "RD 3.00 90");
}

#[test]
fn turns_without_movement_get_a_stationary_move() {
    // FNIS wants an `MD` before the first `RD`.
    let motion = Some(Motion { moves: vec![], turns: vec![(3.0, 90.0)] });
    let turns = lines_of(Animation { motion, z_angles: true, ..animation(ListKind::Basic, 1) });
    assert_eq!(turns[1..], ["MD 3.00 0 0 0", "RD 3.00 90"]);
}

#[test]
fn variables_include_type_and_word() {
    let variable = |value| lines(&What::Variable { name: "MyVar".into(), value });
    assert_eq!(variable(Value::Int32(7)), ["AnimVar MyVar INT32 7"]);
    assert_eq!(variable(Value::Bool(true)), ["AnimVar MyVar BOOL 1"]);
}

#[test]
fn alternate_prefix_precedes_sets() {
    let alternate = What::Alternate { prefix: "abc".into(), groups: vec![("_mtidle".into(), 2)] };
    assert_eq!(lines(&alternate), ["AAprefix abc", "AAset _mtidle 2"]);
}

#[test]
fn furniture_options_belong_to_each_step() {
    let mut furniture = animation(ListKind::Furniture, 3);
    furniture.steps[1].options = vec![StepOption::HeadTracking, StepOption::Active("MyVar".into())];
    furniture.steps[2].options = vec![StepOption::Sticky];
    assert_eq!(
        lines_of(furniture),
        ["fu -a Wave wave1.hkx", "+ -h,AVMyVar Wave2 wave2.hkx", "+ -a,st,TWave_done/2.70 Wave3 wave3.hkx"]
    );
}

#[test]
fn second_actor_object_has_a_suffix() {
    let mut pair = animation(ListKind::Paired, 1);
    pair.steps[0].object_of_second = Some("AnimObjectBread".into());
    assert_eq!(lines_of(pair), ["pa -a,o,D3.0,TWave_done/2.70 Wave wave.hkx AnimObjectBread/2"]);
}

/// The file is made without the XML. The times here have no more digits than the XML keeps.
#[test]
fn the_file_is_that_of_the_xml() {
    let entry = |what| Entry { comment: String::new(), what };
    let entries = [
        entry(What::Animation(animation(ListKind::Sequence, 3))),
        entry(What::Animation(with_objects(animation(ListKind::Object, 1), &[Some("AnimObjectBread")]))),
        entry(What::Variable { name: "MyNumber".into(), value: Value::Int32(-7) }),
        entry(What::Animation(animation(ListKind::Paired, 1))),
    ];

    for actor in [&CHARACTER, &crate::actors::TROLL] {
        // All, only a sequence, and nothing with a state of its own.
        for entries in [&entries[..], &entries[..1], &entries[3..]] {
            let files = fnis_mod("MyMod", "My Mod", actor, entries).unwrap();
            let file = &files[&format!("meshes/{}/{}", actor.folder, actor.fnis_behavior_path("MyMod"))];
            let xml = behavior("MyMod", actor, entries).unwrap();
            assert!(*file == hkx_io::xml_to_hkx(&xml).unwrap(), "{}", actor.name);
        }
    }
}

/// FNIS for users takes the behavior as it is, and skips the line of the list.
#[test]
fn the_behavior_has_the_variables_of_the_list() {
    let variable =
        |name: &str, value| Entry { comment: String::new(), what: What::Variable { name: name.into(), value } };

    let entries = [variable("MyNumber", Value::Int32(-7)), variable("MySwitch", Value::Bool(true))];

    let xml = behavior("MyMod", &CHARACTER, &entries).unwrap();
    hkx_io::xml_to_hkx(&xml).unwrap();

    let field = |name: &str| {
        let (_, rest) = xml.split_once(&format!("<hkparam name=\"{name}\" numelements=\"4\">")).unwrap();
        rest.split_once(xml_lines! {
            0 "",
            3 "</hkparam>"
        })
        .unwrap()
        .0
    };
    assert!(field("variableNames").ends_with(xml_lines! {
        0 "MyNumber</hkcstring>",
                4 "<hkcstring>MySwitch</hkcstring>"
    }));

    let values: Vec<&str> = field("wordVariableValues").split("value\">").skip(1).collect();
    assert!(values[2].starts_with("-7<") && values[3].starts_with("1<"), "{values:?}");

    let types: Vec<&str> = field("variableInfos").split("VARIABLE_TYPE_").skip(1).collect();
    assert!(types[2].starts_with("INT32<") && types[3].starts_with("BOOL<"), "{types:?}");
}

#[test]
fn the_behavior_is_valid_hkx() {
    let entry = |animation| Entry { comment: String::new(), what: What::Animation(animation) };
    let of = |name: &str, mut animation: Animation| {
        for step in &mut animation.steps {
            step.event = step.event.replace("Wave", name);
        }
        entry(animation)
    };
    let motion = Some(Motion { moves: vec![(3.0, [0.0; 3])], turns: vec![(3.0, 0.0)] });

    let entries = [
        of("Basic", Animation { motion: motion.clone(), ..animation(ListKind::Basic, 1) }),
        of("Object", with_objects(animation(ListKind::Object, 1), &[Some("AnimObjectBread")])),
        of("Sequence", animation(ListKind::Sequence, 3)),
        of("Pair", animation(ListKind::Paired, 1)),
    ];

    let xml = behavior("MyMod", &CHARACTER, &entries).unwrap();
    hkx_io::xml_to_hkx(&xml).unwrap();
    for event in ["Basic", "Wave_done", "Sequence3", "Sequence3_DONE"] {
        assert!(xml.contains(&format!("<hkcstring>{event}</hkcstring>")), "{event}");
    }
    // The patcher makes the states of pairs.
    assert!(!xml.contains("Pair"));
    // One for each `b` and `o`, and one for a whole sequence, with or without a motion.
    assert_eq!(xml.matches("class=\"BSIsActiveModifier\"").count(), 3);
    // The same number of times on and off, and only for humans.
    let head_events = |xml: &str| [4, 5].map(|id| xml.matches(&format!("<hkparam name=\"id\">{id}</hkparam>")).count());
    assert_eq!(head_events(&xml), [3, 3]);
    let creature = behavior("MyMod", &crate::actors::TROLL, &entries[..1]).unwrap();
    assert_eq!(head_events(&creature), [0, 0]);
    // A list without states of its own still has a valid behavior.
    hkx_io::xml_to_hkx(&behavior("MyMod", &CHARACTER, &entries[3..]).unwrap()).unwrap();
}
