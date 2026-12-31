//! Single-actor clips and their return to idle.

use super::{ActorFiles, Edits, Names, Play, Templates, Transition, Trigger, hkb};
use crate::hkb::StateEvents;

pub(super) fn add_play(
    edits: &mut Edits,
    actor: &ActorFiles,
    templates: &Templates,
    play: &Play,
    names: &mut Names<'_>,
    state_id: i32,
    effect: &str,
) {
    let syntax = names.syntax;
    let state = names.next();
    let clip = names.next();
    let triggers = names.next();

    edits.events.push(play.event.clone());
    edits.add_events(templates, play.sends.iter().map(|sent| sent.event.as_str()));

    if play.registers {
        edits.animations.push(play.animation.clone());
    }

    let transition = play.has_transition.then(|| Transition {
        event: syntax.event_id(&play.event),
        to_state_id: state_id,
        effect: effect.to_owned(),
        global: true,
        to_nested_state_id: None,
    });
    edits.add_state(actor.root_state_machine, state.clone(), transition);

    let driven = play.motion.as_ref().map(|_| {
        let variable = syntax.variable_id(hkb::ANIMATION_DRIVEN);
        let driven = hkb::animation_driven(|| names.next(), &play.event, &clip, &variable);
        edits.add_driven(driven)
    });
    let generator = driven.as_deref().unwrap_or(&clip);

    let way_back = return_transition(edits, actor, names, effect);
    let object = play.object.as_deref().map(|object| object_events(edits, templates, names, object));
    let events = StateEvents {
        enter: object.as_ref().map(|events| events.enter.as_str()),
        exit: object.as_ref().map(|events| events.exit.as_str()),
        transitions: way_back.as_deref(),
    };

    let state_xml = hkb::state_info_with(&state, &play.event, state_id, generator, &events);
    edits.objects.push((state, state_xml));

    let clip_xml = hkb::clip_generator(&clip, &play.clip, &play.animation, Some(&triggers), true);
    edits.objects.push((clip, clip_xml));

    let sent = clip_triggers(edits, actor, play, names);
    let trigger_xml = hkb::clip_triggers(&triggers, &sent);
    edits.objects.push((triggers, trigger_xml));
}

fn return_transition(edits: &mut Edits, actor: &ActorFiles, names: &mut Names<'_>, effect: &str) -> Option<String> {
    let to_state_id = actor.return_state?;
    let name = names.next();

    let transition = Transition {
        event: names.syntax.event_id(actor.return_event),
        to_state_id,
        effect: effect.to_owned(),
        global: false,
        to_nested_state_id: None,
    };

    edits.add_object(&name, hkb::transition_array(&name, &[transition]));
    Some(name)
}

struct ObjectEvents {
    enter: String,
    exit: String,
}

fn object_events(edits: &mut Edits, templates: &Templates, names: &mut Names<'_>, object: &str) -> ObjectEvents {
    let syntax = names.syntax;
    let payload = names.next();
    let enter = names.next();
    let exit = names.next();

    let shows =
        [(syntax.event_id("AnimObjLoad"), payload.as_str()), (syntax.event_id("AnimObjDraw"), payload.as_str())];
    let hides = [(syntax.event_id("AnimObjectUnequip"), "null")];
    edits.add_events(templates, ["AnimObjLoad", "AnimObjDraw", "AnimObjectUnequip"]);

    let payload_xml = hkb::string_payload(&payload, object);
    let enter_xml = hkb::event_properties(&enter, &shows);

    edits.objects.push((payload, payload_xml));
    edits.add_object(&enter, enter_xml);
    edits.add_object(&exit, hkb::event_properties(&exit, &hides));

    ObjectEvents { enter, exit }
}

fn clip_triggers(edits: &mut Edits, actor: &ActorFiles, play: &Play, names: &mut Names<'_>) -> Vec<Trigger> {
    let syntax = names.syntax;

    // HKX measures these triggers relative to the end. At 2.7 s of a 3 s clip the offset is −0.3 s.
    let mut sent = edits.triggers(&play.sends, names, |sent| {
        Trigger::before_end(sent.time - play.duration, syntax.event_id(&sent.event))
    });
    sent.push(Trigger::before_end(-0.05, syntax.event_id(actor.return_event)));

    sent
}
