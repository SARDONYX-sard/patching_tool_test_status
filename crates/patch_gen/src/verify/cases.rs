use behavior_patch::actors;
use localization::Key;
use serde::Serialize;

use super::{Check, Files, Graph, key};

#[derive(Serialize)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub struct Case<'a> {
    pub part: &'a str,
    species: &'a str,
    format: &'a str,
    kind: &'a str,
    broken: &'a str,
    start: &'a str,
    #[serde(skip)]
    details: Details<'a>,
}

#[cfg_attr(test, derive(Debug, PartialEq))]
struct Details<'a> {
    objects: &'a str,
    second: &'a str,
    folder: &'a str,
    master: &'a str,
    characters: &'a str,
    projects: &'a str,
    events: &'a str,
    paths: &'a str,
    done: &'a str,
    clip: &'a str,
    motion: bool,
    done_trigger: bool,
    triggers: &'a str,
}

include!(concat!(env!("OUT_DIR"), "/cases.rs"));

impl<'a> Case<'a> {
    const fn new(fields: &[&'a str; 22], motion: bool, done_trigger: bool) -> Self {
        let [
            part,
            species,
            folder,
            format,
            broken,
            kind,
            start,
            done,
            clip,
            _,
            _,
            _,
            master,
            characters,
            projects,
            _,
            events,
            paths,
            _,
            objects,
            triggers,
            second,
        ] = *fields;
        Self {
            part,
            species,
            format,
            kind,
            broken,
            start,
            details: Details {
                objects,
                second,
                folder,
                master,
                characters,
                projects,
                events,
                paths,
                done,
                clip,
                motion,
                done_trigger,
                triggers,
            },
        }
    }
}

pub fn parse(text: &str) -> Result<Vec<Case<'_>>, String> {
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    if lines.next() != Some(HEADER) {
        return Err("cases.tsv header".into());
    }
    lines
        .enumerate()
        .map(|(i, row)| {
            let invalid = || format!("cases.tsv:{}", i.saturating_add(2));
            let mut columns = row.split('\t');
            let mut fields = [""; 22];
            for column in &mut fields {
                *column = columns.next().ok_or_else(invalid)?;
            }
            if columns.next().is_some() {
                return Err(invalid());
            }
            let case = Case::new(
                &fields,
                fields[10].parse().map_err(|_| invalid())?,
                fields[18].parse().map_err(|_| invalid())?,
            );
            let d = &case.details;
            if [case.part, case.species, d.folder, case.format, case.kind, case.start, d.master].contains(&"")
                || d.events.split(';').count() != d.paths.split(';').count()
            {
                return Err(invalid());
            }
            Ok(case)
        })
        .collect()
}

fn has(list: &[String], name: &str) -> bool {
    list.iter().any(|s| s.eq_ignore_ascii_case(name))
}
fn missing(name: &str) -> Check {
    Check::unknown(Key::VerifyDependencyUnavailable, name).file(name)
}

