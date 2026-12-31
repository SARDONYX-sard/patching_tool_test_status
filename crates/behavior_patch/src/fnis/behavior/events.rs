//! Event IDs are positions in the serialized event table.

use std::borrow::Cow;

use super::{ActorFiles, Animation, Entry, What};

pub(super) struct Animations<'a> {
    pub basics: Vec<&'a Animation>,
    pub sequences: Vec<&'a Animation>,
}

impl<'a> Animations<'a> {
    pub fn from_entries(entries: &'a [Entry]) -> Self {
        let mut basics = Vec::new();
        let mut sequences = Vec::new();

        for entry in entries {
            let What::Animation(animation) = &entry.what else { continue };

            if animation.kind.is_basic() {
                basics.push(animation);
            } else if animation.kind.is_sequence() {
                sequences.push(animation);
            }
        }

        Self { basics, sequences }
    }

    // FNIS groups events by kind, even when the list interleaves animations.
    pub fn events(&self, actor: &'a ActorFiles) -> Vec<Cow<'a, str>> {
        let mut events = fixed_events(actor.return_event, actor.is_character());

        events.extend(self.basics.iter().map(|animation| Cow::Borrowed(animation.event())));

        let steps = self.sequences.iter().flat_map(|sequence| &sequence.steps);
        events.extend(steps.map(|step| Cow::Borrowed(step.event.as_str())));
        events.extend(self.sequences.iter().map(|sequence| Cow::Owned(format!("{}_DONE", sequence.last()))));

        let sent = self.basics.iter().chain(&self.sequences).flat_map(|animation| &animation.sends);
        events.extend(sent.map(|sent| Cow::Borrowed(sent.event.as_str())));

        events
    }
}

/// The events that each FNIS behavior has first. The first one ends an animation: `$DAE$`.
fn fixed_events(return_event: &str, is_character: bool) -> Vec<Cow<'_, str>> {
    let mut events = vec![
        Cow::Borrowed(return_event),
        Cow::Borrowed("AnimObjectUnequip"),
        Cow::Borrowed("AnimObjLoad"),
        Cow::Borrowed("AnimObjDraw"),
        Cow::Borrowed("HeadTrackingOff"),
        Cow::Borrowed("HeadTrackingOn"),
    ];

    if is_character {
        events.extend([
            Cow::Borrowed("StartAnimatedCamera"),
            Cow::Borrowed("EndAnimatedCamera"),
            Cow::Borrowed("IdleChairSitting"),
            Cow::Borrowed("IdleChairGetUp"),
            Cow::Borrowed("FNISreserve1"),
        ]);
    }

    events
}

/// Indices of the fixed events.
pub(super) const DEFAULT_EVENT: i32 = 0;
pub(super) const ANIM_OBJECT_UNEQUIP: i32 = 1;
pub(super) const ANIM_OBJ_LOAD: i32 = 2;
pub(super) const ANIM_OBJ_DRAW: i32 = 3;
pub(super) const HEAD_TRACKING_OFF: i32 = 4;
pub(super) const HEAD_TRACKING_ON: i32 = 5;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        actors::TROLL,
        fnis::{ListKind, tests::animation},
    };

    #[test]
    fn basics_precede_sequence_steps_even_when_listed_last() {
        let entry = |animation| Entry { comment: String::new(), what: What::Animation(animation) };
        let mut basic = animation(ListKind::Basic, 1);
        basic.steps[0].event = "Idle".into();

        let entries = [entry(animation(ListKind::Sequence, 2)), entry(basic)];
        let events = Animations::from_entries(&entries).events(&TROLL);

        let index = |name| (0..).zip(&events).find(|(_, event)| *event == name).map(|(index, _)| index);
        assert_eq!(index(TROLL.return_event), Some(DEFAULT_EVENT));
        assert_eq!(index("HeadTrackingOn"), Some(HEAD_TRACKING_ON));
        assert_eq!(&events[6..], ["Idle", "Wave", "Wave2", "Wave2_DONE", "Wave_done", "Wave_done"]);
    }
}
