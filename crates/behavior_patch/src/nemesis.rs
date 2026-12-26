//! Nemesis patches (`Nemesis_Engine/mod/<code>/`), those of its rewrite (`nemesis_engine/mods/<code>/`), and Pandora's
//! patches (`Pandora_Engine/mod/<code>/`).
//!
//! Both make the same edits as FNIS `b`, `pa` and `km`, but into the behaviors of the game directly:
//!
//! ```text
//! <master>  eventNames, eventInfos  += start and done event of each case
//!           root state machine      += a state with a clip (triggers: those of the mod, then back to default)
//!           its wildcards           += start event -> that state (global, as FNIS does)
//!           with a motion: the clip in a generator that sets `bAnimationDriven`
//! <character> animationNames        += the path of the animation
//! animationdatasinglefile            += the clip, with a motion forward (Nemesis, Pandora Nemesis syntax)
//! animationsetdatasinglefile         += the animations of `pa` and `km`, for both actors (see `anim_sets`)
//! ```
//!
//! `pa` and `km` have a state for each actor, in the state machine where the game has its own (see
//! [`ActorFiles::pairs`]). The Idle has the event `pa_<event>` for the first actor, a human; the game sends `<event>` to
//! the second.
//!
//! A Nemesis patch is the whole object of the game, with the added lines between `MOD_CODE` markers. So the
//! objects come from the files of the user, see [`Game`]. One of the rewrite has only the added lines, and the number of
//! the line that they come after: that is counted in the same files.
use std::{collections::BTreeMap, fmt::Write as _};

use crate::{
    Addition, Files, GameFiles, Motion, Pair, PairKind, Play, Sent,
    actors::{ActorFiles, CHARACTER},
    anim_sets::{self, AnimSets},
    hkb::{self, PairRole, StateEvents, Transition, Trigger},
    vanilla::{self, Behavior},
};

/// The mod that is written.
#[derive(Debug, Clone, Copy)]
pub struct ModInfo<'a> {
    /// The name of its folder, in the names of its objects. For Nemesis: 4 to 6 letters and digits.
    pub code: &'a str,
    pub name: &'a str,
    pub author: &'a str,
    /// Of its new states, which count up from it. Not the same for two mods, nor near the numbers of the game
    /// (below 1000): all go into the same state machine, where an id must be there once.
    pub first_state_id: i32,
}

/// The variants of the format of Nemesis patches.
///
/// ```text
///          folder             a behavior                                        its animation data
/// Nemesis  Nemesis_Engine     trollbehavior/ (Nemesis knows it by name)         of Nemesis
/// Pandora  Nemesis_Engine     trollbehavior/                                    of Pandora
/// Ext      Nemesis_EngineExt  meshes/actors/troll/behaviors/trollbehavior.bin/  of Nemesis
/// Nemx     nemesis_engine     meshes/actors/troll/behaviors/trollbehavior.nemx  of its own
/// ```
///
/// and what is in them:
///
/// ```text
///          added lines                                     a new object  the number of an event
/// Nemx     <!-- MOD_CODE_OPEN ~mymod~ --> .. MOD_CODE_CLOSE  #mymod~0      $@EventID[name]$
/// others   <!-- MOD_CODE ~mymod~ OPEN --> .. CLOSE           #mymod$0      $eventID[name]$
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    Nemesis,
    /// That of Pandora for the animation data, which d-merge reads too. Nemesis stops at it (ERR 2004).
    ///
    /// The animation sets stay in that of Nemesis. Pandora has one of its own for them too, a list of
    /// files for all sets of a project (`animationsetdatasinglefile/DefaultMale.txt`) or for one
    /// (`DefaultMale/<set>.txt`), but d-merge does not read it.
    Pandora,
    /// Only d-merge reads it. A behavior or character file has its path, so that any can be patched: see
    /// [`ActorFiles::nemesis_knows_characters`].
    Ext,
    /// The rewrite of Nemesis (2.0) reads only this, and nothing else does. A behavior is one file with all that is
    /// changed in it, at its path, so that any can be patched.
    Nemx,
}

