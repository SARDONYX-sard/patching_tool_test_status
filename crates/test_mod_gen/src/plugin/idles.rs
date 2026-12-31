//! Idle conditions and furniture records.
use super::{Bytes, Case, Furniture, Xml, vanilla};

/// A condition of an Idle (`CTDA`): `function(first, second) <operator> value`, on the actor or on its target.
struct Condition {
    /// `==` 0x00, `>=` 0x60, `<=` 0xA0
    operator: u8,
    value: f32,
    function: u16,
    first: u32,
    second: u32,
    /// Run on the target (the furniture), not on the actor.
    on_target: bool,
}

impl Condition {
    const GET_SITTING: u16 = 159;
    const HAS_KEYWORD: u16 = 560;
    /// `IsFurnitureAnimType(1)`: is it to sit on?
    const FURNITURE_ANIM_TYPE: u16 = 613;
    /// Is the actor to be there at once, as when a cell is loaded?
    const INSTANT: u16 = 631;

    const fn new(function: u16, value: f32) -> Self {
        Self { operator: 0x00, value, function, first: 0, second: 0, on_target: false }
    }

    fn bytes(&self) -> Vec<u8> {
        let head = Bytes::default().u8(self.operator).zeros(3).f32(self.value).u16(self.function).u16(0);
        head.u32(self.first).u32(self.second).u32(u32::from(self.on_target)).u32(0).i32(-1).0
    }
}

/// Where an Idle is in the tree of the Idles. `(0, 0)`: nowhere, so the AI never picks it by itself.
#[derive(Clone, Copy, Default)]
struct Place {
    parent: u32,
    previous: u32,
}

/// An Idle of `0_master`. `event`: none for one that only holds others.
fn idle(xml: &mut Xml<'_>, id: u32, name: &str, event: Option<&str>, place: Place, data: [u8; 6], when: &[Condition]) {
    xml.open_record("IDLE", id, 0);
    xml.text("EDID", &format!("PTSF_Idle_{name}"));
    for condition in when {
        xml.data("CTDA", &condition.bytes());
    }
    xml.text("DNAM", "Actors\\Character\\Behaviors\\0_Master.hkx");
    if let Some(event) = event {
        xml.text("ENAM", event);
    }
    xml.data("ANAM", &Bytes::default().u32(place.parent).u32(place.previous).0);
    // loop min, loop max, flags, animation group section, replay delay
    xml.data("DATA", &data);
    xml.close("record");
}

/// The Idle that starts an animation for two: `PlayIdleWithTarget` of the first actor, a human.
///
/// As `pa_HugA` of the game, in all of its fields. FNIS makes two states of a line: `pa_<event>` for the
/// first actor and `<event>` for the second. The Idle has the event of the first; the game sends the other,
/// without `pa_`, to the target.
pub(super) fn pair_idle(xml: &mut Xml<'_>, case: &Case, id: u32) {
    let event = format!("pa_{}", case.start_event());
    idle(xml, id, &case.start_event(), Some(&event), Place::default(), [0, 0, 1, 0x43, 0, 0], &[]);
}

/// A furniture of its own for `fu` and `fuo`: a chair that only the Idles of the case are for.
///
/// ```text
/// ActivateRootChar (of the game: what an actor does when it uses something)
/// Chair              the furniture is to sit on
///   IdleJarlChair, ...
///   PTSF_Idle_PTSF_Fnis_fu_Root   the furniture has the keyword of the case, and is to sit on
///     .._Instant  PTSF_Fnis_fu    the actor is to sit at once
///     .._Enter    PTSF_Fnis_fu    it goes to sit
///     .._Exit     PTSF_Fnis_fu3   it sits, or wants to get up
/// ```
///
/// `Instant` is not the loop (`PTSF_Fnis_fu2`): FNIS sends `IdleChairSitting` only as the first animation is
/// left. An actor that starts with the loop does not sit for the game (`GetSitting` stays 0).
pub(super) fn furniture_idles(xml: &mut Xml<'_>, case: &Case, furniture: &Furniture) {
    let name = |part: &str| format!("{}_{part}", case.start_event());
    let [root, instant, enter, exit] = furniture.idles;
    let sitting = |operator, value| Condition { operator, ..Condition::new(Condition::GET_SITTING, value) };
    let is_instant = |value| Condition::new(Condition::INSTANT, value);
    let none = [0; 6];

    let of_case =
        Condition { first: furniture.keyword, on_target: true, ..Condition::new(Condition::HAS_KEYWORD, 1.0) };
    let to_sit_on = Condition { first: 1, ..Condition::new(Condition::FURNITURE_ANIM_TYPE, 1.0) };
    let place = Place { parent: vanilla::IDLE_CHAIR, previous: furniture.previous_root };
    idle(xml, root, &name("Root"), None, place, none, &[of_case, to_sit_on]);

    let after = |previous| Place { parent: root, previous };
    idle(xml, instant, &name("Instant"), Some(&case.step_event(0)), after(0), none, &[is_instant(1.0)]);
    let to_enter = [is_instant(0.0), sitting(0x00, 2.0)];
    idle(xml, enter, &name("Enter"), Some(&case.step_event(0)), after(instant), none, &to_enter);
    let to_exit = [sitting(0x60, 3.0), sitting(0xA0, 4.0)];
    idle(xml, exit, &name("Exit"), Some(&case.step_event(2)), after(enter), none, &to_exit);
}

/// The chair of the game, with other keywords: `FurnitureSpecial` keeps the Idles of the chairs away.
pub(super) fn furniture_record(xml: &mut Xml<'_>, case: &Case, base: u32, furniture: &Furniture) {
    xml.open_record("FURN", base, 0);
    xml.text("EDID", &format!("PTSF_Furniture_{}", case.kind.name()));
    xml.data("OBND", &Bytes::default().i16(-32).i16(-20).i16(0).i16(32).i16(73).i16(98).0);
    xml.text("FULL", &format!("Furniture of FNIS {}", case.kind.name()));
    xml.text("MODL", "Furniture\\Common\\CommonChair01.nif");
    let keywords = [vanilla::FURNITURE_SPECIAL, furniture.keyword, vanilla::RACE_TO_SCALE];
    xml.data("KSIZ", &3_u32.to_le_bytes());
    xml.data("KWDA", &keywords.map(u32::to_le_bytes).concat());
    xml.data("PNAM", &[0; 4]);
    xml.data("FNAM", &[0; 2]);
    xml.data("KNAM", &vanilla::ACTOR_TYPE_NPC.to_le_bytes());
    // As `CommonChair01`: the first marker, to sit on; no workbench; entered from the front and the sides
    xml.data("MNAM", &0x4000_0001_u32.to_le_bytes());
    xml.data("WBDT", &[0x00, 0xff]);
    xml.data("FNPR", &Bytes::default().u16(1).u16(0x0d).0);
    xml.close("record");
}

#[cfg(test)]
mod tests {
    use super::*;
    /// As those of a furniture that works in the game.
    #[test]
    fn conditions_are_32_bytes() {
        let keyword = Condition { first: 0x0100_0801, on_target: true, ..Condition::new(Condition::HAS_KEYWORD, 1.0) };
        let bytes = keyword.bytes();
        assert_eq!(bytes.len(), 32);
        assert_eq!(bytes[..16], [0, 0, 0, 0, 0, 0, 0x80, 0x3f, 0x30, 2, 0, 0, 1, 8, 0, 1]);
        assert_eq!(bytes[16..], [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff]);
    }
}
