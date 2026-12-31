//! Build state machines for one actor before encoding a patch in the selected syntax.

mod pair;
mod play;

pub(super) use pair::roles;

use super::{Edits, Machine, OfActor, Syntax, Templates};
use crate::{
    Play, Sent,
    actors::ActorFiles,
    hkb::{self, Id, NamedObject, Text, Transition, Trigger},
};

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

// State IDs are shared across actors. Wrapping or saturating could reuse an ID.
struct StateIds(i32);

impl StateIds {
    fn next(&mut self) -> Result<i32, String> {
        let id = self.0;
        self.0 = id.checked_add(1).ok_or("`first_state_id` is too large")?;
        Ok(id)
    }
}

pub(super) struct Builder<'a> {
    names: Names<'a>,
    states: StateIds,
}

impl<'a> Builder<'a> {
    pub(super) fn new(syntax: Syntax, info: &super::ModInfo<'a>) -> Self {
        let names = Names { syntax, code: info.code, next: 0 };
        Self { names, states: StateIds(info.first_state_id) }
    }

    pub(super) fn edits_of<'b>(
        &mut self,
        actor: &'static ActorFiles,
        templates: &Templates,
        additions: &OfActor<'b>,
    ) -> Result<Edits<'b>, String> {
        let mut edits = Edits::default();

        let effect = self.names.next();
        let blend = format!("{}_Blend", self.names.code);
        edits.add_object(effect.clone(), hkb::blending_effect(blend)?);

        for pair in &additions.pairs {
            pair::add_pair(&mut edits, actor, templates, pair, &mut self.names, &mut self.states)?;
        }

        for play in &additions.plays {
            let state_id = self.states.next()?;
            play::add_play(&mut edits, actor, templates, play, &mut self.names, state_id, &effect)?;
        }

        Ok(edits)
    }
}

impl<'a> Edits<'a> {
    /// Those that neither the game nor this mod has yet.
    fn add_events<'e>(&mut self, templates: &Templates, events: impl IntoIterator<Item = &'e str>) {
        for event in events {
            if !templates.has_event(event) && !self.events.iter().any(|known| known == event) {
                self.events.push(event.to_owned());
            }
        }
    }

    /// The triggers that send events, with new objects for their payloads.
    fn triggers(
        &mut self,
        sends: &'a [Sent],
        names: &mut Names<'_>,
        at: impl Fn(&'a Sent) -> Trigger<'a>,
    ) -> Result<Vec<Trigger<'a>>, String> {
        let trigger = |sent: &'a Sent| {
            let Some(text) = &sent.payload else { return Ok(at(sent)) };

            let name = names.next();
            self.add_object(name.clone(), hkb::string_payload(text)?);
            Ok(Trigger { payload: Some(name.into()), ..at(sent) })
        };

        sends.iter().map(trigger).collect()
    }

    /// Adds a state to a state machine, and the wildcard transition to it.
    fn add_state(&mut self, machine: &'static str, state: Text<'a>, transition: Option<Transition<'a>>) {
        if let Some(known) = self.machines.iter_mut().find(|known| known.name == machine) {
            known.states.push(state);
            known.transitions.extend(transition);
        } else {
            let transitions = transition.into_iter().collect();
            self.machines.push(Machine { name: machine, states: vec![state], transitions });
        }
    }

    fn add_object(&mut self, name: String, object: hkx::Object<'a>) {
        self.objects.push(NamedObject::new(name, object));
    }

    /// Keep the outer ID for the state that references this generator.
    fn add_driven(&mut self, driven: hkb::AnimationDriven<'a>) -> Text<'a> {
        let hkb::AnimationDriven { generator, modifier, bindings } = driven;
        let outer = generator.name.clone();

        self.objects.extend([generator, modifier, bindings]);
        outer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_ids_fail_before_reusing_the_last_id() {
        let mut ids = StateIds(i32::MAX - 1);
        assert_eq!(ids.next(), Ok(i32::MAX - 1));
        assert!(ids.next().is_err());
    }
}
