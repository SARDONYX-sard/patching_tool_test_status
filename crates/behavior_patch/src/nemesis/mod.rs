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

mod animation;
mod edits;
mod game;
mod pandora;
mod patches;
mod syntax;

use animation::{add_anim_data, add_anim_sets};
pub use game::Game;
use game::Templates;
pub use pandora::pandora_mod;
use patches::Patches;
pub use syntax::{Syntax, stem};

use crate::{
    Addition, Files, Pair, Play,
    actors::{ActorFiles, CHARACTER},
    hkb::{NamedObject, Text, Transition},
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

/// A Nemesis mod: `Nemesis_Engine/mod/<code>/...`, or that of another [`Syntax`]. The additions may be for several kinds of actors.
///
/// # Errors
/// - An object to patch is not in the behaviors of the game.
/// - [`Syntax::Nemx`]: an animation of the game has a [`Play::motion`]. The number of a motion is that of its animation,
///   so there would be two of that number.
pub fn nemesis_mod(info: &ModInfo<'_>, additions: &[Addition], game: &Game, syntax: Syntax) -> Result<Files, String> {
    let mut patches = Patches::new(info, syntax);
    let mut builder = edits::Builder::new(syntax, info);

    for (actor, additions) in by_actor(additions) {
        let templates = game.templates(actor)?;
        let edits = builder.edits_of(actor, templates, &additions)?;

        patches.add_actor(actor, templates, edits)?;

        add_anim_data(&mut patches, actor, &additions.plays)?;
        add_anim_sets(&mut patches, actor, &additions.pairs, &game.sets)?;
    }

    Ok(patches.files)
}

/// What a mod writes into the behaviors of one kind of actor.
#[derive(Debug, Default)]
struct Edits<'a> {
    events: Vec<String>,
    /// Those that get new states.
    machines: Vec<Machine<'a>>,
    animations: Vec<String>,
    /// The new ones. They may point to those of the game.
    objects: Vec<NamedObject<'a>>,
}

/// A state machine of the game, and what it gets.
#[derive(Debug)]
struct Machine<'a> {
    name: &'static str,
    states: Vec<Text<'a>>,
    /// For its wildcard transitions
    transitions: Vec<Transition<'a>>,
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{edits::roles, *};
    use crate::{PairKind, anim_sets::AnimSets, hkb::PairRole};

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
