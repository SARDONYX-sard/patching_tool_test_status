//! Project blocks have separate line counts for clip metadata and motion records.
use std::collections::HashMap;
type Tracks = (bool, bool);
pub type Data = HashMap<String, HashMap<String, Tracks>>;

fn block<'a>(lines: &mut &'a [&'a str]) -> Option<&'a [&'a str]> {
    let n = lines.split_off_first()?.parse().ok()?;
    lines.split_off(..n)
}

pub fn parse(text: &str) -> Option<Data> {
    let all: Vec<_> = text.lines().map(str::trim).collect();
    let mut lines = all.as_slice();
    let projects = block(&mut lines)?;
    let mut data = Data::new();
    for project in projects {
        let mut header = block(&mut lines)?;
        if header.split_off_first()? != &"1" {
            continue;
        }
        block(&mut header)?;
        if header.split_off_first()? != &"1" {
            continue;
        }
        let records = block(&mut lines)?;
        let mut tracks = HashMap::new();
        for chunk in records.split(|s| s.is_empty()).filter(|c| !c.is_empty()) {
            let [id, _, rest @ ..] = chunk else { continue };
            let mut rest = rest;
            let Some(moves) = block(&mut rest) else { continue };
            let Some(turns) = block(&mut rest) else { continue };
            let changed = |rows: &[&str]| {
                rows.iter().any(|row| {
                    row.split_whitespace().skip(1).take(3).any(|v| v.parse::<f32>().is_ok_and(|n| n.abs() > 0.00001))
                })
            };
            tracks.insert(*id, (changed(moves), changed(turns)));
        }
        let index = data.entry(project.to_ascii_lowercase()).or_default();
        for chunk in header.split(|s| s.is_empty()) {
            if let [name, id, ..] = chunk
                && let Some(track) = tracks.get(id)
            {
                index.insert(name.to_ascii_lowercase(), *track);
            }
        }
    }
    Some(data)
}

#[cfg(test)]
mod tests {
    #[test]
    fn resolves_motion_in_the_right_project_by_clip_id() {
        let table = "1\nDemo.txt\n10\n1\n0\n1\nClip\n45\n1\n0\n0\n0\n\n7\n45\n3.0\n1\n1 0 60 0\n1\n1 0 0 0 1\n\n";
        let data = super::parse(table).unwrap();
        assert_eq!(data["demo.txt"]["clip"], (true, false));
        assert!(super::parse("1\nDemo.txt\n200\n").is_none());
    }
}
