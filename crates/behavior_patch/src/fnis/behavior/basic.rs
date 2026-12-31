//! Each basic animation owns a clip and a global transition into its idle state.

use super::{
    Animation, Graph, ListKind, Machine, Names, StateEvents, animation_driven,
    events::{ANIM_OBJ_DRAW, ANIM_OBJ_LOAD, ANIM_OBJECT_UNEQUIP, HEAD_TRACKING_OFF, HEAD_TRACKING_ON},
    hkb, return_trigger, transition,
};

impl Graph<'_> {
    pub(super) fn basics(&self, basics: &[&Animation], names: &mut Names, out: &mut String) -> Machine {
        let mut idle = Machine::with_capacity(basics.len());

        for (state_id, animation) in (0..).zip(basics) {
            let Some(step) = animation.steps.first() else { continue };

            let state = names.next();
            let clip = names.next();
            let triggers = names.next();

            // Reserve these IDs even when the actor has no entry or exit events.
            let enter = names.next();
            let exit = names.next();
            let payload = names.next();

            let object = step.object.as_deref().filter(|_| animation.kind == ListKind::Object);
            let events = self.basic_events(out, object, &enter, &exit, &payload);

            let generator = animation_driven(out, names, &step.event, &clip);
            out.push_str(&hkb::state_info_with(&state, &step.event, state_id, &generator, &events));

            let sent: Vec<_> = std::iter::once(return_trigger()).chain(self.sent_triggers(animation)).collect();
            self.write_clip(out, &step.file, &clip, &triggers, &sent);

            idle.add(state, transition(self.id(&step.event), state_id, true, None));
        }

        idle
    }

    fn basic_events<'a>(
        &self,
        out: &mut String,
        object: Option<&str>,
        enter: &'a str,
        exit: &'a str,
        payload: &str,
    ) -> StateEvents<'a> {
        if !self.stops_head && object.is_none() {
            return StateEvents::default();
        }

        let mut on_enter = Vec::with_capacity(3);
        let mut on_exit = Vec::with_capacity(2);

        if self.stops_head {
            on_enter.push((HEAD_TRACKING_OFF, "null"));
            on_exit.push((HEAD_TRACKING_ON, "null"));
        }

        if let Some(object) = object {
            out.push_str(&hkb::string_payload(payload, object));
            on_enter.extend([(ANIM_OBJ_LOAD, payload), (ANIM_OBJ_DRAW, payload)]);
            on_exit.push((ANIM_OBJECT_UNEQUIP, "null"));
        }

        out.push_str(&hkb::event_properties(enter, &on_enter));
        out.push_str(&hkb::event_properties(exit, &on_exit));

        StateEvents { enter: Some(enter), exit: Some(exit), transitions: None }
    }
}
