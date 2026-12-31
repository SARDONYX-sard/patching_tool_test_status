//! Resolve one state machine at a time. State IDs can repeat in different machines.
use super::{Check, Graph, HashMap, Key, Objects, Route, Xml, field, indexed, items};
impl Graph {
    pub(super) fn transitions<'a>(&mut self, objects: &Objects<'a>, machine: Xml<'a>) {
        let first = self.routes.len();
        let mut states = HashMap::new();
        let mut tables = vec![(field(machine, "wildcardTransitions"), None)];
        for id in field(machine, "states").split_whitespace() {
            if let Some(state) = objects.get(id) {
                let target = field(state, "stateId");
                if states.insert(target, id).is_some() {
                    self.issues.push(Check::unknown(Key::VerifyDuplicateState, target).at(id));
                }
                tables.push((field(state, "transitions"), Some(id)));
            }
        }
        for (id, source) in tables {
            self.read_table(objects, &states, id, source);
        }
        let start = states.get(field(machine, "startStateId")).copied();
        mark_reachable(&mut self.routes[first..], start);
    }

    fn read_table<'a>(
        &mut self,
        objects: &Objects<'a>,
        states: &HashMap<&str, &'a str>,
        id: &str,
        source: Option<&str>,
    ) {
        let Some(table) = objects.get(id) else { return };
        for t in items(table, "transitions") {
            let flags = field(t, "flags");
            if flags.split('|').any(|s| s.trim() == "FLAG_DISABLED") {
                continue;
            }
            let event_id = field(t, "eventId");
            let target = field(t, "toStateId");
            let Some(event) = indexed(&self.events, event_id) else {
                if event_id != "-1" {
                    self.issues.push(Check::fail(Key::VerifyEventIdInvalid, event_id).at(id));
                }
                continue;
            };
            let Some(&state) = states.get(target) else {
                self.issues.push(Check::fail(Key::VerifyStateTargetInvalid, format!("{event} → {target}")).at(id));
                continue;
            };
            let nested = flags.contains("FLAG_TO_NESTED_STATE_ID_IS_VALID").then(|| field(t, "toNestedStateId"));
            let nodes = objects.walk(state, nested, false);
            let nested_states = nodes
                .iter()
                .filter(|n| n.attribute("class") == Some("hkbStateMachineStateInfo"))
                .filter_map(|n| n.attribute("name").map(str::to_owned))
                .collect();
            let clips = nodes
                .iter()
                .filter(|n| n.attribute("class") == Some("hkbClipGenerator"))
                .filter_map(|n| n.attribute("name").map(str::to_owned))
                .collect();
            let conditional = (!flags.contains("FLAG_DISABLE_CONDITION") && field(t, "condition").starts_with('#'))
                || flags.contains("FLAG_FROM_NESTED_STATE_ID_IS_VALID");
            self.routes.push(Route {
                event,
                table: id.into(),
                source: source.map(str::to_owned),
                source_reachable: false,
                state: state.into(),
                nested_states,
                clips,
                conditional,
            });
        }
    }
}

/// Start at the entry state and wildcard destinations. Remove each source when visited
/// so a cycle terminates. Borrow the IDs and only mutate the reachability flags.
fn mark_reachable(routes: &mut [Route], start: Option<&str>) {
    let mut pending = Vec::new();
    pending.extend(start);
    let mut edges: HashMap<&str, Vec<(&str, &mut bool)>> = HashMap::new();
    for route in routes {
        route.source_reachable = route.source.is_none();
        if let Some(source) = &route.source {
            edges.entry(source).or_default().push((&route.state, &mut route.source_reachable));
        } else {
            pending.push(&route.state);
        }
    }
    while let Some(id) = pending.pop() {
        if let Some(outgoing) = edges.remove(id) {
            for (target, flag) in outgoing {
                *flag = true;
                pending.push(target);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_wildcard_reaches_a_cycle_but_not_an_isolated_state() {
        let edge = |source: Option<&str>, target: &str| Route {
            source: source.map(str::to_owned),
            state: target.into(),
            event: String::new(),
            table: String::new(),
            source_reachable: false,
            clips: vec![],
            nested_states: vec![],
            conditional: false,
        };
        let mut routes = [edge(None, "a"), edge(Some("a"), "b"), edge(Some("b"), "a"), edge(Some("c"), "a")];
        mark_reachable(&mut routes, None);
        assert_eq!(routes.map(|r| r.source_reachable), [true, true, true, false]);
    }
}
