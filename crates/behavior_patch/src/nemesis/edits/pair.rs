//! Paired animations and kill moves.

use super::{ActorFiles, Edits, Id, Names, StateIds, Templates, Text, Transition, Trigger, hkb};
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

pub(super) fn add_pair<'a>(
    edits: &mut Edits<'a>,
    actor: &ActorFiles,
    templates: &Templates,
    pair: &'a Pair,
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
            event: Id::name(event.clone()),
            to_state_id,
            // Those of the game: a blend for the human, none for creatures.
            effect: actor.is_character().then(|| "#0111".into()),
            global: true,
            to_nested_state_id: None,
        };

        let own_wildcard = syntax.pair_has_own_wildcard(actor);
        let inner = own_wildcard.then(|| transition(0));
        let state = pair_state(edits, actor, pair, role, state_id, inner, names)?;
        edits.add_state(machine, state.into(), (!own_wildcard).then(|| transition(state_id)));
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
fn pair_state<'a>(
    edits: &mut Edits<'a>,
    actor: &ActorFiles,
    pair: &'a Pair,
    role: PairRole,
    state_id: i32,
    wildcard: Option<Transition<'a>>,
    names: &mut Names<'_>,
) -> Result<String, String> {
    let event = pair.event_of(role);
    let sync = synchronized_clip(edits, names, actor, pair, role, &event)?;

    let generator = if actor.is_character() {
        human_generator(edits, names, &event, sync, wildcard, pair.kind)?
    } else {
        sync.into()
    };

    let mut events = StateEvents::default();
    if actor.is_character() && pair.kind == PairKind::KillMove && role == PairRole::Second {
        let target = names.next();
        edits.add_object(target.clone(), hkb::event_properties([(Id::name("PairedKillTarget"), None)])?);
        events.enter = Some(target.into());
    }

    let state = names.next();
    edits.add_object(state.clone(), hkb::state_info(event, state_id, generator, events)?);
    Ok(state)
}

fn synchronized_clip<'a>(
    edits: &mut Edits<'a>,
    names: &mut Names<'_>,
    actor: &ActorFiles,
    pair: &'a Pair,
    role: PairRole,
    event: &str,
) -> Result<String, String> {
    let clip = names.next();
    let triggers = names.next();
    let sync = names.next();

    let sent = pair_triggers(edits, names, actor, pair, role)?;
    let clip_name = format!("{event}_Clip");
    let clip_object = hkb::clip_generator(clip_name, &pair.animation, Some(triggers.clone().into()), true)?;
    let sync_object = hkb::synchronized_clip(event.to_owned(), clip.clone(), role)?;

    edits.add_object(triggers, hkb::clip_triggers(sent)?);
    edits.add_object(clip, clip_object);
    edits.add_object(sync.clone(), sync_object);
    Ok(sync)
}

fn pair_triggers<'a>(
    edits: &mut Edits<'a>,
    names: &mut Names<'_>,
    actor: &ActorFiles,
    pair: &'a Pair,
    role: PairRole,
) -> Result<Vec<Trigger<'a>>, String> {
    let ends = pair_ends(actor, pair.kind, role);
    let mut sent = Vec::with_capacity(pair.sends.len().saturating_add(ends.len()).saturating_add(1));

    if pair.kind == PairKind::KillMove {
        let start = if role == PairRole::First { "NPCKillMoveStart" } else { "2_KillMoveStart" };
        sent.push(Trigger::new(0.0, Id::name(start)));
    }

    sent.extend(edits.triggers(&pair.sends, names, |sent| Trigger::new(sent.time, Id::name(&sent.event)))?);
    sent.extend(ends.iter().map(|event| Trigger::new(pair.duration, Id::name(*event))));

    Ok(sent)
}

fn human_generator<'a>(
    edits: &mut Edits<'a>,
    names: &mut Names<'_>,
    event: &str,
    sync: String,
    wildcard: Option<Transition<'a>>,
    kind: PairKind,
) -> Result<Text<'a>, String> {
    let enter = names.next();
    let exit = names.next();

    edits.add_object(enter.clone(), hkb::event_properties([(Id::name("HeadTrackingOff"), None)])?);

    let on_exit = ["HeadTrackingOn", "AnimObjectUnequip"].map(|event| (Id::name(event), None));
    edits.add_object(exit.clone(), hkb::event_properties(on_exit)?);

    let events = StateEvents { enter: Some(enter.into()), exit: Some(exit.into()), transitions: None };

    let wildcards = match wildcard {
        Some(transition) => {
            let name = names.next();
            edits.add_object(name.clone(), hkb::transition_array([transition])?);
            Some(name)
        }
        None => None,
    };

    // Only the inner state controls the head. The outer machine owns the wildcard.
    let pitch = active_machine(edits, names, event, "DisablePitch", sync, events, None)?;
    let synced = active_machine(edits, names, event, "bIsSynced", pitch, StateEvents::default(), wildcards)?;

    if kind != PairKind::KillMove {
        return Ok(synced.into());
    }

    let driven = hkb::animation_driven(|| names.next(), event, synced, Id::name("Is3rdPKillOnly"))?;
    Ok(edits.add_driven(driven))
}

fn active_machine<'a>(
    edits: &mut Edits<'a>,
    names: &mut Names<'_>,
    event: &str,
    variable: &'static str,
    generator: String,
    events: StateEvents<'a>,
    wildcards: Option<String>,
) -> Result<String, String> {
    let state = names.next();
    let machine = names.next();
    let bindings = names.next();

    let of = format!("{event}_{variable}");
    edits.add_object(state.clone(), hkb::state_info(format!("{of}_State"), 0, generator, events)?);
    edits.add_object(bindings.clone(), hkb::variable_bindings([("isActive", Id::name(variable))])?);

    let states = vec![state.into()];
    let machine_object = hkb::state_machine(of, 0, states, wildcards.map(Into::into), Some(bindings.into()))?;
    edits.add_object(machine.clone(), machine_object);

    Ok(machine)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{actors::CHARACTER, hkb::IdMacro, nemesis::Syntax};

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
            event: Id::name("pa_MyHug"),
            to_state_id: 0,
            effect: Some("#0111".into()),
            global: true,
            to_nested_state_id: None,
        };

        let xml = |wildcard| {
            let mut edits = Edits::default();
            let mut names = Names { syntax: Syntax::Nemesis, code: "mymod", next: 0 };
            pair_state(&mut edits, &CHARACTER, &pair, PairRole::First, 7, wildcard, &mut names).unwrap();

            let mut xml = String::new();
            for object in &edits.objects {
                hkb::write_object(&mut xml, object, IdMacro::Standard, 2).unwrap();
            }
            xml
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