impl Syntax {
    /// The folder with the mods.
    const fn mods(self) -> &'static str {
        match self {
            Self::Nemesis | Self::Pandora => "Nemesis_Engine/mod",
            Self::Ext => "Nemesis_EngineExt/mod",
            Self::Nemx => "nemesis_engine/mods",
        }
    }

    /// Where the patches of a file of an actor are in the mod: a folder with a file for each object, or the one file.
    fn place_of(self, actor: &ActorFiles, file: &str) -> String {
        let whole = |extension| format!("{}.{extension}", actor.path(file.strip_suffix(".hkx").unwrap_or(file)));
        match self {
            Self::Nemesis | Self::Pandora => stem(file).to_owned(),
            Self::Ext => whole("bin"),
            Self::Nemx => whole("nemx"),
        }
    }

    /// The name of the new object `index` of a mod.
    fn object_name(self, code: &str, index: usize) -> String {
        match self {
            Self::Nemesis | Self::Pandora | Self::Ext => format!("#{code}${index}"),
            Self::Nemx => format!("#{code}~{index}"),
        }
    }

    /// `$eventID[name]$`: the patcher writes the number of the event in the merged behavior.
    fn event_id(self, name: &str) -> String {
        match self {
            Self::Nemesis | Self::Pandora | Self::Ext => format!("$eventID[{name}]$"),
            Self::Nemx => format!("$@EventID[{name}]$"),
        }
    }

    fn variable_id(self, name: &str) -> String {
        match self {
            Self::Nemesis | Self::Pandora | Self::Ext => format!("$variableID[{name}]$"),
            Self::Nemx => format!("$@VariableID[{name}]$"),
        }
    }

    /// Lines between the markers of the mod `code`.
    pub(crate) fn marked(self, code: &str, lines: &str) -> String {
        let lines = lines.strip_suffix('\n').unwrap_or(lines);
        match self {
            Self::Nemesis | Self::Pandora | Self::Ext => {
                format!("<!-- MOD_CODE ~{code}~ OPEN -->\n{lines}\n<!-- CLOSE -->\n")
            }
            Self::Nemx => format!("<!-- MOD_CODE_OPEN ~{code}~ -->\n{lines}\n<!-- MOD_CODE_CLOSE -->\n"),
        }
    }

    /// Whether the event of a pair is in its own state machine, and not in the wildcards of the game (`#0725`, `#0789`).
    ///
    /// Nemesis has templates for these two (FNIS `pa` and `km`). In an object of a template it writes the numbers of
    /// `$eventID[...]$` only between its own markers: that of a mod stays as text, and the number becomes 0. That is
    /// `FootLeft`: each step of a human would start the pair.
    fn pair_has_own_wildcard(self, actor: &ActorFiles) -> bool {
        matches!(self, Self::Nemesis) && actor.is_character()
    }

    const fn can_patch_characters(self, actor: &ActorFiles) -> bool {
        matches!(self, Self::Ext | Self::Nemx) || actor.nemesis_knows_characters
    }
}

/// What a mod writes into the behaviors of one kind of actor.
#[derive(Debug, Default)]
struct Edits {
    events: Vec<String>,
    /// Those that get new states.
    machines: Vec<Machine>,
    animations: Vec<String>,
    /// `(name, xml)` of the new objects.
    objects: Vec<(String, String)>,
}

/// A state machine of the game, and what it gets.
#[derive(Debug)]
struct Machine {
    name: &'static str,
    states: Vec<String>,
    /// For its wildcard transitions
    transitions: Vec<Transition>,
}