impl Case<'_> {
    pub fn label(&self) -> String {
        format!("{} / {} / {}  {} {}", self.species, self.format, self.kind, self.broken, self.start)
    }
    fn master(&self) -> String {
        key(&format!("{}/{}", self.details.folder, self.details.master))
    }
    fn pair(&self) -> bool {
        matches!(self.kind, "pa" | "pa_o" | "km")
    }
    fn target(&self) -> String {
        let d = &self.details;
        if self.format != "Fnis" || self.pair() {
            return self.master();
        }
        if self.kind.starts_with("fu") || matches!(self.kind, "ofa" | "ch") {
            return key(&format!("{}/behaviors/mt_behavior.hkx", d.folder));
        }
        let namespace = d.clip.split('_').next().unwrap_or_default();
        actors::ALL
            .iter()
            .find(|a| a.name == self.species)
            .map_or_else(|| self.master(), |a| key(&format!("{}/{}", d.folder, a.fnis_behavior_path(namespace))))
    }
    pub fn detected(&self, f: &Files) -> bool {
        let d = &self.details;
        [self.master(), self.target()].iter().filter_map(|path| f.graphs.get(path)).any(|g| {
            has(&g.events, self.start)
                || has(&g.events, d.done)
                || g.clips.values().any(|c| c.name.eq_ignore_ascii_case(d.clip))
                || (self.kind == "AnimVar" && has(&g.variables, "PTSF_FnisVar"))
        }) || (self.broken.is_empty()
            && d.paths.to_ascii_lowercase().contains("ptsf")
            && d.characters.split(';').any(|p| {
                f.graphs
                    .get(&key(&format!("{}/{p}", d.folder)))
                    .is_some_and(|g| g.animations.contains(&key(d.paths.split(';').next().unwrap_or_default())))
            }))
    }

    pub fn inspect(&self, f: &Files) -> Vec<Check> {
        let mut out = vec![];
        let d = &self.details;
        let mut actor =
            Actor { folder: d.folder, master: self.master(), characters: d.characters, projects: d.projects };
        if self.kind == "AnimVar" {
            let path = self.target();
            out.push(match f.graphs.get(&path) {
                None => missing(&path),
                Some(g) if has(&g.variables, "PTSF_FnisVar") => {
                    variable(g, "PTSF_FnisVar", "VARIABLE_TYPE_INT32 7").file(&path)
                }
                Some(_) => Check::fail(Key::VerifyVariableMissing, "").want("PTSF_FnisVar").file(&path),
            });
            return out;
        }
        if self.kind == "AA" {
            return vec![Check::unknown(Key::VerifyManual, "FNIS AA")];
        }
        self.actor(f, &actor, &self.target(), false, &mut out);
        if self.pair() {
            actor = Actor {
                folder: "actors/character",
                master: "actors/character/behaviors/0_master.hkx".into(),
                characters: "characters/defaultmale.hkx;characters female/defaultfemale.hkx",
                projects: "DefaultMale~1;DefaultFemale~1",
            };
            self.actor(f, &actor, &actor.master, true, &mut out);
        }
        out
    }

    fn actor(&self, f: &Files, a: &Actor<'_>, target: &str, first: bool, out: &mut Vec<Check>) {
        let d = &self.details;
        let graph = f.graphs.get(target);
        let paired = first.then(|| format!("pa_{}", self.start));
        let event = paired.as_deref().unwrap_or(self.start);
        a.check_reference(f, target, out);
        if graph.is_none() {
            out.push(missing(target));
        }
        let step_count = d.events.split(';').count();
        let mut objects = d.objects.split(';');
        let mut prev = None;
        for (i, (step, path)) in d.events.split(';').zip(d.paths.split(';')).enumerate() {
            let start = if i == 0 { event } else { step };
            let last = i.saturating_add(1) == step_count;
            let object = objects.next();
            let expected = key(path);
            let mut clip_name = d.clip;
            if let Some(g) = graph {
                let route = route(g, start, &expected, prev);
                if let Some((states, id)) = route.found {
                    let clip = &g.clips[id];
                    clip_name = &clip.name;
                    prev = Some(states);
                    let object = if self.pair() && !first { d.second } else { object.unwrap_or_default() };
                    if !object.is_empty()
                        && !states
                            .iter()
                            .chain(std::iter::once(id))
                            .any(|node| g.payloads.get(node).is_some_and(|values| has(values, object)))
                    {
                        out.push(Check::unknown(Key::VerifyPayloadMissing, start).want(object).file(target).at(id));
                    }
                    if self.pair() && !clip.synced {
                        out.push(Check::unknown(Key::VerifySyncMissing, start).at(id).file(target));
                    }
                    if last {
                        d.check_triggers(clip, id, target, out);
                    }
                }
                out.push(route.check.file(target));
                if route.found.is_none() {
                    break;
                }
            }
            if d.motion && i == 0 {
                self.motion(f, a, clip_name, out);
            }
            for character in a.characters.split(';').filter(|s| !s.is_empty()) {
                let name = key(&format!("{}/{character}", a.folder));
                match f.graphs.get(&name) {
                    None if i == 0 => out.push(missing(&name)),
                    Some(ch) if !ch.animations.contains(&expected) => {
                        out.push(Check::fail(Key::VerifyAnimationUnregistered, "").want(path).file(&name));
                    }
                    _ => {}
                }
            }
            let file = key(&format!("{}/{}", a.folder, path));
            if !f.paths.contains_key(&file) {
                out.push(if f.supplemental {
                    Check::unknown(Key::VerifyAnimationMissing, &file).file(&file)
                } else {
                    missing(&file)
                });
            }
            if self.pair() {
                Self::sets(f, a, start, path, out);
            }
        }
        if self.kind == "fu_av"
            && let Some(g) = graph
        {
            out.push(variable(g, "PTSF_FnisSeated", "VARIABLE_TYPE_BOOL 0").file(target));
            if !has(&g.bindings, "PTSF_FnisSeated") {
                out.push(Check::fail(Key::VerifyBindingMissing, "").want("PTSF_FnisSeated").file(target));
            }
        }
    }
    fn motion(&self, f: &Files, a: &Actor<'_>, name: &str, out: &mut Vec<Check>) {
        let file = "animationdatasinglefile.txt";
        let Some(data) = &f.motion else {
            out.push(missing(file));
            return;
        };
        for project in a.projects() {
            let track = data.get(&format!("{}.txt", key(project))).and_then(|p| p.get(&key(name)));
            let ok = track.is_some_and(|&(m, r)| match self.kind {
                "rd" | "rd_z" => r,
                "md_rd" | "s_md_rd" => m && r,
                _ => m,
            });
            if !ok {
                out.push(
                    Check::fail(
                        Key::VerifyMotionClipMismatch,
                        track.map_or_else(|| "—".to_owned(), |(md, rd)| format!("MD={md}, RD={rd}")),
                    )
                    .want(format!("{project} / {name}"))
                    .file(file),
                );
            }
        }
    }
    fn sets(f: &Files, a: &Actor<'_>, event: &str, path: &str, out: &mut Vec<Check>) {
        let file = "animationsetdatasinglefile.txt";
        let Some(sets) = &f.sets else {
            out.push(missing(file));
            return;
        };
        for project in a.projects() {
            if !sets.contains_animation(project, (a.folder == "actors/character").then_some(event), a.folder, path) {
                out.push(Check::fail(Key::VerifySetMissing, project).want(format!("{event} / {path}")).file(file));
            }
        }
    }
}

