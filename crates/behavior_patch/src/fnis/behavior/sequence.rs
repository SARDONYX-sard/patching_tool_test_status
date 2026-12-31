//! A sequence is one root state. Its nested machine starts at step 1.

use super::{
    Animation, FIRST_SEQUENCE, Graph, IDLE_STATE, Machine, Names, StateEvents, Step, Trigger, animation_driven,
    events::{HEAD_TRACKING_OFF, HEAD_TRACKING_ON},
    hkb, return_trigger, transition,
};

impl Graph<'_> {
    pub(super) fn sequences(
        &self,
        sequences: &[&Animation],
        has_idle: bool,
        names: &mut Names,
        out: &mut String,
    ) -> Machine {
        let mut root = Machine::with_capacity(sequences.len().saturating_add(usize::from(has_idle)));

        if has_idle {
            root.states.push(IDLE_STATE.to_owned());
        }

        for (id, sequence) in (FIRST_SEQUENCE..).zip(sequences) {
            let header = self.write_sequence(out, names, id, sequence);
            root.add(header, transition(self.id(sequence.event()), id, true, Some(1)));
        }

        root
    }

    fn write_sequence(&self, out: &mut String, names: &mut Names, id: i32, sequence: &Animation) -> String {
        let header = names.next();
        let machine = names.next();
        let transitions = names.next();

        let steps = self.write_steps(out, names, sequence, &transitions);
        let event = sequence.event();

        out.push_str(&hkb::transition_array(&transitions, &steps.transitions));
        out.push_str(&hkb::state_machine(&machine, &format!("{event}_StM"), 1, &steps.states, None, None));

        // Keep bAnimationDriven active across the entire sequence.
        let generator = animation_driven(out, names, event, &machine);
        out.push_str(&hkb::state_info(&header, &format!("{event}_SARoot"), id, &generator));

        header
    }

    fn write_steps(&self, out: &mut String, names: &mut Names, sequence: &Animation, transitions: &str) -> Machine {
        let head_off = names.next();
        let head_on = names.next();

        if self.stops_head {
            out.push_str(&hkb::event_properties(&head_off, &[(HEAD_TRACKING_OFF, "null")]));
            out.push_str(&hkb::event_properties(&head_on, &[(HEAD_TRACKING_ON, "null")]));
        }

        let mut steps = Machine::with_capacity(sequence.steps.len());

        for (index, (id, step)) in (1..).zip(&sequence.steps).enumerate() {
            let next = sequence.steps.get(index.saturating_add(1));
            let events = StateEvents {
                enter: (self.stops_head && id == 1).then_some(head_off.as_str()),
                exit: (self.stops_head && next.is_none()).then_some(head_on.as_str()),
                transitions: Some(transitions),
            };

            let state = names.next();
            let clip = names.next();
            let triggers = names.next();

            out.push_str(&hkb::state_info_with(&state, &step.event, id, &clip, &events));

            let sent = self.step_triggers(sequence, next);
            self.write_clip(out, &step.file, &clip, &triggers, &sent);

            steps.add(state, transition(self.id(&step.event), id, false, None));
        }

        steps
    }

    fn step_triggers(&self, sequence: &Animation, next: Option<&Step>) -> Vec<Trigger> {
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

        let middle = graph.step_triggers(&sequence, sequence.steps.last());
        assert_eq!(middle.len(), 1);
        assert_eq!(middle[0].event, "10");

        let last = graph.step_triggers(&sequence, None);
        let events: Vec<_> = last.iter().map(|trigger| trigger.event.as_str()).collect();
        assert_eq!(events, ["0", "11", "12"]);
    }
}