impl Edits {
    /// Those that neither the game nor this mod has yet.
    fn add_events<'a>(&mut self, templates: &Templates, events: impl IntoIterator<Item = &'a str>) {
        for event in events {
            if !templates.has_event(event) && !self.events.iter().any(|known| known == event) {
                self.events.push(event.to_owned());
            }
        }
    }

    /// The triggers that send events, with new objects for their payloads.
    fn triggers(&mut self, sends: &[Sent], names: &mut Names<'_>, at: impl Fn(&Sent) -> Trigger) -> Vec<Trigger> {
        let trigger = |sent: &Sent| {
            let payload = sent.payload.as_ref().map(|text| {
                let name = names.next();
                self.objects.push((name.clone(), hkb::string_payload(&name, text)));
                name
            });
            Trigger { payload, ..at(sent) }
        };
        sends.iter().map(trigger).collect()
    }

    /// Adds a state to a state machine, and the wildcard transition to it.
    fn add_state(&mut self, machine: &'static str, state: String, transition: Option<Transition>) {
        if let Some(known) = self.machines.iter_mut().find(|known| known.name == machine) {
            known.states.push(state);
            known.transitions.extend(transition);
        } else {
            let transitions = transition.into_iter().collect();
            self.machines.push(Machine { name: machine, states: vec![state], transitions });
        }
    }
}

/// Names of new objects of a mod: `#mymod$0`, `#mymod$1`, ...
struct Names<'a> {
    syntax: Syntax,
    code: &'a str,
    next: usize,
}

impl Names<'_> {
    fn next(&mut self) -> String {
        let name = self.syntax.object_name(self.code, self.next);
        self.next = self.next.saturating_add(1);
        name
    }
}

/// The behaviors of one kind of actor, and the names of the objects that are patched.
#[derive(Debug)]
struct Templates {
    master: Behavior,
    /// `defaultmale`, ...
    characters: Vec<(String, Behavior)>,
    string_data: String,
    graph_data: String,
    character_data: String,
}

impl Templates {
    fn read(files: &GameFiles, actor: &ActorFiles) -> Result<Self, String> {
        let read = |file: &str| Behavior::read(files, &actor.path(file));
        let master = read(actor.master)?;
        let mut characters = Vec::new();
        for character in actor.characters {
            characters.push((stem(character).to_owned(), read(character)?));
        }
        let missing = |what: &str| format!("{}: no {what} in the behaviors", actor.name);
        let string_data =
            master.first_of_class("hkbBehaviorGraphStringData").ok_or_else(|| missing("string data"))?.to_owned();
        let graph_data = master.first_of_class("hkbBehaviorGraphData").ok_or_else(|| missing("graph data"))?.to_owned();
        // The clips end with it: an event that the creature does not know would never end them.
        master
            .index_in(&string_data, "eventNames", actor.return_event)
            .ok_or_else(|| missing(&format!("event `{}`", actor.return_event)))?;
        let character_data = characters
            .first()
            .and_then(|(_, file)| file.first_of_class("hkbCharacterStringData"))
            .ok_or_else(|| missing("character"))?
            .to_owned();
        Ok(Self { master, characters, string_data, graph_data, character_data })
    }

    /// The object with the wildcard transitions of a state machine.
    fn wildcards(&self, machine: &str) -> Result<&str, String> {
        let name = self.master.field(machine, "wildcardTransitions").filter(|name| name.starts_with('#'));
        name.ok_or_else(|| format!("no wildcard transitions of {machine}"))
    }

    fn has_event(&self, event: &str) -> bool {
        self.master.index_in(&self.string_data, "eventNames", event).is_some()
    }
}

/// The files of the game that the patches are made from, of the actors that they are for.
#[derive(Debug)]
pub struct Game {
    templates: BTreeMap<&'static str, Templates>,
    sets: AnimSets,
}

/// `DefaultMale~1` of the animation data is `DefaultMaleData~DefaultMale` in the animation sets.
fn sets_project(project: &str) -> String {
    let project = project.split('~').next().unwrap_or(project);
    format!("{project}Data~{project}")
}

impl Game {
    /// # Errors
    /// A file is missing, or does not have the objects.
    pub fn read(files: &GameFiles, actors: impl IntoIterator<Item = &'static ActorFiles>) -> Result<Self, String> {
        let mut templates = BTreeMap::new();
        for actor in actors {
            if !templates.contains_key(actor.name) {
                templates.insert(actor.name, Templates::read(files, actor)?);
            }
        }
        Ok(Self { templates, sets: AnimSets::read(files)? })
    }

    fn templates(&self, actor: &ActorFiles) -> Result<&Templates, String> {
        self.templates.get(actor.name).ok_or_else(|| format!("the behaviors of {} were not read", actor.name))
    }
}

