//! Keep IDs local to one HKX. Resolve references before dropping the borrowed XML.
use std::collections::{HashMap, HashSet, VecDeque};

use localization::Key;
use roxmltree::Node;

use super::{Check, key};

type Xml<'a> = Node<'a, 'a>;

fn param<'a>(node: Xml<'a>, name: &str) -> Option<Xml<'a>> {
    node.children().find(|c| c.attribute("name") == Some(name))
}
fn field<'a>(node: Xml<'a>, name: &str) -> &'a str {
    param(node, name).and_then(|n| n.text()).unwrap_or_default().trim()
}
fn strings(node: Xml<'_>, name: &str) -> Vec<String> {
    param(node, name)
        .into_iter()
        .flat_map(|p| p.children())
        .filter(Node::is_element)
        .map(|s| s.text().unwrap_or_default().to_owned())
        .collect()
}
fn items<'a>(node: Xml<'a>, name: &str) -> impl Iterator<Item = Xml<'a>> {
    param(node, name).into_iter().flat_map(|p| p.children()).filter(|c| c.has_tag_name("hkobject"))
}

#[derive(Default)]
pub struct Graph {
    pub variable_info: HashMap<String, String>,
    pub payloads: HashMap<String, Vec<String>>,
    pub events: Vec<String>,
    pub variables: Vec<String>,
    pub bindings: Vec<String>,
    pub animations: Vec<String>,
    pub clips: HashMap<String, Clip>,
    pub references: Vec<String>,
    pub routes: Vec<Route>,
    pub issues: Vec<Check>,
    pub incomplete: bool,
}
pub struct Clip {
    pub name: String,
    pub path: String,
    pub triggers: Vec<String>,
    pub synced: bool,
}
pub struct Route {
    pub event: String,
    pub table: String,
    pub state: String,
    pub nested_states: Vec<String>,
    pub source: Option<String>,
    pub source_reachable: bool,
    pub clips: Vec<String>,
    pub conditional: bool,
}

pub fn read(bytes: &[u8]) -> Result<Graph, String> {
    let mut doc = hkx::read_bytes(bytes).map_err(|e| e.to_string())?;
    doc.sort_for_xml();
    hkxcmd_ids::assign_ids(&mut doc).map_err(|e| e.to_string())?;
    let xml = hkx::write_xml(&doc).map_err(|e| e.to_string())?;
    parse(&xml)
}

struct Objects<'a>(HashMap<&'a str, Xml<'a>>);

impl<'a> Objects<'a> {
    fn get(&self, id: &str) -> Option<Xml<'a>> {
        self.0.get(id).copied()
    }

    // Follow generator ownership, never transition pointers or arbitrary links back to the graph.
    fn walk(&self, root: &'a str, nested: Option<&str>, all: bool) -> Vec<Xml<'a>> {
        let mut seen = HashSet::new();
        let mut queue = VecDeque::from([(root, nested)]);
        let mut nodes = Vec::new();
        while let Some((id, target)) = queue.pop_front() {
            if !seen.insert((id, target)) {
                continue;
            }
            let Some(obj) = self.get(id) else { continue };
            nodes.push(obj);
            if obj.attribute("class") == Some("hkbStateMachine") {
                let start = target.unwrap_or_else(|| field(obj, "startStateId"));
                for state in field(obj, "states").split_whitespace().filter_map(|s| self.get(s)) {
                    if (all || field(state, "stateId") == start)
                        && let Some(id) = state.attribute("name")
                    {
                        queue.push_back((id, None));
                    }
                }
            } else {
                for p in obj.children().filter(Node::is_element) {
                    let name = p.attribute("name").unwrap_or_default().to_ascii_lowercase();
                    if name.contains("generator")
                        || matches!(name.as_str(), "children" | "child" | "clip" | "blender" | "boneblender" | "states")
                    {
                        for link in p.text().unwrap_or_default().split_whitespace().filter(|s| s.starts_with('#')) {
                            queue.push_back((link, target));
                        }
                    }
                }
            }
        }
        nodes
    }
}

fn indexed(names: &[String], id: &str) -> Option<String> {
    names.get(id.parse::<usize>().ok()?).cloned()
}

