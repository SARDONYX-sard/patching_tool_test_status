use localization::{Key, Locale};
use serde::Serialize;

use super::{Options, cases::Case};
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Pass,
    Unknown,
    Fail,
    Error,
}
impl Status {
    fn label(self) -> Key {
        match self {
            Self::Pass => Key::VerifyPass,
            Self::Fail => Key::VerifyFail,
            Self::Unknown => Key::VerifyUnknown,
            Self::Error => Key::VerifyError,
        }
    }
}

#[derive(Serialize)]
pub struct Check {
    #[serde(skip)]
    key: Key,
    code: &'static str,
    status: Status,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<&'static str>,
    #[serde(skip_serializing_if = "String::is_empty")]
    object: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    expected: String,
    actual: String,
    message: String,
}
impl Check {
    pub fn pass(key: Key, value: impl Into<String>) -> Self {
        Self {
            key,
            code: key.name(),
            status: Status::Pass,
            actual: value.into(),
            file: String::new(),
            source: None,
            object: String::new(),
            expected: String::new(),
            message: String::new(),
        }
    }
    pub fn unknown(key: Key, value: impl Into<String>) -> Self {
        Self { status: Status::Unknown, ..Self::pass(key, value) }
    }
    pub fn fail(key: Key, value: impl Into<String>) -> Self {
        Self { status: Status::Fail, ..Self::pass(key, value) }
    }
    pub fn at(mut self, id: &str) -> Self {
        self.object = id.into();
        self
    }
    pub fn want(mut self, value: impl Into<String>) -> Self {
        self.expected = value.into();
        self
    }
    pub fn file(mut self, name: &str) -> Self {
        self.file = name.into();
        self
    }
}
#[derive(Serialize)]
struct Finding<'a> {
    case: Option<&'a Case<'a>>,
    status: Status,
    checks: Vec<Check>,
}
#[derive(Default, Serialize)]
struct Summary {
    pass: usize,
    fail: usize,
    unknown: usize,
    skipped: usize,
}

#[derive(Serialize)]
pub struct Report<'a> {
    tool_version: &'static str,
    #[serde(skip)]
    pub supplemental_files: std::collections::HashSet<String>,
    schema_version: u8,
    status: Status,
    language: String,
    cases_source: String,
    data: Option<String>,
    pub graph_files: usize,
    pub error: Option<String>,
    summary: Summary,
    #[serde(skip)]
    pub skipped: usize,
    results: Vec<Finding<'a>>,
}
impl<'a> Report<'a> {
    pub fn new(o: &Options) -> Self {
        Self {
            schema_version: 1,
            tool_version: env!("CARGO_PKG_VERSION"),
            supplemental_files: std::collections::HashSet::default(),
            status: Status::Pass,
            language: String::new(),
            cases_source: o.cases.as_ref().map_or_else(|| "bundled".into(), |p| p.display().to_string()),
            data: o.data.as_ref().map(|p| p.display().to_string()),
            graph_files: 0,
            error: None,
            summary: Summary::default(),
            skipped: 0,
            results: vec![],
        }
    }
    pub fn has_cases(&self) -> bool {
        self.results.iter().any(|r| r.case.is_some())
    }
    pub fn file(&mut self, name: &str, mut checks: Vec<Check>) {
        for c in &mut checks {
            c.file = name.into();
        }
        self.add(None, checks);
    }
    pub fn add(&mut self, case: Option<&'a Case<'a>>, checks: Vec<Check>) {
        let status = checks.iter().map(|c| c.status).max().unwrap_or(Status::Unknown);
        let count = match status {
            Status::Pass => &mut self.summary.pass,
            Status::Fail | Status::Error => &mut self.summary.fail,
            Status::Unknown => &mut self.summary.unknown,
        };
        *count = count.saturating_add(1);
        self.status = self.status.max(status);
        self.results.push(Finding { case, status, checks });
    }

    pub fn print(mut self, o: &Options, locale: &Locale) -> i32 {
        self.language = locale.name().into();
        self.summary.skipped = self.skipped;
        if self.error.is_some() {
            self.status = Status::Error;
        }
        let tr = |key| locale.get(key);
        for r in &mut self.results {
            for c in &mut r.checks {
                tr(c.key).clone_into(&mut c.message);
                if !c.file.is_empty()
                    && !matches!(c.key, Key::VerifyDependencyUnavailable | Key::VerifyAnimationMissing)
                {
                    c.source = Some(if self.supplemental_files.contains(&c.file) { "data" } else { "output" });
                }
            }
        }
        if o.json {
            if let Err(e) = serde_json::to_writer_pretty(std::io::stdout().lock(), &self) {
                eprintln!("{e}");
                return 2;
            }
            println!();
        } else {
            if let Some(err) = &self.error {
                eprintln!("{}  {err}", tr(Key::VerifyError));
            }
            for r in &self.results {
                let label = r.case.map_or_else(String::new, Case::label);
                println!("[{}] {label}", tr(r.status.label()));
                for c in &r.checks {
                    println!("  {} {} {}  {}", c.code, c.file, c.object, c.message);
                    if !c.expected.is_empty() {
                        println!("    {}  {}", tr(Key::VerifyExpected), c.expected);
                    }
                    if !c.actual.is_empty() && c.actual != c.file {
                        println!("    {}  {}", tr(Key::VerifyActual), c.actual);
                    }
                }
            }
            let s = &self.summary;
            println!(
                "{} {}  {} {}  {} {}  {} {}  {} {}",
                tr(Key::VerifyFiles),
                self.graph_files,
                tr(Key::VerifyPass),
                s.pass,
                tr(Key::VerifyFail),
                s.fail,
                tr(Key::VerifyUnknown),
                s.unknown,
                tr(Key::VerifySkipped),
                s.skipped
            );
            println!("{}", tr(Key::VerifySummary));
        }
        match self.status {
            Status::Pass => 0,
            Status::Fail => 1,
            Status::Error => 2,
            Status::Unknown => 3,
        }
    }
}
