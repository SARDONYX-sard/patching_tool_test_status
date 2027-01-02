//! Generate the key enum and its English fallback from the workspace catalog.
use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs,
    io::{BufWriter, Write},
    path::PathBuf,
};

use serde_json::Value;

fn collect(node: &Value, path: &str, keys: &mut BTreeMap<String, (String, String)>) -> Result<(), String> {
    match node {
        Value::Object(map) => {
            for (name, value) in map {
                if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                    return Err(format!("invalid key {path}.{name}"));
                }
                let next = if path.is_empty() { name.clone() } else { format!("{path}.{name}") };
                collect(value, &next, keys)?;
            }
        }
        Value::String(text) if !path.is_empty() => {
            let mut ident = String::new();
            for word in path.split(['.', '_']) {
                let mut chars = word.chars();
                if let Some(c) = chars.next() {
                    ident.push(c.to_ascii_uppercase());
                    ident.push_str(&chars.as_str().to_ascii_lowercase());
                }
            }
            if !ident.starts_with(char::is_alphabetic)
                || ident == "Self"
                || keys.insert(ident, (path.into(), text.clone())).is_some()
            {
                return Err(format!("invalid or ambiguous key {path}"));
            }
        }
        _ => return Err(format!("expected a string or object at {path}")),
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    const EN: &str = "../../locales/en.json";
    println!("cargo:rerun-if-changed={EN}");
    let mut keys = BTreeMap::new();
    collect(&serde_json::from_slice(&fs::read(EN)?)?, "", &mut keys)?;
    let dir = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR")?);
    let mut file = BufWriter::new(fs::File::create(dir.join("keys.rs"))?);
    writeln!(file, "#[derive(Clone,Copy,Debug,Eq,PartialEq,Hash)] pub enum Key {{")?;
    for variant in keys.keys() {
        writeln!(file, "{variant},")?;
    }
    writeln!(file, "}} impl Key {{ pub const ALL: &[Self] = &[")?;
    for variant in keys.keys() {
        writeln!(file, "Self::{variant},")?;
    }
    writeln!(file, "];")?;
    // Variant names and dotted paths sort differently. Keep Key::ALL stable.
    let mut paths: Vec<_> = keys.iter().collect();
    paths.sort_unstable_by_key(|(_, (path, _))| path);
    writeln!(file, "const BY_PATH: &[Self] = &[")?;
    for (variant, _) in paths {
        writeln!(file, "Self::{variant},")?;
    }
    writeln!(file, "];")?;
    writeln!(file, "#[allow(clippy::too_many_lines, reason = \"one generated arm per translation key\")]")?;
    writeln!(file, "const fn entry(self) -> Entry {{ match self {{")?;
    for (variant, (path, english)) in &keys {
        let name = path.rsplit('.').next().unwrap_or(path);
        writeln!(file, "Self::{variant} => Entry {{ path: {path:?}, name: {name:?}, english: {english:?} }},")?;
    }
    writeln!(file, "}} }} }}")?;
    file.flush()?;
    Ok(())
}