/// `characters female/defaultfemale.hkx` -> `defaultfemale`
#[must_use]
pub fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".hkx").unwrap_or(name)
}

/// What is added to the files of `actor`. The pairs of a human and a creature are also of the human.
#[derive(Default)]
struct OfActor<'a> {
    plays: Vec<&'a Play>,
    pairs: Vec<&'a Pair>,
}

/// The additions, grouped by the actors whose files they change, in the order of the first of each.
fn by_actor(additions: &[Addition]) -> Vec<(&'static ActorFiles, OfActor<'_>)> {
    fn of<'a, 'b>(
        groups: &'b mut Vec<(&'static ActorFiles, OfActor<'a>)>,
        actor: &'static ActorFiles,
    ) -> &'b mut OfActor<'a> {
        let index = groups.iter().position(|(known, _)| known.name == actor.name).unwrap_or_else(|| {
            groups.push((actor, OfActor::default()));
            groups.len().saturating_sub(1)
        });
        &mut groups[index].1
    }

    let mut groups = Vec::new();
    for addition in additions {
        match addition {
            Addition::Play(play) => of(&mut groups, play.actor).plays.push(play),
            Addition::Pair(pair) => {
                of(&mut groups, pair.second).pairs.push(pair);
                if !pair.second.is_character() {
                    of(&mut groups, &CHARACTER).pairs.push(pair);
                }
            }
        }
    }
    groups
}

/// Which actors of a pair the graph of `actor` plays: the first one is a human, the second may be.
fn roles(actor: &ActorFiles, pair: &Pair) -> &'static [PairRole] {
    match (actor.is_character(), pair.second.is_character()) {
        (true, true) => &[PairRole::First, PairRole::Second],
        (true, false) => &[PairRole::First],
        (false, _) => &[PairRole::Second],
    }
}

fn edits_of(
    actor: &'static ActorFiles,
    templates: &Templates,
    additions: &OfActor<'_>,
    names: &mut Names<'_>,
    first_state: &mut i32,
) -> Result<Edits, String> {
    let syntax = names.syntax;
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
            let state = pair_state(&mut edits, actor, pair, role, state_id, inner, names);
            edits.add_state(machine, state, (!own_wildcard).then(|| transition(state_id)));
            edits.events.push(event);
        }
        edits.add_events(templates, pair.sends.iter().map(|sent| sent.event.as_str()));
        // The draugr knows the events of kill moves, but not `2_PairEnd`.
        for event in roles(actor, pair).iter().flat_map(|&role| pair_ends(actor, pair.kind, role)) {
            edits.add_events(templates, [*event]);
        }
    }

    for play in &additions.plays {
        let [state, clip, triggers] = [names.next(), names.next(), names.next()];
        let state_id = new_state_id()?;

        edits.events.push(play.event.clone());
        edits.add_events(templates, play.sends.iter().map(|sent| sent.event.as_str()));
        let transition = Transition {
            event: syntax.event_id(&play.event),
            to_state_id: state_id,
            effect: effect.clone(),
            global: true,
            to_nested_state_id: None,
        };
        edits.add_state(actor.root_state_machine, state.clone(), play.has_transition.then_some(transition));
        if play.registers {
            edits.animations.push(play.animation.clone());
        }

        let mut generator = clip.clone();
        if play.motion.is_some() {
            let driven = [names.next(), names.next(), names.next()];
            let variable = syntax.variable_id(hkb::ANIMATION_DRIVEN);
            let new = hkb::animation_driven(driven.each_ref().map(String::as_str), &play.event, &clip, &variable);
            edits.objects.extend(driven.iter().cloned().zip(new));
            [generator, ..] = driven;
        }

        let way_back = actor.return_state.map(|to_state_id| {
            let name = names.next();
            let transition = Transition {
                event: syntax.event_id(actor.return_event),
                to_state_id,
                effect: effect.clone(),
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
        edits.objects.push((state.clone(), state_xml));
        edits
            .objects
            .push((clip.clone(), hkb::clip_generator(&clip, &play.clip, &play.animation, Some(&triggers), true)));
        let mut sent = edits.triggers(&play.sends, names, |sent| {
            Trigger::before_end(sent.time - play.duration, syntax.event_id(&sent.event))
        });
        sent.push(Trigger::before_end(-0.05, syntax.event_id(actor.return_event)));
        edits.objects.push((triggers.clone(), hkb::clip_triggers(&triggers, &sent)));
    }
    Ok(edits)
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
    let mut objects = vec![
        (triggers.clone(), hkb::clip_triggers(&triggers, &sent)),
        (clip.clone(), clip_xml),
        (sync.clone(), hkb::synchronized_clip(&sync, &event, &clip, role)),
    ];
    let mut add = |name: &String, xml: String| objects.push((name.clone(), xml));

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
    edits.objects.extend(objects);
    state
}

/// The files of a mod for Nemesis, as they are made.
struct Patches<'a> {
    files: Files,
    /// e.g. `Nemesis_Engine/mod/mymod`
    root: String,
    code: &'a str,
    syntax: Syntax,
}

impl Patches<'_> {
    /// A whole object for the patches at `place`, see [`Syntax::place_of`].
    fn object(&mut self, place: &str, name: &str, xml: &str) {
        let root = &self.root;
        if self.syntax == Syntax::Nemx {
            let all = self.files.entry(format!("{root}/{place}")).or_default();
            all.extend_from_slice(xml.as_bytes());
            all.push(b'\n');
        } else {
            self.files.insert(format!("{root}/{place}/{name}.txt"), xml.as_bytes().to_vec());
        }
    }

    /// `lines` at the end of an array of an object of the game.
    fn append(&mut self, place: &str, behavior: &Behavior, name: &str, field: &str, lines: &str) -> Result<(), String> {
        let object = behavior.object(name).ok_or_else(|| format!("{place}: no object {name}"))?;
        let object = vanilla::nemesis_object(object);
        let block = self.syntax.marked(self.code, lines);

        let is_nemx = self.syntax == Syntax::Nemx;
        let append = if is_nemx { vanilla::nemx_append } else { vanilla::nemesis_append };
        self.object(place, name, &append(&object, field, &block)?);
        Ok(())
    }
}

