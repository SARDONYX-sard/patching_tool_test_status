//! Build state machines for one actor before encoding a patch in the selected syntax.

mod pair;
mod play;

pub(super) use pair::roles;

use super::{Edits, Machine, OfActor, Syntax, Templates};
use crate::{
    Play, Sent,
    actors::ActorFiles,
    hkb::{self, Transition, Trigger},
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

    pub(super) fn edits_of(
        &mut self,
        actor: &ActorFiles,
        templates: &Templates,
        additions: &OfActor<'_>,
    ) -> Result<Edits, String> {
        let mut edits = Edits::default();

        let effect = self.names.next();
        let blend = format!("{}_Blend", self.names.code);
        edits.add_object(&effect, hkb::blending_effect(&effect, &blend));

        for pair in &additions.pairs {
            pair::add_pair(&mut edits, actor, templates, pair, &mut self.names, &mut self.states)?;
        }

        for play in &additions.plays {
            let state_id = self.states.next()?;
            play::add_play(&mut edits, actor, templates, play, &mut self.names, state_id, &effect);
        }

        Ok(edits)
    }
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

    fn add_object(&mut self, name: &str, xml: String) {
        self.objects.push((name.to_owned(), xml));
    }

    /// Keep the outer ID for the state that references this generator.
    fn add_driven(&mut self, driven: hkb::AnimationDriven) -> String {
        let hkb::AnimationDriven { generator, modifier, bindings } = driven;

        self.add_object(&generator.name, generator.xml);
        self.objects.push((modifier.name, modifier.xml));
        self.objects.push((bindings.name, bindings.xml));

        generator.name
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