impl Details<'_> {
    fn check_triggers(&self, clip: &super::graph::Clip, id: &str, target: &str, out: &mut Vec<Check>) {
        if self.done_trigger && !has(&clip.triggers, self.done) {
            out.push(
                Check::fail(Key::VerifyDoneTriggerMissing, clip.triggers.join(", "))
                    .want(self.done)
                    .at(id)
                    .file(target),
            );
        }
        if !self.triggers.is_empty() {
            let mut got = clip.triggers.iter();
            if !self
                .triggers
                .split(';')
                .chain(std::iter::once(self.done))
                .all(|e| got.any(|v| v.eq_ignore_ascii_case(e)))
            {
                out.push(
                    Check::fail(Key::VerifyTriggerOrder, clip.triggers.join(", "))
                        .want(self.triggers)
                        .at(id)
                        .file(target),
                );
            }
        }
    }
}
fn variable(g: &Graph, name: &str, expected: &str) -> Check {
    match g.variable_info.get(&key(name)) {
        Some(info) if info == expected => Check::pass(Key::VerifyVariable, format!("{name} {info}")),
        Some(info) => Check::fail(Key::VerifyVariableMismatch, info).want(format!("{name} {expected}")),
        None => Check::fail(Key::VerifyVariableMissing, "").want(name),
    }
}

struct Actor<'a> {
    folder: &'a str,
    master: String,
    characters: &'a str,
    projects: &'a str,
}
impl Actor<'_> {
    fn check_reference(&self, f: &Files, target: &str, out: &mut Vec<Check>) {
        if target != self.master {
            match f.graphs.get(&self.master) {
                None => out.push(missing(&self.master)),
                Some(master) => {
                    let relative = target.strip_prefix(&format!("{}/", key(self.folder))).unwrap_or(target);
                    if !master
                        .references
                        .iter()
                        .any(|p| p == relative || p == target || relative.ends_with(&format!("/{p}")))
                    {
                        out.push(
                            if master.incomplete {
                                Check::unknown(Key::VerifyReferenceMissing, relative)
                            } else {
                                Check::fail(Key::VerifyReferenceMissing, relative)
                            }
                            .file(&self.master),
                        );
                    }
                }
            }
        }
    }
    fn projects(&self) -> impl Iterator<Item = &str> {
        self.projects.split(';').filter_map(|p| p.split('~').next())
    }
}