impl Graph {
    fn transitions(&mut self, objects: &Objects<'_>, machine: Xml<'_>) {
        let first = self.routes.len();
        let mut states = HashMap::new();
        let mut tables = vec![(field(machine, "wildcardTransitions"), None)];
        for id in field(machine, "states").split_whitespace() {
            if let Some(state) = objects.get(id) {
                let target = field(state, "stateId");
                if states.insert(target, id).is_some() {
                    self.issues.push(Check::unknown(Key::VerifyDuplicateState, target).at(id));
                }
                tables.push((field(state, "transitions"), Some(id.to_owned())));
            }
        }
        for (id, source) in tables {
            let Some(table) = objects.get(id) else { continue };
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
                    source: source.clone(),
                    source_reachable: false,
                    state: state.into(),
                    nested_states,
                    clips,
                    conditional,
                });
            }
        }
        // Ordinary edges require a source state. A nested entry can also supply one
        // explicitly, so leave unresolved sources conditional until a step is known.
        let routes = &mut self.routes[first..];
        let mut reachable = HashSet::new();
        let mut edges: HashMap<&str, Vec<&str>> = HashMap::new();
        let mut pending = Vec::new();
        if let Some(id) = states.get(field(machine, "startStateId")) {
            pending.push(*id);
        }
        for r in routes.iter() {
            if let Some(source) = &r.source {
                edges.entry(source).or_default().push(&r.state);
            } else {
                pending.push(&r.state);
            }
        }
        while let Some(id) = pending.pop() {
            if reachable.insert(id.to_owned())
                && let Some(next) = edges.get(id)
            {
                pending.extend(next);
            }
        }
        for r in routes {
            r.source_reachable = r.source.as_ref().is_none_or(|s| reachable.contains(s));
        }
    }

    fn clip(&mut self, objects: &Objects<'_>, node: Xml<'_>, synced: bool) {
        let id = node.attribute("name").unwrap_or_default();
        let mut triggers = Vec::new();
        if let Some(table) = objects.get(field(node, "triggers")) {
            for t in items(table, "triggers") {
                if let Some(event) = items(t, "event").next() {
                    let index = field(event, "id");
                    if let Some(name) = indexed(&self.events, index) {
                        let time = field(t, "localTime").parse::<f32>().unwrap_or_default();
                        triggers.push((field(t, "relativeToEndOfClip") == "true", time, name));
                    } else if index != "-1" {
                        self.issues.push(Check::fail(Key::VerifyEventIdInvalid, index).at(id));
                    }
                }
            }
        }
        triggers.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        self.clips.insert(
            id.into(),
            Clip {
                name: field(node, "name").into(),
                path: key(field(node, "animationName")),
                triggers: triggers.into_iter().map(|(_, _, n)| n).collect(),
                synced,
            },
        );
    }
}

pub(super) fn parse(xml: &str) -> Result<Graph, String> {
    let tree = roxmltree::Document::parse(xml).map_err(|e| e.to_string())?;
    let objects = Objects(
        tree.descendants()
            .filter(|n| n.has_tag_name("hkobject"))
            .filter_map(|n| Some((n.attribute("name")?, n)))
            .collect(),
    );
    let mut g = Graph::default();
    let class = |name: &str| tree.descendants().find(|n| n.attribute("class") == Some(name));
    if let Some(data) = class("hkbCharacterStringData") {
        g.animations = strings(data, "animationNames").iter().map(|s| key(s)).collect();
    }
    let Some(graph) = class("hkbBehaviorGraph") else { return Ok(g) };
    let data = objects.get(field(graph, "data")).ok_or("hkbBehaviorGraph.data")?;
    let names = objects.get(field(data, "stringData")).ok_or("hkbBehaviorGraphData.stringData")?;
    g.events = strings(names, "eventNames");
    g.variables = strings(names, "variableNames");
    if let Some(initial) = objects.get(field(data, "variableInitialValues")) {
        let info = items(data, "variableInfos").zip(items(initial, "wordVariableValues"));
        for (name, (ty, value)) in g.variables.iter().zip(info) {
            g.variable_info.insert(key(name), format!("{} {}", field(ty, "type"), field(value, "value")));
        }
    }
    let count = |obj: Xml<'_>, name: &str| {
        param(obj, name).and_then(|p| p.attribute("numelements")?.parse::<usize>().ok()).unwrap_or_default()
    };
    let values = objects.get(field(data, "variableInitialValues")).map_or(0, |v| count(v, "wordVariableValues"));
    for (name, expected, actual) in [
        ("eventInfos", g.events.len(), count(data, "eventInfos")),
        ("variableInfos", g.variables.len(), count(data, "variableInfos")),
        ("wordVariableValues", g.variables.len(), values),
    ] {
        if expected != actual {
            g.issues.push(Check::fail(Key::VerifyArrayLength, actual.to_string()).want(expected.to_string()).at(name));
        }
    }
    for set in tree.descendants().filter(|n| n.attribute("class") == Some("hkbVariableBindingSet")) {
        for b in items(set, "bindings") {
            if field(b, "bindingType") == "BINDING_TYPE_VARIABLE" {
                let index = field(b, "variableIndex");
                if let Some(name) = indexed(&g.variables, index) {
                    g.bindings.push(name);
                } else {
                    g.issues.push(
                        Check::fail(Key::VerifyVariableIdInvalid, index).at(set.attribute("name").unwrap_or_default()),
                    );
                }
            }
        }
    }
    let root = field(graph, "rootGenerator");
    if objects.get(root).is_none() {
        return Err(format!("rootGenerator {root}"));
    }
    let nodes = objects.walk(root, None, true);
    let synced: HashSet<_> = nodes
        .iter()
        .filter(|n| n.attribute("class") == Some("BSSynchronizedClipGenerator"))
        .flat_map(|n| n.children().filter_map(|p| p.text()).map(str::trim))
        .collect();
    for node in nodes {
        let id = node.attribute("name").unwrap_or_default();
        for property in ["enterNotifyEvents", "triggers"] {
            if let Some(array) = objects.get(field(node, property)) {
                for p in array.descendants().filter(|p| p.attribute("name") == Some("payload")) {
                    if let Some(payload) = objects.get(p.text().unwrap_or_default().trim()) {
                        g.payloads.entry(id.into()).or_default().push(field(payload, "data").into());
                    }
                }
            }
        }
        match node.attribute("class").unwrap_or_default() {
            "hkbStateMachine" => g.transitions(&objects, node),
            "hkbClipGenerator" => g.clip(&objects, node, synced.contains(node.attribute("name").unwrap_or_default())),
            "hkbBehaviorReferenceGenerator" => g.references.push(key(field(node, "behaviorName"))),
            _ => {}
        }
    }
    g.incomplete =
        tree.descendants().filter(|n| n.attribute("class") == Some("hkbClipGenerator")).count() > g.clips.len();
    Ok(g)
}
