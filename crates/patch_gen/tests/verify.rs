//! Exercise the public command with real binary behaviors, without Skyrim or generated test mod files.
#![cfg(test)]
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

use behavior_patch::{
    Sent,
    actors::CHARACTER,
    fnis::{self, Animation, Entry, ListKind, Step, What},
};
use serde_json::Value;

struct Fixture(PathBuf);
impl Fixture {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("patch gen {name} {}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_patch_gen"))
            .current_dir(&self.0)
            .args(["verify", "."])
            .args(args)
            .output()
            .unwrap()
    }
    fn write(&self, name: &str, bytes: &[u8]) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    fn sequence(&self, done: &str) {
        let anim = Animation {
            kind: ListKind::Sequence,
            steps: ["", "2"]
                .map(|suffix| Step {
                    event: format!("PTSF_Fnis_s{suffix}"),
                    file: format!("ptsf_fnis_s{}.hkx", if suffix.is_empty() { "1" } else { suffix }),
                    ..Step::default()
                })
                .to_vec(),
            duration: 3.0,
            sends: vec![Sent::new(done, 2.7)],
            motion: None,
            z_angles: false,
            known: false,
            in_archive: false,
        };
        let entry = Entry { comment: String::new(), what: What::Animation(anim) };
        let files = fnis::fnis_mod("PTSF", "Test", &CHARACTER, &[entry]).unwrap();
        for (name, bytes) in files {
            self.write(&name, &bytes);
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn a_global_path_can_override_one_key_without_changing_the_code() {
    let dir = Fixture::new("translation");
    dir.write("my language.json", br#"{"verify":{"NO_HKX":"Custom message"}}"#);
    let out = Command::new(env!("CARGO_BIN_EXE_patch_gen"))
        .current_dir(&dir.0)
        .args(["--lang", "my language.json", "verify", ".", "--json"])
        .output()
        .unwrap();
    let report = json(&out);
    let c = &report["results"][0]["checks"][0];
    assert_eq!(c["code"], "NO_HKX");
    assert_eq!(c["message"], "Custom message");
    let out = dir.run(&["--json", "--lang", "system"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(json(&out)["error"].as_str().unwrap().contains("system"));
}

#[test]
fn nested_sequence_and_missing_dependency() {
    let dir = Fixture::new("sequence");
    dir.sequence("PTSF_Fnis_s_done");
    dir.write("locales/ja.json", include_bytes!("../../../locales/ja.json"));
    let out = dir.run(&["--lang", "locales/ja.json", "--json"]);
    assert_eq!(out.status.code(), Some(3));
    let report = json(&out);
    assert_eq!(report["language"], "ja");
    let checks = report["results"][0]["checks"].as_array().unwrap();
    assert_eq!(checks.iter().filter(|c| c["code"] == "ROUTE").count(), 2);
    assert!(checks.iter().any(|c| c["code"] == "DEPENDENCY_UNAVAILABLE"));
    assert!(String::from_utf8(dir.run(&["--lang", "locales/ja.json"]).stdout).unwrap().contains("判定保留"));

    dir.sequence("AnotherEvent");
    let out = dir.run(&["--json"]);
    assert_eq!(json(&out)["language"], "en");
    assert_eq!(out.status.code(), Some(1));
    assert!(json(&out)["results"][0]["checks"].as_array().unwrap().iter().any(|c| c["code"] == "DONE_TRIGGER_MISSING"));
}

#[test]
fn no_input_and_bad_input_are_distinct() {
    let dir = Fixture::new("empty");
    let out = dir.run(&["--json"]);
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(json(&out)["results"][0]["checks"][0]["code"], "NO_HKX");
    let out = dir.run(&["--json", "--part", "not-installed"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(json(&out)["status"], "error");
}

#[test]
fn malformed_hkx_does_not_hide_a_valid_file() {
    let dir = Fixture::new("mixed");
    dir.sequence("PTSF_Fnis_s_done");
    dir.write("meshes/actors/character/behaviors/broken.HKX", b"invalid");
    let out = dir.run(&["--json"]);
    assert_eq!(out.status.code(), Some(1));
    let report = json(&out);
    assert_eq!(report["graph_files"], 1);
    assert_eq!(report["results"][0]["checks"][0]["code"], "HKX_INVALID");
    assert_eq!(report["summary"]["unknown"], 1);
}