/// A Nemesis mod: `Nemesis_Engine/mod/<code>/...`, or that of another [`Syntax`]. The additions may be for several kinds of actors.
///
/// # Errors
/// - An object to patch is not in the behaviors of the game.
/// - [`Syntax::Nemx`]: an animation of the game has a [`Play::motion`]. The number of a motion is that of its animation,
///   so there would be two of that number.
pub fn nemesis_mod(info: &ModInfo<'_>, additions: &[Addition], game: &Game, syntax: Syntax) -> Result<Files, String> {
    let code = info.code;
    let mut patches = Patches { files: Files::new(), root: format!("{}/{code}", syntax.mods()), code, syntax };
    patches.files.insert(format!("{}/info.ini", patches.root), info_ini(info).into_bytes());

    let mut names = Names { syntax, code, next: 0 };
    let mut first_state = info.first_state_id;
    for (actor, additions) in by_actor(additions) {
        let templates = game.templates(actor)?;
        let edits = edits_of(actor, templates, &additions, &mut names, &mut first_state)?;
        add_behavior(&mut patches, actor, templates, &edits)?;

        if !edits.animations.is_empty() && syntax.can_patch_characters(actor) {
            let paths = hkb::strings(&edits.animations, 4);
            for (file, (_, behavior)) in actor.characters.iter().zip(&templates.characters) {
                let place = syntax.place_of(actor, file);
                patches.append(&place, behavior, &templates.character_data, "animationNames", &paths)?;
            }
        }
        add_anim_data(&mut patches, actor, &additions.plays)?;
        add_anim_sets(&mut patches, actor, &additions.pairs, &game.sets)?;
    }
    Ok(patches.files)
}

