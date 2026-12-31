//! Actor templates, test scripts and paired partners.
use super::{
    ANIM_VAR, Bytes, Case, Format, Key, Kind, Pair, Property, Template, Test, TestActor, Xml, alternate, note, vanilla,
    vmad,
};

pub(super) fn npc(xml: &mut Xml<'_>, actor: &TestActor<'_>) {
    const OFFSET_HELP: Key = Key::CommonOffsetHelp;
    const OFFSET_OFF: Key = Key::CommonOffsetOff;

    let locale = xml.locale;
    let case = actor.case();
    xml.open_record("NPC_", actor.base, 0);
    xml.text("EDID", &actor.editor_id());
    let of_each = |text: fn(&Case) -> String| actor.cases.iter().map(|case| text(case)).collect::<Vec<_>>();
    let tests = of_each(|case| case.kind.name().to_owned());
    let (starts, dones) = (of_each(Case::start_event), of_each(Case::done_event));
    let expected = actor.cases.iter().map(|case| locale.get(case.motion()).to_owned()).collect::<Vec<_>>();
    let label = actor.name();
    let notes = actor.cases.iter().map(|case| note::note(case, locale)).collect::<Vec<_>>();
    let triggers = case.trigger_events();
    // A sequence has a clip for each step.
    let longest = actor.cases.iter().map(|case| case.kind.steps()).max().unwrap_or(1);
    let mode = mode(case.kind.test());
    // An offset arm is shown by the player; the value of a variable stays the same; and with idles that come by
    // themselves, nobody knows when to look.
    let repeats = actor.row.repeats && !matches!(mode, "offset" | "variable" | "alternate");
    let timeout = crate::spec::DURATION * f32::from(u8::try_from(longest).unwrap_or(1)) + 3.0;
    let mut properties = vec![
        ("Label", Property::Text(&label)),
        ("Tests", Property::Texts(&tests)),
        ("StartEvents", Property::Texts(&starts)),
        ("DoneEvents", Property::Texts(&dones)),
        ("Expected", Property::Texts(&expected)),
        ("Notes", Property::Texts(&notes)),
        ("Mode", Property::Text(mode)),
        ("Repeats", Property::Bool(repeats)),
        ("DefaultTests", Property::Int(actor.row.default_tests)),
        ("Timeout", Property::Float(timeout)),
    ];
    if !triggers.is_empty() {
        properties.push(("Triggers", Property::Texts(&triggers)));
    }
    add_placement(&mut properties, actor);
    let get_up;
    if let Some(seat) = &actor.seat {
        let stop = if seat.furniture.is_some() {
            get_up = case.step_event(2);
            &get_up
        } else {
            // A chair has no exit step.
            "IdleStop"
        };
        properties.push(("Seat", Property::Object(seat.reference)));
        properties.push(("StopEvent", Property::Text(stop)));
    }
    if case.kind.test() == Test::Variable {
        let (name, value) = ANIM_VAR;
        properties.push(("VariableName", Property::Text(name)));
        properties.push(("VariableValue", Property::Int(value)));
    }
    if let Some((name, is_on)) = case.kind.active_variable() {
        properties.push(("ActiveVariable", Property::Text(name)));
        properties.push(("ActiveValue", Property::Bool(is_on)));
    }
    if case.kind.test() == Test::Look {
        properties.push(("OffsetHelp", Property::Text(locale.get(OFFSET_HELP))));
        properties.push(("OffsetOff", Property::Text(locale.get(OFFSET_OFF))));
    }
    let (slots, restart);
    if case.kind.test() == Test::Alternate {
        slots = alternate::SLOTS.map(|slot| locale.get(slot).to_owned());
        restart = Case { kind: Kind::B, ..*case }.start_event();
        properties.extend([
            ("AltPrefix", Property::Text(alternate::PREFIX)),
            ("AltGroup", Property::Text(alternate::GROUP)),
            ("AltGroupID", Property::Int(alternate::GROUP_ID)),
            ("AltSlots", Property::Texts(&slots)),
            ("AltOfGame", Property::Text(locale.get(alternate::OF_GAME))),
            ("AltRestart", Property::Text(&restart)),
        ]);
    }
    xml.data("VMAD", &vmad("PTSF_TestActor", &properties));
    xml.data("OBND", &[0; 12]);
    npc_fields(xml, actor.template, &label, true, actor.seat.is_some());
    xml.close("record");
}

