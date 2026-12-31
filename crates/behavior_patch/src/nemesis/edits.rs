//! Build state machines for one actor before encoding a patch in the selected syntax.
use super::{ActorFiles, Edits, Names, OfActor, Pair, PairKind, PairRole, Play, Templates, Transition, Trigger, hkb};
use crate::hkb::StateEvents;
/// Which actors of a pair the graph of `actor` plays: the first one is a human, the second may be.
pub(super) fn roles(actor: &ActorFiles, pair: &Pair) -> &'static [PairRole] {
    match (actor.is_character(), pair.second.is_character()) {
        (true, true) => &[PairRole::First, PairRole::Second],
        (true, false) => &[PairRole::First],
        (false, _) => &[PairRole::Second],
    }
}

pub(super) fn edits_of(
    actor: &'static ActorFiles,
    templates: &Templates,
    additions: &OfActor<'_>,
    names: &mut Names<'_>,
    first_state: &mut i32,
) -> Result<Edits, String> {
    let mut edits = Edits::default();
    let effect = names.next();
    edits.objects.push((effect.clone(), hkb::blending_effect(&effect, &format!("{}_Blend", names.code))));
    let mut new_state_id = || {
        let id = *first_state;
        // Not saturating: two states must not have the same.
        *first_state = id.checked_add(1).ok_or("`first_state_id` is too large")?;
        Ok::<_, String>(id)
    };

    for pair in &additions.pairs {
        add_pair(&mut edits, actor, templates, pair, names, &mut new_state_id)?;
    }
    for play in &additions.plays {
        add_play(&mut edits, actor, templates, play, names, new_state_id()?, &effect);
    }
    Ok(edits)
}

fn add_pair(
    edits: &mut Edits,
    actor: &ActorFiles,
    templates: &Templates,
    pair: &Pair,
    names: &mut Names<'_>,
    new_state_id: &mut impl FnMut() -> Result<i32, String>,
) -> Result<(), String> {
    let syntax = names.syntax;
    let place = actor.pairs.ok_or_else(|| format!("{}: no place for its pairs", actor.name))?;
    let machine = if pair.kind == PairKind::KillMove { place.kill_moves } else { place.paired };
    edits.animations.push(pair.animation.clone());
    for &role in roles(actor, pair) {
        let state_id = new_state_id()?;
        let event = pair.event_of(role);
        let transition = |to_state_id| Transition {
            event: syntax.event_id(&event),
            to_state_id,
            // Those of the game: a blend for the human, none for creatures.
            effect: if actor.is_character() { "#0111" } else { "null" }.to_owned(),
            global: true,
            to_nested_state_id: None,
        };
        let own_wildcard = syntax.pair_has_own_wildcard(actor);
        let inner = own_wildcard.then(|| transition(0));
        let state = pair_state(edits, actor, pair, role, state_id, inner, names);
        edits.add_state(machine, state, (!own_wildcard).then(|| transition(state_id)));
        edits.events.push(event);
    }
    edits.add_events(templates, pair.sends.iter().map(|sent| sent.event.as_str()));
    // The draugr knows the events of kill moves, but not `2_PairEnd`.
    for event in roles(actor, pair).iter().flat_map(|&role| pair_ends(actor, pair.kind, role)) {
        edits.add_events(templates, [*event]);
    }

    Ok(())
}