/// The events, states, transitions and new objects, in the master of an actor.
fn add_behavior(
    patches: &mut Patches<'_>,
    actor: &ActorFiles,
    templates: &Templates,
    edits: &Edits,
) -> Result<(), String> {
    let (master, place) = (&templates.master, patches.syntax.place_of(actor, actor.master));

    let events = hkb::strings(&edits.events, 4);
    patches.append(&place, master, &templates.string_data, "eventNames", &events)?;
    let infos = hkb::event_infos(edits.events.len(), 4);
    patches.append(&place, master, &templates.graph_data, "eventInfos", &infos)?;

    for Machine { name: machine, states, transitions } in &edits.machines {
        let states = states.iter().fold(String::new(), |mut out, state| {
            let _ = writeln!(out, "\t\t\t\t{state}");
            out
        });
        patches.append(&place, master, machine, "states", &states)?;

        if !transitions.is_empty() {
            let transitions: String = transitions.iter().map(hkb::transition).collect();
            patches.append(&place, master, templates.wildcards(machine)?, "transitions", &transitions)?;
        }
    }
    for (name, xml) in &edits.objects {
        patches.object(&place, name, xml);
    }
    Ok(())
}

/// The clips with a motion.
///
/// ```text
/// Syntax::Nemesis, Ext   animationdatasinglefile/DefaultMale~1/<clip>~mymod$0.txt, mymod$0.txt
/// Syntax::Pandora        animationdatasinglefile/DefaultMale/<clip>.txt (the id is in it), mymod$0.txt
/// Syntax::Nemx           meshes/animationdatasinglefile/DefaultMale.txt~1.txt/<clip>~mymod$0.txt, mymod$0.txt
/// ```
///
/// The second `.txt` of [`Syntax::Nemx`]: that Nemesis cuts what is after the last dot off, also of a folder. It says
/// nothing about `DefaultMale.txt~1`, but leaves its files out, and it crashes at `DefaultMale~1`.
///
/// The number of a clip and of its motion is that of its animation in `animationNames`, in the files of the game.
/// Patchers write any that is free for `mymod$0`; only the rewritten Nemesis wants a number, and has a macro for it.
fn add_anim_data(patches: &mut Patches<'_>, actor: &ActorFiles, plays: &[&Play]) -> Result<(), String> {
    let Patches { root, code, syntax, .. } = patches;
    let with_motion = plays.iter().filter_map(|play| Some((play, play.motion.as_ref()?)));
    for (index, (play, motion)) in with_motion.enumerate() {
        let file_id = format!("{code}${index}");
        if *syntax == Syntax::Nemx && !play.registers {
            return Err(format!("{}: `{}` is of the game, and has a motion already", play.event, play.animation));
        }

        for (project, character) in actor.anim_data.iter().zip(actor.characters) {
            let name = project.split('~').next().unwrap_or(project);
            let (folder, clip_file) = match syntax {
                Syntax::Pandora => (format!("animationdatasinglefile/{name}"), play.clip.clone()),
                Syntax::Nemesis | Syntax::Ext => {
                    (format!("animationdatasinglefile/{project}"), format!("{}~{file_id}", play.clip))
                }
                Syntax::Nemx => {
                    let project = project.replace('~', ".txt~");
                    (format!("meshes/animationdatasinglefile/{project}.txt"), format!("{}~{file_id}", play.clip))
                }
            };
            let clip_id = match syntax {
                Syntax::Nemx => animation_order(&actor.path(character), &play.animation),
                Syntax::Nemesis | Syntax::Pandora | Syntax::Ext => file_id.clone(),
            };
            let clip = format!("{}\n{clip_id}\n1\n0\n0\n0\n", play.clip);
            let motion = format!("{clip_id}\n{}\n{}", play.duration, motion_lines(motion));
            patches.files.insert(format!("{root}/{folder}/{clip_file}.txt"), clip.into_bytes());
            patches.files.insert(format!("{root}/{folder}/{file_id}.txt"), motion.into_bytes());
        }
    }
    Ok(())
}

/// The macro of the rewritten Nemesis for the index of an animation in the `animationNames` of a character file.
fn animation_order(character: &str, animation: &str) -> String {
    format!("$@AnimationOrder[{}][{animation}]$", character.replace('/', "\\"))
}

