//! English is embedded. A translation file overrides any subset of the same nested keys.
use std::{collections::HashMap, fs, path::Path};

use serde_json::Value;

include!(concat!(env!("OUT_DIR"), "/keys.rs"));

struct Entry {
    path: &'static str,
    name: &'static str,
    english: &'static str,
}

impl Key {
    #[must_use]
    pub const fn path(self) -> &'static str {
        self.entry().path
    }
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.entry().name
    }
    #[must_use]
    pub const fn english(self) -> &'static str {
        self.entry().english
    }
}

#[derive(Debug)]
pub struct Locale {
    name: String,
    translations: HashMap<Key, String>,
}

impl Locale {
    #[must_use]
    pub fn english() -> Self {
        Self { name: "en".into(), translations: HashMap::new() }
    }

    /// # Errors
    /// The path is unreadable or the catalog contains invalid entries.
    pub fn read(path: &Path) -> Result<Self, String> {
        let read = || {
            let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
            let json: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
            let mut translations = HashMap::new();
            let keys = Key::ALL.iter().map(|k| (k.path(), *k)).collect();
            load(&json, "", &keys, &mut translations)?;
            Ok(Self { name: path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), translations })
        };
        read().map_err(|e: String| format!("{}: {e}", path.display()))
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn get(&self, key: Key) -> &str {
        self.translations.get(&key).map_or_else(|| key.english(), String::as_str)
    }
}

fn load(json: &Value, prefix: &str, keys: &HashMap<&str, Key>, out: &mut HashMap<Key, String>) -> Result<(), String> {
    let map = json.as_object().ok_or_else(|| format!("expected object at {prefix}"))?;
    for (name, value) in map {
        let path = format!("{prefix}{name}");
        if name.contains('.') {
            return Err(format!("use nested keys at {path}"));
        }
        if let Some(&key) = keys.get(path.as_str()) {
            let text = value.as_str().ok_or_else(|| format!("expected string at {path}"))?;
            if text.matches("{}").count() != key.english().matches("{}").count() {
                return Err(format!("placeholder count differs at {path}"));
            }
            out.insert(key, text.into());
        } else if value.is_object() && keys.keys().any(|k| k.strip_prefix(&path).is_some_and(|s| s.starts_with('.'))) {
            load(value, &format!("{path}."), keys, out)?;
        } else {
            return Err(format!("unknown translation key {path}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_translation_preserves_english_and_placeholders() {
        let keys = Key::ALL.iter().map(|key| (key.path(), *key)).collect();
        let mut locale = Locale::english();
        let partial = serde_json::json!({"test_mod":{"motion":{"wave":"手を振る"}}});
        load(&partial, "", &keys, &mut locale.translations).unwrap();
        assert_eq!(locale.get(Key::TestModMotionWave), "手を振る");
        assert_eq!(locale.get(Key::CommonReset), "Reset");
        let bad = serde_json::json!({"common":{"only":"missing placeholder"}});
        assert!(load(&bad, "", &keys, &mut locale.translations).is_err());
    }

    #[test]
    fn shipped_translations_cover_the_english_catalog() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
        for entry in fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "json") {
                let locale = Locale::read(&path).unwrap();
                for key in Key::ALL {
                    assert!(locale.translations.contains_key(key), "{}: {}", locale.name(), key.path());
                }
            }
        }
    }
}
