//! Single-actor clips and their return to idle.

use super::{ActorFiles, Edits, Id, Names, Play, Templates, Text, Transition, Trigger, hkb};
use crate::hkb::StateEvents;

pub(super) fn add_play<'a>(
    edits: &mut Edits<'a>,
    actor: &'static ActorFiles,
    templates: &Templates,
    play: &'a Play,
    names: &mut Names<'_>,
    state_id: i32,
    effect: &str,
) -> Result<(), String> {
    let state = names.next();
    let clip = names.next();
    let triggers = names.next();

    edits.events.push(play.event.clone());
    edits.add_events(templates, play.sends.iter().map(|sent| sent.event.as_str()));

    if play.registers {
        edits.animations.push(play.animation.clone());
    }

    let transition = play.has_transition.then(|| Transition {
        event: Id::name(&play.event),
        to_state_id: state_id,
        effect: Some(effect.to_owned().into()),
        global: true,
        to_nested_state_id: None,
    });
    edits.add_state(actor.root_state_machine, state.clone().into(), transition);

    let generator = if play.motion.is_some() {
        let variable = Id::name(hkb::ANIMATION_DRIVEN);
        let driven = hkb::animation_driven(|| names.next(), &play.event, clip.clone(), variable)?;
        edits.add_driven(driven)
    } else {
        clip.clone().into()
    };

    let transitions = return_transition(edits, actor, names, effect)?;
    let events = match play.object.as_deref() {
        Some(object) => StateEvents { transitions, ..object_events(edits, templates, names, object)? },
        None => StateEvents { transitions, ..StateEvents::default() },
    };
    edits.add_object(state, hkb::state_info(&play.event, state_id, generator, events)?);

    let clip_object = hkb::clip_generator(&play.clip, &play.animation, Some(triggers.clone().into()), true)?;
    edits.add_object(clip, clip_object);

    let sent = clip_triggers(edits, actor, play, names)?;
    edits.add_object(triggers, hkb::clip_triggers(sent)?);

    Ok(())
}

fn return_transition<'a>(
    edits: &mut Edits<'a>,
    actor: &'static ActorFiles,
    names: &mut Names<'_>,
    effect: &str,
) -> Result<Option<Text<'a>>, String> {
    let Some(to_state_id) = actor.return_state else { return Ok(None) };
    let name = names.next();

    let transition = Transition {
        event: Id::name(actor.return_event),
        to_state_id,
        effect: Some(effect.to_owned().into()),
        global: false,
        to_nested_state_id: None,
    };

    edits.add_object(name.clone(), hkb::transition_array([transition])?);
    Ok(Some(name.into()))
}

/// Shows the object on entering, and takes it away on leaving.
fn object_events<'a>(
    edits: &mut Edits<'a>,
    templates: &Templates,
    names: &mut Names<'_>,
    object: &'a str,
) -> Result<StateEvents<'a>, String> {
    let payload = names.next();
    let enter = names.next();
    let exit = names.next();

    let shows = ["AnimObjLoad", "AnimObjDraw"].map(|event| (Id::name(event), Some(payload.clone().into())));
    let hides = [(Id::name("AnimObjectUnequip"), None)];
    edits.add_events(templates, ["AnimObjLoad", "AnimObjDraw", "AnimObjectUnequip"]);

    edits.add_object(payload, hkb::string_payload(object)?);
    edits.add_object(enter.clone(), hkb::event_properties(shows)?);
    edits.add_object(exit.clone(), hkb::event_properties(hides)?);

    Ok(StateEvents { enter: Some(enter.into()), exit: Some(exit.into()), transitions: None })
}

fn clip_triggers<'a>(
    edits: &mut Edits<'a>,
    actor: &'static ActorFiles,
    play: &'a Play,
    names: &mut Names<'_>,
) -> Result<Vec<Trigger<'a>>, String> {
    // HKX measures these triggers relative to the end. At 2.7 s of a 3 s clip the offset is −0.3 s.
    let mut sent = edits
        .triggers(&play.sends, names, |sent| Trigger::before_end(sent.time - play.duration, Id::name(&sent.event)))?;
    sent.push(Trigger::before_end(-0.05, Id::name(actor.return_event)));

    Ok(sent)
}