/// The number of moves and the moves, `<time> <x> <y> <z>`; the same of the turns, as quaternions.
fn motion_lines(motion: &Motion) -> String {
    let mut out = format!("{}\n", motion.moves.len());
    for (time, [x, y, z]) in &motion.moves {
        let _ = writeln!(out, "{time} {x} {y} {z}");
    }
    let _ = writeln!(out, "{}", motion.turns.len());
    for (time, degrees) in &motion.turns {
        let _ = writeln!(out, "{time} {}", crate::quaternion(*degrees));
    }
    out
}

/// The animations of pairs in the sets of an actor: see [`anim_sets`].
fn add_anim_sets(
    patches: &mut Patches<'_>,
    actor: &ActorFiles,
    pairs: &[&Pair],
    sets: &AnimSets,
) -> Result<(), String> {
    let Patches { files, root, code, syntax } = patches;
    let is_nemx = *syntax == Syntax::Nemx;
    let Some(place) = actor.pairs.filter(|_| !pairs.is_empty()) else { return Ok(()) };

    for project in actor.anim_data {
        let project = sets_project(project);
        let folder = if is_nemx {
            format!("{root}/meshes/animationsetdatasinglefile/{project}.txt")
        } else {
            format!("{root}/animationsetdatasinglefile/{project}")
        };

        if let Some(set) = place.set {
            let animations: Vec<String> = pairs.iter().map(|pair| pair.animation.clone()).collect();
            let mark = |lines: &str| syntax.marked(code, lines);
            let text = sets.with_files(&project, set, actor.folder, &animations, mark)?;
            files.insert(format!("{folder}/{set}.txt"), text.into_bytes());
            continue;
        }

        let mut names = Vec::new();
        for pair in pairs {
            for &role in roles(actor, pair) {
                let event = pair.event_of(role);
                let set = anim_sets::new_set(&event, actor.folder, &pair.animation);
                let prefix = if is_nemx { String::new() } else { format!("{code}$") };
                files.insert(format!("{folder}/{prefix}{event}.txt"), set.into_bytes());
                names.push(event);
            }
        }
        if !is_nemx {
            files.insert(format!("{folder}/$header$.txt"), sets.header(&project, code, &names)?.into_bytes());
        }
    }
    Ok(())
}

fn info_ini(info: &ModInfo<'_>) -> String {
    format!("name={}\nauthor={}\nsite=null\nauto=null\n", info.name, info.author)
}

/// A mod of Pandora: `Pandora_Engine/mod/<code>/info.xml` and `patches/<behavior>.xml`.
///
/// The same edits as [`nemesis_mod`], as `Append` of elements to the arrays, and `Insert` of the new objects.
/// Without the animation data: [`Play::motion`] is not written.
///
/// # Errors
/// - An object to patch is not in the behaviors of the game.
/// - There is an [`Addition::Pair`]. The game plays it only if it is in an animation set, and those are not written
///   in this format.
pub fn pandora_mod(info: &ModInfo<'_>, additions: &[Addition], game: &Game) -> Result<Files, String> {
    let ModInfo { code, name, author, .. } = *info;
    if let Some(pair) = additions.iter().find_map(|one| if let Addition::Pair(pair) = one { Some(pair) } else { None })
    {
        return Err(format!("{}: a patch of Pandora cannot have pairs, use `nemesis_mod`", pair.event));
    }
    let escape = |text: &str| text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (name, author) = (escape(name), escape(author));
    let mut files = Files::new();
    let root = format!("Pandora_Engine/mod/{code}");
    let info_xml = format!(
        "<mod code=\"{code}\">\n\t<name>{name}</name>\n\t<author>{author}</author>\n\t<site>null</site>\n</mod>\n"
    );
    files.insert(format!("{root}/info.xml"), info_xml.into_bytes());

    let mut names = Names { syntax: Syntax::Pandora, code, next: 0 };
    let mut first_state = info.first_state_id;
    for (actor, additions) in by_actor(additions) {
        let templates = game.templates(actor)?;
        let edits = edits_of(actor, templates, &additions, &mut names, &mut first_state)?;

        let mut patch = String::from("<patch>\n");
        let mut append = |path: String, body: String| {
            let _ = write!(patch, "\t<Append path=\"{path}\">\n{body}\t</Append>\n");
        };
        append(format!("{}/eventNames", templates.string_data), hkb::strings(&edits.events, 2));
        append(format!("{}/eventInfos", templates.graph_data), hkb::event_infos(edits.events.len(), 2));
        for Machine { name, transitions, .. } in &edits.machines {
            let transitions: String = transitions.iter().map(|one| shift(&hkb::transition(one), 2)).collect();
            if !transitions.is_empty() {
                append(format!("{}/transitions", templates.wildcards(name)?), transitions);
            }
        }
        for Machine { name, states, .. } in &edits.machines {
            let _ = writeln!(patch, "\t<Append path=\"{name}/states\">{}</Append>", states.join(" "));
        }
        patch.push_str("\t<Insert path=\"\">\n");
        for (_, xml) in &edits.objects {
            patch.push_str(&shift(xml, -1));
        }
        patch.push_str("\t</Insert>\n</patch>\n");
        files.insert(format!("{root}/patches/{}.xml", stem(actor.master)), patch.into_bytes());

        if !edits.animations.is_empty() {
            for (character, _) in &templates.characters {
                let body = hkb::strings(&edits.animations, 2);
                let patch = format!(
                    "<patch>\n\t<Append path=\"{}/animationNames\">\n{body}\t</Append>\n</patch>\n",
                    templates.character_data
                );
                files.insert(format!("{root}/patches/{character}.xml"), patch.into_bytes());
            }
        }
    }
    Ok(files)
}

