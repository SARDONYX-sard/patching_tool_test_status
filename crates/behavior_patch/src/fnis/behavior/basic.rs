//! Each basic animation owns a clip and a global transition into its idle state.

use super::{
    Animation, Graph, Id, ListKind, Machine, NamedObject, Names, StateEvents, animation_driven,
    events::{ANIM_OBJ_DRAW, ANIM_OBJ_LOAD, ANIM_OBJECT_UNEQUIP, HEAD_TRACKING_OFF, HEAD_TRACKING_ON},
    hkb, return_trigger, transition,
};

impl Graph<'_> {
    pub(super) fn basics<'a>(
        &self,
        basics: &[&'a Animation],
        names: &mut Names,
        out: &mut Vec<NamedObject<'a>>,
    ) -> Result<Machine<'a>, String> {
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
            let events = self.basic_events(out, object, enter, exit, payload)?;

            let generator = animation_driven(out, names, &step.event, clip.clone())?;
            let state_info = hkb::state_info(step.event.as_str(), state_id, generator, events)?;
            out.push(NamedObject::new(state.clone(), state_info));

            let sent = std::iter::once(return_trigger()).chain(self.sent_triggers(animation)).collect();
            self.add_clip(out, &step.file, clip, triggers, sent)?;

            idle.add(state, transition(self.id(&step.event), state_id, true, None));
        }

        Ok(idle)
    }

    fn basic_events<'a>(
        &self,
        out: &mut Vec<NamedObject<'a>>,
        object: Option<&'a str>,
        enter: String,
        exit: String,
        payload: String,
    ) -> Result<StateEvents<'a>, String> {
        if !self.stops_head && object.is_none() {
            return Ok(StateEvents::default());
        }

        let mut on_enter = Vec::with_capacity(3);
        let mut on_exit = Vec::with_capacity(2);

        if self.stops_head {
            on_enter.push((Id::Index(HEAD_TRACKING_OFF), None));
            on_exit.push((Id::Index(HEAD_TRACKING_ON), None));
        }

        if let Some(object) = object {
            on_enter.push((Id::Index(ANIM_OBJ_LOAD), Some(payload.clone().into())));
            on_enter.push((Id::Index(ANIM_OBJ_DRAW), Some(payload.clone().into())));
            on_exit.push((Id::Index(ANIM_OBJECT_UNEQUIP), None));
            out.push(NamedObject::new(payload, hkb::string_payload(object)?));
        }

        out.push(NamedObject::new(enter.clone(), hkb::event_properties(on_enter)?));
        out.push(NamedObject::new(exit.clone(), hkb::event_properties(on_exit)?));

        Ok(StateEvents { enter: Some(enter.into()), exit: Some(exit.into()), transitions: None })
    }
}