fn add_play(
    edits: &mut Edits,
    actor: &ActorFiles,
    templates: &Templates,
    play: &Play,
    names: &mut Names<'_>,
    state_id: i32,
    effect: &str,
) {
    let syntax = names.syntax;
    let [state, clip, triggers] = [names.next(), names.next(), names.next()];
    edits.events.push(play.event.clone());
    edits.add_events(templates, play.sends.iter().map(|sent| sent.event.as_str()));
    let transition = Transition {
        event: syntax.event_id(&play.event),
        to_state_id: state_id,
        effect: effect.to_owned(),
        global: true,
        to_nested_state_id: None,
    };
    edits.add_state(actor.root_state_machine, state.clone(), play.has_transition.then_some(transition));
    if play.registers {
        edits.animations.push(play.animation.clone());
    }

    let generator;
    if play.motion.is_some() {
        let driven = [names.next(), names.next(), names.next()];
        let variable = syntax.variable_id(hkb::ANIMATION_DRIVEN);
        let new = hkb::animation_driven(driven.each_ref().map(String::as_str), &play.event, &clip, &variable);
        generator = driven[0].clone();
        edits.objects.extend(driven.into_iter().zip(new));
    } else {
        generator = clip.clone();
    }

    let way_back = actor.return_state.map(|to_state_id| {
        let name = names.next();
        let transition = Transition {
            event: syntax.event_id(actor.return_event),
            to_state_id,
            effect: effect.to_owned(),
            global: false,
            to_nested_state_id: None,
        };
        edits.objects.push((name.clone(), hkb::transition_array(&name, &[transition])));
        name
    });
    let [enter, exit] = match &play.object {
        Some(object) => {
            let [payload, enter, exit] = [names.next(), names.next(), names.next()];
            let shows = [(syntax.event_id("AnimObjLoad"), &*payload), (syntax.event_id("AnimObjDraw"), &*payload)];
            let hides = [(syntax.event_id("AnimObjectUnequip"), "null")];
            edits.add_events(templates, ["AnimObjLoad", "AnimObjDraw", "AnimObjectUnequip"]);
            edits.objects.push((payload.clone(), hkb::string_payload(&payload, object)));
            edits.objects.push((enter.clone(), hkb::event_properties(&enter, &shows)));
            edits.objects.push((exit.clone(), hkb::event_properties(&exit, &hides)));
            [Some(enter), Some(exit)]
        }
        None => [None, None],
    };
    let events = StateEvents { enter: enter.as_deref(), exit: exit.as_deref(), transitions: way_back.as_deref() };
    let state_xml = hkb::state_info_with(&state, &play.event, state_id, &generator, &events);
    edits.objects.push((state, state_xml));
    let clip_xml = hkb::clip_generator(&clip, &play.clip, &play.animation, Some(&triggers), true);
    edits.objects.push((clip, clip_xml));
    // HKX measures these triggers relative to the end. At 2.7 s of a 3 s clip the offset is −0.3 s.
    let mut sent = edits.triggers(&play.sends, names, |sent| {
        Trigger::before_end(sent.time - play.duration, syntax.event_id(&sent.event))
    });
    sent.push(Trigger::before_end(-0.05, syntax.event_id(actor.return_event)));
    let trigger_xml = hkb::clip_triggers(&triggers, &sent);
    edits.objects.push((triggers, trigger_xml));
}
/// What the clip sends at its end, so that the game lets the actors go. As FNIS does.
fn pair_ends(actor: &ActorFiles, kind: PairKind, role: PairRole) -> &'static [&'static str] {
    match (role, kind) {
        (PairRole::First, PairKind::KillMove) => &["NPCpairedStop", "NPCKillMoveEnd", "NPCPairEnd"],
        (PairRole::First, _) => &["NPCpairedStop", "NPCPairEnd"],
        (PairRole::Second, PairKind::KillMove) => &["2_KillMoveEnd", "2_KillActor", "2_PairEnd"],
        (PairRole::Second, _) if actor.is_character() => &["2_pairedStop"],
        (PairRole::Second, _) => &["2_PairEnd"],
    }
}