/// Lines with `by` tabs more (or fewer) in front.
fn shift(text: &str, by: isize) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        if let 0.. = by {
            out.push_str(&"\t".repeat(by.unsigned_abs()));
            out.push_str(line);
        } else {
            let mut line = line;
            for _ in 0..by.unsigned_abs() {
                line = line.strip_prefix('\t').unwrap_or(line);
            }
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_of_the_patched_files() {
        let troll = &crate::actors::TROLL;
        assert_eq!(Syntax::Nemesis.place_of(troll, troll.master), "trollbehavior");
        assert_eq!(Syntax::Ext.place_of(troll, "characters/troll.hkx"), "meshes/actors/troll/characters/troll.bin");
        let place = "meshes/actors/troll/behaviors/trollbehavior.nemx";
        assert_eq!(Syntax::Nemx.place_of(troll, troll.master), place);
        assert!(Syntax::Ext.can_patch_characters(troll) && !Syntax::Pandora.can_patch_characters(troll));
    }

    #[test]
    fn a_motion_as_lines() {
        let motion = Motion { moves: vec![(1.25, [0.0, 60.0, 0.0]), (3.0, [0.0; 3])], turns: vec![(3.0, 0.0)] };
        assert_eq!(motion_lines(&motion), "2\n1.25 0 60 0\n3 0 0 0\n1\n3 0 0 0 1\n");
    }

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

    #[test]
    fn the_human_of_a_pair_with_a_creature_plays_the_first_actor() {
        let pair = Pair {
            second: &crate::actors::DRAUGR,
            kind: PairKind::KillMove,
            event: "MyKill".to_owned(),
            animation: r"Animations\MyMod\kill.hkx".to_owned(),
            duration: 2.0,
            sends: Vec::new(),
        };
        let additions = [Addition::Pair(pair.clone())];
        let groups = by_actor(&additions);
        assert_eq!(groups.iter().map(|(actor, _)| actor.name).collect::<Vec<_>>(), ["draugr", "character"]);
        assert_eq!(roles(&CHARACTER, &pair), [PairRole::First]);
        assert_eq!(pair.event_of(PairRole::First), "pa_MyKill");

        // Pandora's format has no place for the animation sets: not a patch that does nothing.
        let info = ModInfo { code: "mymod", name: "My Mod", author: "me", first_state_id: 1 };
        let game = Game { templates: BTreeMap::new(), sets: AnimSets::default() };
        assert!(pandora_mod(&info, &additions, &game).unwrap_err().contains("MyKill"));
    }
}
