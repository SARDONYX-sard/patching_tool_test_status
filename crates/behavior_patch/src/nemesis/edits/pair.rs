//! Paired animations and kill moves.

use super::{ActorFiles, Edits, Names, StateIds, Templates, Transition, Trigger, hkb};
use crate::{
    Pair, PairKind,
    hkb::{PairRole, StateEvents},
};

/// Which actors of a pair the graph of `actor` plays: the first one is a human, the second may be.
pub(in crate::nemesis) fn roles(actor: &ActorFiles, pair: &Pair) -> &'static [PairRole] {
    match (actor.is_character(), pair.second.is_character()) {
        (true, true) => &[PairRole::First, PairRole::Second],
        (true, false) => &[PairRole::First],
        (false, _) => &[PairRole::Second],
    }
}

pub(super) fn add_pair(
    edits: &mut Edits,
    actor: &ActorFiles,
    templates: &Templates,
    pair: &Pair,
    names: &mut Names<'_>,
    ids: &mut StateIds,
) -> Result<(), String> {
    let syntax = names.syntax;
    let place = actor.pairs.ok_or_else(|| format!("{}: no place for its pairs", actor.name))?;
    let machine = if pair.kind == PairKind::KillMove { place.kill_moves } else { place.paired };

    edits.animations.push(pair.animation.clone());

    for &role in roles(actor, pair) {
        let state_id = ids.next()?;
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
    let ends = roles(actor, pair).iter().flat_map(|&role| pair_ends(actor, pair.kind, role));
    edits.add_events(templates, ends.copied());

    Ok(())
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
fn pair_state(
    edits: &mut Edits,
    actor: &ActorFiles,
    pair: &Pair,
    role: PairRole,
    state_id: i32,
    wildcard: Option<Transition>,
    names: &mut Names<'_>,
) -> String {
    let event = pair.event_of(role);
    let sync = synchronized_clip(edits, names, actor, pair, role, &event);

    let generator =
        if actor.is_character() { human_generator(edits, names, &event, &sync, wildcard, pair.kind) } else { sync };

    let is_target = actor.is_character() && pair.kind == PairKind::KillMove && role == PairRole::Second;
    let enter_event = is_target.then(|| {
        let target = names.next();
        let event_id = names.syntax.event_id("PairedKillTarget");
        edits.add_object(&target, hkb::event_properties(&target, &[(event_id, "null")]));
        target
    });

    let state = names.next();
    let events = StateEvents { enter: enter_event.as_deref(), ..StateEvents::default() };
    edits.add_object(&state, hkb::state_info_with(&state, &event, state_id, &generator, &events));
    state
}

fn synchronized_clip(
    edits: &mut Edits,
    names: &mut Names<'_>,
    actor: &ActorFiles,
    pair: &Pair,
    role: PairRole,
    event: &str,
) -> String {
    let clip = names.next();
    let triggers = names.next();
    let sync = names.next();

    let sent = pair_triggers(edits, names, actor, pair, role);
    let clip_name = format!("{event}_Clip");
    let clip_xml = hkb::clip_generator(&clip, &clip_name, &pair.animation, Some(&triggers), true);
    let trigger_xml = hkb::clip_triggers(&triggers, &sent);
    let sync_xml = hkb::synchronized_clip(&sync, event, &clip, role);

    edits.objects.push((triggers, trigger_xml));
    edits.objects.push((clip, clip_xml));
    edits.add_object(&sync, sync_xml);
    sync
}

fn pair_triggers(
    edits: &mut Edits,
    names: &mut Names<'_>,
    actor: &ActorFiles,
    pair: &Pair,
    role: PairRole,
) -> Vec<Trigger> {
    let syntax = names.syntax;
    let at = |time, event: &str| Trigger::new(time, syntax.event_id(event));
    let ends = pair_ends(actor, pair.kind, role);
    let mut sent = Vec::with_capacity(pair.sends.len().saturating_add(ends.len()).saturating_add(1));

    if pair.kind == PairKind::KillMove {
        sent.push(at(0.0, if role == PairRole::First { "NPCKillMoveStart" } else { "2_KillMoveStart" }));
    }

    sent.extend(edits.triggers(&pair.sends, names, |sent| at(sent.time, &sent.event)));
    sent.extend(ends.iter().map(|event| at(pair.duration, event)));

    sent
}

fn human_generator(
    edits: &mut Edits,
    names: &mut Names<'_>,
    event: &str,
    sync: &str,
    wildcard: Option<Transition>,
    kind: PairKind,
) -> String {
    let syntax = names.syntax;
    let enter = names.next();
    let exit = names.next();

    edits.add_object(&enter, hkb::event_properties(&enter, &[(syntax.event_id("HeadTrackingOff"), "null")]));

    let on_exit = [(syntax.event_id("HeadTrackingOn"), "null"), (syntax.event_id("AnimObjectUnequip"), "null")];
    edits.add_object(&exit, hkb::event_properties(&exit, &on_exit));

    let events = StateEvents { enter: Some(&enter), exit: Some(&exit), transitions: None };

    let wildcards = wildcard.map(|transition| {
        let name = names.next();
        edits.add_object(&name, hkb::transition_array(&name, &[transition]));
        name
    });

    // Only the inner state controls the head. The outer machine owns the wildcard.
    let pitch = active_machine(edits, names, event, "DisablePitch", sync, &events, None);
    let synced =
        active_machine(edits, names, event, "bIsSynced", &pitch, &StateEvents::default(), wildcards.as_deref());

    if kind != PairKind::KillMove {
        return synced;
    }

    let variable = syntax.variable_id("Is3rdPKillOnly");
    let driven = hkb::animation_driven(|| names.next(), event, &synced, &variable);
    edits.add_driven(driven)
}

fn active_machine(
    edits: &mut Edits,
    names: &mut Names<'_>,
    event: &str,
    variable: &str,
    generator: &str,
    events: &StateEvents<'_>,
    wildcards: Option<&str>,
) -> String {
    let syntax = names.syntax;
    let state = names.next();
    let machine = names.next();
    let bindings = names.next();

    let of = format!("{event}_{variable}");
    edits.add_object(&state, hkb::state_info_with(&state, &format!("{of}_State"), 0, generator, events));
    edits.add_object(&bindings, hkb::variable_bindings(&bindings, &[("isActive", &syntax.variable_id(variable))]));

    let states = [state];
    edits.add_object(&machine, hkb::state_machine(&machine, &of, 0, &states, wildcards, Some(&bindings)));

    machine
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{actors::CHARACTER, nemesis::Syntax};

    /// Nemesis would leave `$eventID[...]$` as text in the wildcards of the game: see
    /// [`Syntax::pair_has_own_wildcard`].
    #[test]
    fn the_event_of_a_pair_is_in_an_own_state_machine_for_nemesis() {
        let pair = Pair {
            second: &CHARACTER,
            kind: PairKind::Paired,
            event: "MyHug".to_owned(),
            animation: r"Animations\MyMod\hug.hkx".to_owned(),
            duration: 2.0,
            sends: Vec::new(),
        };

        let transition = Transition {
            event: Syntax::Nemesis.event_id("pa_MyHug"),
            to_state_id: 0,
            effect: "#0111".to_owned(),
            global: true,
            to_nested_state_id: None,
        };

        let xml = |wildcard| {
            let mut edits = Edits::default();
            let mut names = Names { syntax: Syntax::Nemesis, code: "mymod", next: 0 };
            pair_state(&mut edits, &CHARACTER, &pair, PairRole::First, 7, wildcard, &mut names);
            edits.objects.into_iter().map(|(_, xml)| xml).collect::<String>()
        };

        let own = xml(Some(transition));
        assert_eq!(own.matches("$eventID[pa_MyHug]$").count(), 1);
        assert_eq!(own.matches("<hkparam name=\"wildcardTransitions\">#mymod$").count(), 1);
        assert!(!xml(None).contains("pa_MyHug]$"));

        assert!(Syntax::Nemesis.pair_has_own_wildcard(&CHARACTER));
        assert!(!Syntax::Nemesis.pair_has_own_wildcard(&crate::actors::DRAUGR));
        assert!(!Syntax::Ext.pair_has_own_wildcard(&CHARACTER));
    }
}
