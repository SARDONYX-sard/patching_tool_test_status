//! Read-only inspection of the loose output of a Skyrim behavior patcher.
mod cases;
mod graph;
mod motion;
mod report;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use behavior_patch::anim_sets::AnimSets;
use graph::Graph;
use localization::{Key, Locale};
use report::{Check, Report};

#[derive(Debug, clap::Args)]
pub struct Options {
    /// Output directory, Data, or meshes
    output: PathBuf,
    /// Additional loose files of the installed mod or game (output wins)
    #[arg(long)]
    data: Option<PathBuf>,
    /// Expected PTSF cases (default: bundled cases.tsv)
    #[arg(long)]
    cases: Option<PathBuf>,
    /// Require this installed part even if no trace of it is found (repeatable)
    #[arg(long)]
    part: Vec<String>,
    /// Write one machine-readable report to stdout
    #[arg(long)]
    json: bool,
}

pub fn input_error(options: &Options, error: String) -> i32 {
    let mut report = Report::new(options);
    report.error = Some(error);
    report.print(options, &Locale::english())
}

pub fn run(options: &Options, locale: &Locale) -> i32 {
    let Some(path) = &options.cases else { return verify_rows(options, locale, cases::BUNDLED) };
    let result = fs::read_to_string(path)
        .map_err(|e| format!("{}: {e}", path.display()))
        .and_then(|text| cases::parse(&text).map(|rows| verify_rows(options, locale, &rows)));
    result.unwrap_or_else(|error| {
        let mut report = Report::new(options);
        report.error = Some(error);
        report.print(options, locale)
    })
}

fn verify_rows(options: &Options, locale: &Locale, rows: &[cases::Case<'_>]) -> i32 {
    let mut report = Report::new(options);
    report.error = inspect(options, rows, &mut report).err();
    report.print(options, locale)
}

fn key(path: &str) -> String {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    if !path.contains("/.") {
        return path;
    }
    let mut segments = Vec::new();
    for part in path.split('/') {
        match part {
            "." => (),
            ".." => {
                segments.pop();
            }
            _ => segments.push(part),
        }
    }
    segments.join("/")
}

fn meshes(dir: &Path) -> Result<PathBuf, String> {
    if !dir.is_dir() {
        return Err(dir.display().to_string());
    }
    for sub in ["Data/meshes", "meshes"] {
        let path = dir.join(sub);
        if path.is_dir() {
            return Ok(path);
        }
    }
    Ok(dir.to_owned())
}

#[derive(Default)]
struct Files {
    paths: BTreeMap<String, PathBuf>,
    graphs: BTreeMap<String, Graph>,
    motion: Option<motion::Data>,
    sets: Option<AnimSets>,
    supplemental: bool,
}
fn is_hkx(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("hkx"))
}
impl Files {
    fn scan(&mut self, dir: &Path) -> Result<(), String> {
        let root = meshes(dir)?;
        let mut stack = vec![root.clone()];
        let mut found = BTreeMap::new();
        while let Some(folder) = stack.pop() {
            for entry in fs::read_dir(&folder).map_err(|e| format!("{}: {e}", folder.display()))? {
                let entry = entry.map_err(|e| e.to_string())?;
                let ty = entry.file_type().map_err(|e| e.to_string())?;
                let path = entry.path();
                if ty.is_dir() {
                    stack.push(path);
                    continue;
                }
                if !ty.is_file() {
                    continue;
                }
                let relative = path.strip_prefix(&root).map_err(|e| e.to_string())?;
                let name = key(&relative.to_string_lossy());
                if (is_hkx(&name)
                    || matches!(name.as_str(), "animationdatasinglefile.txt" | "animationsetdatasinglefile.txt"))
                    && let Some(old) = found.insert(name, path.clone())
                {
                    return Err(format!("{} / {}", old.display(), path.display()));
                }
            }
        }
        self.paths.extend(found);
        Ok(())
    }

    fn load(&mut self, report: &mut Report) {
        for (name, path) in &self.paths {
            if !is_hkx(name) || name.contains("/animations/") || name.contains("/character assets/") {
                continue;
            }
            match fs::read(path).map_err(|e| e.to_string()).and_then(|bytes| graph::read(&bytes)) {
                Ok(mut g) => {
                    if !g.issues.is_empty() {
                        report.file(name, std::mem::take(&mut g.issues));
                    }
                    self.graphs.insert(name.clone(), g);
                }
                Err(e) => report.file(name, vec![Check::fail(Key::VerifyHkxInvalid, e)]),
            }
        }
        for name in ["animationdatasinglefile.txt", "animationsetdatasinglefile.txt"] {
            let Some(path) = self.paths.get(name) else { continue };
            let result = fs::read(path).map_err(|e| e.to_string()).and_then(|bytes| {
                let text = String::from_utf8_lossy(&bytes);
                if name == "animationdatasinglefile.txt" {
                    self.motion = Some(motion::parse(&text).ok_or("animationdatasinglefile")?);
                } else {
                    self.sets = Some(AnimSets::parse(&text)?);
                }
                Ok(())
            });
            if let Err(e) = result {
                report.file(name, vec![Check::unknown(Key::VerifyDataInvalid, e)]);
            }
        }
    }
}

fn inspect<'a>(options: &Options, rows: &'a [cases::Case<'a>], report: &mut Report<'a>) -> Result<(), String> {
    let mut files = Files::default();
    if let Some(dir) = &options.data {
        files.scan(dir)?;
    }
    for part in &options.part {
        if !rows.iter().any(|c| c.part == part) {
            return Err(format!("--part {part}"));
        }
    }
    let mut output = Files::default();
    output.scan(&options.output)?;
    if !output.paths.keys().any(|k| is_hkx(k)) {
        report.file("meshes", vec![Check::unknown(Key::VerifyNoHkx, "")]);
        return Ok(());
    }
    files.supplemental = options.data.is_some();
    report.supplemental_files = files.paths.keys().filter(|p| !output.paths.contains_key(*p)).cloned().collect();
    files.paths.extend(output.paths);
    files.load(report);
    report.graph_files = files.graphs.len();
    for c in rows {
        let selected =
            if options.part.is_empty() { c.detected(&files) } else { options.part.iter().any(|p| p == c.part) };
        if selected {
            let checks = c.inspect(&files);
            report.add(Some(c), checks);
        } else {
            report.skipped = report.skipped.saturating_add(1);
        }
    }
    if !report.has_cases() {
        report.file("meshes", vec![Check::unknown(Key::VerifyNoCases, "--part / --cases")]);
    }
    Ok(())
}
