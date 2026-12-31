//! Allocate form IDs in row order and position actors, chains and floor tiles.
use super::{
    CHARACTER, Case, Chain, FNIS_OF_ALL, Furniture, Kind, Pair, ROWS, Row, Seat, Template, Test, TestActor,
    second_actor_forward, vanilla,
};

/// The rows, one behind the other. In a row, one actor for each species and template with all its cases, or one
/// for each case where they are tested one by one.
pub(super) fn layout<'a>(cases: &'a [Case], new_id: &mut impl FnMut() -> u32) -> Vec<Row<'a>> {
    const FIRST_ROW: f32 = 300.0;
    const BETWEEN_ROWS: f32 = 700.0;
    let mut rows = Vec::new();
    let mut y = FIRST_ROW;
    let mut previous_root = vanilla::IDLE_JARL_CHAIR;
    for kind in &ROWS {
        let mut actors = Vec::new();
        let mut x = 0.0;
        for (cases, template) in actors_of(cases.iter().filter(|case| (kind.has)(case))) {
            let case = cases[0];
            // Large creatures need more room.
            let half = if case.species.files.is_character() { 100.0 } else { 175.0 };
            x += half;
            let (base, reference) = (new_id(), new_id());
            let pair = case.kind.is_paired().then(|| Pair {
                template,
                base: new_id(),
                reference: new_id(),
                idle: new_id(),
                forward: second_actor_forward(case.species),
            });
            // The first actor of a pair is a human, also with a creature.
            let template = if pair.is_some() { &CHARACTER.actors[0] } else { template };
            let seat = seat_for(case.kind.test(), new_id, &mut previous_root);
            actors.push(TestActor { row: kind, cases, template, base, reference, position: [x, y, 0.0], pair, seat });
            x += half;
        }
        if actors.is_empty() {
            continue;
        }
        let mut chain = || Chain { base: new_id(), reference: new_id() };
        let (reset, menu, start) = (chain(), chain(), chain());
        rows.push(Row { kind, actors, y, reset, menu, start, message: new_id() });
        y += BETWEEN_ROWS;
    }
    rows
}

/// Who plays the cases of a row: `b` of all formats is played by each template of the species, with the other
/// kinds of [`FNIS_OF_ALL`]. What is made for one skeleton only, or broken, by the first template.
fn actors_of<'a>(cases: impl Iterator<Item = &'a Case>) -> Vec<(Vec<&'a Case>, &'static Template)> {
    let mut actors: Vec<(Vec<&Case>, &'static Template)> = Vec::new();
    for case in cases {
        let one_by_one = case.broken.is_some() || !FNIS_OF_ALL.contains(&case.kind);
        if case.kind == Kind::Aa {
            // The game has the idle for men and for women.
            actors.extend(case.species.actors.iter().map(|template| (vec![case], template)));
            continue;
        }
        if one_by_one {
            actors.push((vec![case], &case.species.actors[0]));
            continue;
        }
        let known = actors.iter().any(|(cases, _)| std::ptr::eq(cases[0].species, case.species));
        if known {
            let of_species = actors.iter_mut().filter(|(cases, _)| std::ptr::eq(cases[0].species, case.species));
            of_species.for_each(|(cases, _)| cases.push(case));
        } else {
            actors.extend(case.species.actors.iter().map(|template| (vec![case], template)));
        }
    }
    // The tests of an actor in the order of the menu.
    for (cases, _) in &mut actors {
        cases.sort_by_key(|case| FNIS_OF_ALL.iter().position(|&kind| kind == case.kind));
    }
    actors
}

/// Tiles of the floor under the player and all actors, with a margin.
pub(super) fn floor_positions<'a>(actors: impl Iterator<Item = &'a TestActor<'a>>) -> Vec<[f32; 3]> {
    let size = vanilla::FLOOR_SIZE;
    let (mut min, mut max) = ([-size, -size], [size, size]);
    for actor in actors {
        let [x, y, _] = actor.position;
        min = [min[0].min(x - size), min[1].min(y - size)];
        max = [max[0].max(x + size), max[1].max(y + size)];
    }
    // Snap down to a tile boundary. Truncation would miss the left edge for negative positions.
    let mut tiles = Vec::new();
    let mut y = (min[1] / size).floor() * size;
    while y <= max[1] {
        let mut x = (min[0] / size).floor() * size;
        while x <= max[0] {
            tiles.push([x, y, 0.0]);
            x += size;
        }
        y += size;
    }
    tiles
}

/// Only furniture inserts an idle chain into the previous root. Ordinary chairs use the game's base.
fn seat_for(test: Test, new_id: &mut impl FnMut() -> u32, previous_root: &mut u32) -> Option<Seat> {
    match test {
        Test::Furniture => {
            let idles = [new_id(), new_id(), new_id(), new_id()];
            let furniture = Furniture { keyword: new_id(), idles, previous_root: *previous_root };
            *previous_root = idles[0];
            Some(Seat { base: new_id(), reference: new_id(), for_player: Some(new_id()), furniture: Some(furniture) })
        }
        Test::Chair => Some(Seat { base: vanilla::CHAIR, reference: new_id(), for_player: None, furniture: None }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chairs_preserve_the_previous_furniture_root() {
        let mut root = 42;
        let mut ids = 1..;
        let mut new_id = || ids.next().unwrap();
        let chair = seat_for(Test::Chair, &mut new_id, &mut root).unwrap();
        assert!(chair.furniture.is_none());
        assert_eq!(root, 42);
        let furniture = seat_for(Test::Furniture, &mut new_id, &mut root).unwrap().furniture.unwrap();
        assert_eq!(furniture.previous_root, 42);
        assert_eq!(root, furniture.idles[0]);
    }
}