/// The state of one actor of a pair, for a state machine of [`ActorFiles::pairs`]. Returns its name.
///
/// ```text
/// creature   state -> synchronized clip -> clip, triggers
///
/// human      state (kill move, second: PairedKillTarget)
///            kill move: -> modifier generator, that sets Is3rdPKillOnly
///            -> state machine, active: bIsSynced, `wildcard` -> state
///            -> state machine, active: DisablePitch -> state (no head tracking)
///            -> synchronized clip -> clip, triggers
/// ```
///
/// `wildcard`: the transition to the state 0 of the outer state machine. It is global, so the graph goes there from
/// anywhere, as with `PairedDragonMountBehavior` of the game.
pub(super) fn pair_state(
    edits: &mut Edits,
    actor: &ActorFiles,
    pair: &Pair,
    role: PairRole,
    state_id: i32,
    wildcard: Option<Transition>,
    names: &mut Names<'_>,
) -> String {
    let syntax = names.syntax;
    let event = pair.event_of(role);
    let is_kill_move = pair.kind == PairKind::KillMove;
    let [clip, triggers, sync] = [names.next(), names.next(), names.next()];

    let at = |time, event: &str| Trigger::new(time, syntax.event_id(event));
    let mut sent = Vec::new();
    if is_kill_move {
        sent.push(at(0.0, if role == PairRole::First { "NPCKillMoveStart" } else { "2_KillMoveStart" }));
    }
    sent.extend(edits.triggers(&pair.sends, names, |sent| at(sent.time, &sent.event)));
    sent.extend(pair_ends(actor, pair.kind, role).iter().map(|event| at(pair.duration, event)));
    let clip_name = format!("{event}_Clip");
    let clip_xml = hkb::clip_generator(&clip, &clip_name, &pair.animation, Some(&triggers), true);
    let trigger_xml = hkb::clip_triggers(&triggers, &sent);
    let sync_xml = hkb::synchronized_clip(&sync, &event, &clip, role);
    edits.objects.extend([(triggers, trigger_xml), (clip, clip_xml), (sync.clone(), sync_xml)]);
    let mut add = |name: &String, xml: String| edits.objects.push((name.clone(), xml));

    let mut generator = sync;
    let mut enter_event = None;
    if actor.is_character() {
        let [enter, exit] = [names.next(), names.next()];
        add(&enter, hkb::event_properties(&enter, &[(syntax.event_id("HeadTrackingOff"), "null")]));
        let on_exit = [(syntax.event_id("HeadTrackingOn"), "null"), (syntax.event_id("AnimObjectUnequip"), "null")];
        add(&exit, hkb::event_properties(&exit, &on_exit));
        let mut events = StateEvents { enter: Some(&enter), exit: Some(&exit), transitions: None };
        let wildcards = wildcard.map(|transition| {
            let name = names.next();
            add(&name, hkb::transition_array(&name, &[transition]));
            name
        });
        for (variable, wildcards) in [("DisablePitch", None), ("bIsSynced", wildcards.as_deref())] {
            let [state, machine, bindings] = [names.next(), names.next(), names.next()];
            let of = format!("{event}_{variable}");
            add(&state, hkb::state_info_with(&state, &format!("{of}_State"), 0, &generator, &events));
            add(&bindings, hkb::variable_bindings(&bindings, &[("isActive", &syntax.variable_id(variable))]));
            let states = [state];
            add(&machine, hkb::state_machine(&machine, &of, 0, &states, wildcards, Some(&bindings)));
            generator = machine;
            events = StateEvents::default();
        }
        if is_kill_move {
            let sets = [names.next(), names.next(), names.next()];
            let variable = syntax.variable_id("Is3rdPKillOnly");
            let new = hkb::animation_driven(sets.each_ref().map(String::as_str), &event, &generator, &variable);
            for (name, xml) in sets.iter().zip(new) {
                add(name, xml);
            }
            [generator, ..] = sets;
            if role == PairRole::Second {
                let target = names.next();
                add(&target, hkb::event_properties(&target, &[(syntax.event_id("PairedKillTarget"), "null")]));
                enter_event = Some(target);
            }
        }
    }
    let state = names.next();
    let events = StateEvents { enter: enter_event.as_deref(), ..StateEvents::default() };
    add(&state, hkb::state_info_with(&state, &event, state_id, &generator, &events));
    state
}