/// The fields of a test actor after `OBND`: made from a template, not aggressive.
///
/// `essential`: does it survive all? `sits`: does it use its linked reference?
fn npc_fields(xml: &mut Xml<'_>, template: &Template, name: &str, essential: bool, sits: bool) {
    // What the template gives: traits, stats, spells, inventory, attack data, keywords. Not the factions,
    // AI, packages, script and base data: those are the test's own.
    const USE_TEMPLATE: u16 = 0x0001 | 0x0002 | 0x0008 | 0x0100 | 0x0800 | 0x1000;
    // flags: essential (2), unique (0x20); level 1; speed 100; disposition 35;
    let flags = if essential { 0x22 } else { 0x20 };
    let acbs =
        Bytes::default().u32(flags).i16(0).i16(0).u16(1).u16(0).u16(0).u16(100).i16(35).u16(USE_TEMPLATE).i16(0).u16(0);
    xml.data("ACBS", &acbs.0);
    xml.data("VTCK", &template.voice.to_le_bytes());
    xml.data("TPLT", &template.npc.to_le_bytes());
    xml.data("RNAM", &template.race.to_le_bytes());
    // AI: unaggressive, average confidence, energy 50, no crime; no mood, helps nobody
    xml.data("AIDT", &Bytes::default().u8(0).u8(2).u8(50).u8(3).u8(0).u8(0).u8(0).u8(0).zeros(12).0);
    if sits {
        xml.data("PKID", &vanilla::SIT_PACKAGE.to_le_bytes());
    }
    xml.data("CNAM", &template.class.to_le_bytes());
    xml.text("FULL", name);
    xml.data("DATA", &[]);
    // skills (18), their offsets (18), health, magicka, stamina, unused, far away distance, geared up, unused
    xml.data("DNAM", &Bytes::default().zeros(36).u16(50).u16(50).u16(50).u16(0).f32(0.0).u8(0).zeros(3).0);
    xml.data("NAM5", &[0xff, 0x00]);
    xml.data("NAM6", &1.0_f32.to_le_bytes());
    xml.data("NAM7", &50.0_f32.to_le_bytes());
    xml.data("NAM8", &1_u32.to_le_bytes());
}
/// The second actor of a pair: a human or a creature, without a script. A kill move kills it; the chain of
/// the row brings it back.
pub(super) fn partner(xml: &mut Xml<'_>, actor: &TestActor<'_>, pair: &Pair) {
    xml.open_record("NPC_", pair.base, 0);
    xml.text("EDID", &format!("{}_Partner", actor.editor_id()));
    xml.data("OBND", &[0; 12]);
    let essential = actor.case().kind != Kind::Km;
    npc_fields(xml, pair.template, &format!("{} partner", actor.name()), essential, false);
    xml.close("record");
}
fn mode(test: Test) -> &'static str {
    match test {
        Test::Event => "event",
        Test::Look => "offset",
        Test::Furniture => "furniture",
        Test::Chair => "chair",
        Test::Paired => "paired",
        Test::Variable => "variable",
        Test::Alternate => "alternate",
    }
}

fn add_placement(properties: &mut Vec<(&'static str, Property<'_>)>, actor: &TestActor<'_>) {
    if actor.seat.is_none() {
        let [x, y, _] = actor.position;
        properties.extend([
            ("HasHome", Property::Bool(true)),
            ("HomeX", Property::Float(x)),
            ("HomeY", Property::Float(y)),
        ]);
    }
    if let Some(pair) = &actor.pair {
        properties.push(("PartnerForward", Property::Float(pair.forward)));
        properties.push(("Partner", Property::Object(pair.reference)));
        // The second actor has a clip of its own. FNIS writes the done event only into that of the first human.
        let case = actor.case();
        let partner_tells = case.is_creature_pair() || case.format != Format::Fnis;
        properties.push(("PartnerTells", Property::Bool(partner_tells)));
        properties.push(("PairIdle", Property::Object(pair.idle)));
    }
}