struct Outcome<'a> {
    found: Option<(&'a [String], &'a String)>,
    check: Check,
}
fn route<'a>(g: &'a Graph, event: &str, path: &str, prev: Option<&[String]>) -> Outcome<'a> {
    let mut alternate = None;
    let mut wrong_event = None;
    let mut conditional = None;
    let mut candidate = None;
    'routes: for r in &g.routes {
        let matches = r.event.eq_ignore_ascii_case(event);
        if matches && prev.is_none() && !r.source_reachable {
            conditional = Some(Check::unknown(Key::VerifyConditional, event).at(&r.table));
            continue;
        }
        if matches && r.clips.is_empty() {
            conditional = Some(Check::unknown(Key::VerifyConditional, event).at(&r.table));
        }
        for id in &r.clips {
            let clip = &g.clips[id];
            if !matches {
                if clip.path == path && has(&g.events, event) {
                    wrong_event = Some(Check::fail(Key::VerifyEventIdMismatch, &r.event).want(event).at(&r.table));
                }
                continue;
            }
            if clip.path != path {
                alternate = Some(Check::fail(Key::VerifyClipPathMismatch, &clip.path).want(path).at(id));
                continue;
            }
            if let (Some(active), Some(source)) = (prev, &r.source)
                && !active.contains(source)
            {
                continue;
            }
            // Keep the first match on ties. An unconditional route always wins.
            if candidate.is_none() || !r.conditional {
                candidate = Some((r, id, clip));
                if !r.conditional {
                    break 'routes;
                }
            }
        }
    }
    if let Some((r, id, c)) = candidate {
        let detail = format!("{event} → {} → {id} ({})", r.state, c.name);
        let check = if r.conditional {
            Check::unknown(Key::VerifyConditional, detail)
        } else {
            Check::pass(Key::VerifyRoute, detail)
        };
        return Outcome { found: Some((&r.nested_states, id)), check: check.at(&r.table) };
    }
    let check = conditional.or(alternate).or(wrong_event).unwrap_or_else(|| {
        if !has(&g.events, event) {
            Check::fail(Key::VerifyStartEventMissing, "").want(event)
        } else if g.incomplete {
            Check::unknown(Key::VerifyConditional, event)
        } else {
            Check::fail(Key::VerifyTransitionMissing, event).want(path)
        }
    });
    Outcome { found: None, check }
}

#[cfg(test)]
mod tests {
    use behavior_patch::{
        Sent,
        actors::CHARACTER,
        fnis::{self, Animation, Entry, ListKind, Step, What},
    };

    use super::*;
    use crate::verify::graph;

    #[test]
    fn built_in_cases_match_the_mod_table() {
        let table = test_mod_gen::verification_table();
        assert!(BUNDLED.iter().any(|case| case.part == "fnis" && case.kind == "b"));
        assert_eq!(BUNDLED, parse(&table).unwrap());
    }

    fn sample() -> Graph {
        let entry = Entry {
            comment: String::new(),
            what: What::Animation(Animation {
                kind: ListKind::Basic,
                steps: vec![Step { event: "Wave".into(), file: "wave.hkx".into(), ..Step::default() }],
                duration: 3.0,
                sends: vec![Sent::new("WaveDone", 2.7)],
                motion: None,
                z_angles: false,
                known: false,
                in_archive: false,
            }),
        };
        graph::parse(&fnis::behavior("Sample", &CHARACTER, &[entry]).unwrap()).unwrap()
    }

    #[test]
    fn reject_both_short_and_long_rows() {
        for count in [21, 23] {
            let fields = vec!["true"; count].join("	");
            let table = format!(
                "{HEADER}
{fields}"
            );
            assert_eq!(parse(&table).unwrap_err(), "cases.tsv:2");
        }
    }

    #[test]
    fn unconditional_route_wins_over_an_earlier_conditional_match() {
        let mut graph = sample();
        let mut edge = sample().routes.into_iter().find(|r| r.event == "Wave").unwrap();
        edge.conditional = true;
        edge.nested_states = vec!["conditional".into()];
        graph.routes.insert(0, edge);
        let result = route(&graph, "Wave", "animations/sample/wave.hkx", None);
        assert!(!result.found.unwrap().0.iter().any(|id| id == "conditional"));
    }

    #[test]
    fn a_clip_alone_is_not_a_route() {
        let mut graph = sample();
        let path = "animations/sample/wave.hkx";
        assert!(route(&graph, "Wave", path, None).found.is_some());
        let edge = graph.routes.iter_mut().find(|r| r.event == "Wave").unwrap();
        edge.event = "FootLeft".into();
        let result = route(&graph, "Wave", path, None);
        assert!(result.found.is_none());
        assert_eq!(serde_json::to_value(result.check).unwrap()["code"], "EVENT_ID_MISMATCH");
        graph.routes.clear();
        assert_eq!(
            serde_json::to_value(route(&graph, "Wave", path, None).check).unwrap()["code"],
            "TRANSITION_MISSING"
        );
    }

    #[test]
    fn normalize_parent_paths() {
        assert_eq!(key(r"Animations\PTSF\..\IdleWave.hkx"), "animations/idlewave.hkx");
    }

    #[test]
    fn a_step_cannot_start_from_an_unrelated_state() {
        let mut graph = sample();
        let edge = graph.routes.iter_mut().find(|r| r.event == "Wave").unwrap();
        edge.source = Some("#previous".into());
        assert!(route(&graph, "Wave", "animations/sample/wave.hkx", Some(&["#other".into()])).found.is_none());
    }
}
