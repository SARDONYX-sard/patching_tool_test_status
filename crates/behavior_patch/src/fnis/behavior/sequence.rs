//! A sequence is one root state. Its nested machine starts at step 1.

use super::{
    Animation, FIRST_SEQUENCE, Graph, IDLE_STATE, Id, Machine, NamedObject, Names, StateEvents, Step, Trigger,
    animation_driven,
    events::{HEAD_TRACKING_OFF, HEAD_TRACKING_ON},
    hkb, return_trigger, transition,
};

impl Graph<'_> {
    pub(super) fn sequences<'a>(
        &self,
        sequences: &[&'a Animation],
        has_idle: bool,
        names: &mut Names,
        out: &mut Vec<NamedObject<'a>>,
    ) -> Result<Machine<'a>, String> {
        let mut root = Machine::with_capacity(sequences.len().saturating_add(usize::from(has_idle)));

        if has_idle {
            root.states.push(IDLE_STATE.into());
        }

        for (id, sequence) in (FIRST_SEQUENCE..).zip(sequences) {
            let header = self.add_sequence(out, names, id, sequence)?;
            root.add(header, transition(self.id(sequence.event()), id, true, Some(1)));
        }

        Ok(root)
    }

    fn add_sequence<'a>(
        &self,
        out: &mut Vec<NamedObject<'a>>,
        names: &mut Names,
        id: i32,
        sequence: &'a Animation,
    ) -> Result<String, String> {
        let header = names.next();
        let machine = names.next();
        let transitions = names.next();

        let steps = self.add_steps(out, names, sequence, &transitions)?;
        let event = sequence.event();

        out.push(NamedObject::new(transitions, hkb::transition_array(steps.transitions)?));
        let nested = hkb::state_machine(format!("{event}_StM"), 1, steps.states, None, None)?;
        out.push(NamedObject::new(machine.clone(), nested));

        // Keep bAnimationDriven active across the entire sequence.
        let generator = animation_driven(out, names, event, machine)?;
        let state = hkb::state_info(format!("{event}_SARoot"), id, generator, StateEvents::default())?;
        out.push(NamedObject::new(header.clone(), state));

        Ok(header)
    }

    fn add_steps<'a>(
        &self,
        out: &mut Vec<NamedObject<'a>>,
        names: &mut Names,
        sequence: &'a Animation,
        transitions: &str,
    ) -> Result<Machine<'a>, String> {
        let head_off = names.next();
        let head_on = names.next();

        if self.stops_head {
            let off = hkb::event_properties([(Id::Index(HEAD_TRACKING_OFF), None)])?;
            let on = hkb::event_properties([(Id::Index(HEAD_TRACKING_ON), None)])?;
            out.push(NamedObject::new(head_off.clone(), off));
            out.push(NamedObject::new(head_on.clone(), on));
        }

        let mut steps = Machine::with_capacity(sequence.steps.len());

        for (index, (id, step)) in (1..).zip(&sequence.steps).enumerate() {
            let next = sequence.steps.get(index.saturating_add(1));
            let events = StateEvents {
                enter: (self.stops_head && id == 1).then(|| head_off.clone().into()),
                exit: (self.stops_head && next.is_none()).then(|| head_on.clone().into()),
                transitions: Some(transitions.to_owned().into()),
            };

            let state = names.next();
            let clip = names.next();
            let triggers = names.next();

            let state_info = hkb::state_info(step.event.as_str(), id, clip.clone(), events)?;
            out.push(NamedObject::new(state.clone(), state_info));

            let sent = self.step_triggers(sequence, next);
            self.add_clip(out, &step.file, clip, triggers, sent)?;

            steps.add(state, transition(self.id(&step.event), id, false, None));
        }

        Ok(steps)
    }

    fn step_triggers<'a>(&self, sequence: &Animation, next: Option<&Step>) -> Vec<Trigger<'a>> {
        let before_end = |event: &str| Trigger::before_end(-0.3, self.id(event));

        if let Some(next) = next {
            return vec![before_end(&next.event)];
        }

        let done = before_end(&format!("{}_DONE", sequence.last()));
        [return_trigger(), done].into_iter().chain(self.sent_triggers(sequence)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_last_step_returns_and_sends_completion_events() {
        let sequence = crate::fnis::tests::animation(crate::fnis::ListKind::Sequence, 2);
        let index = [("Wave2", 10), ("Wave2_DONE", 11), ("Wave_done", 12)].into();
        let graph = Graph { namespace: "Test", stops_head: true, index };

        let events = |next| graph.step_triggers(&sequence, next).into_iter().map(|sent| sent.event).collect::<Vec<_>>();
        assert_eq!(events(sequence.steps.last()), [Id::Index(10)]);
        assert_eq!(events(None), [0, 11, 12].map(Id::Index));
    }
}
