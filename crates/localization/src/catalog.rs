//! Reuse one path buffer during descent and move translated strings out of the JSON tree.
use super::{HashMap, Key, Value};

pub(super) fn load(json: Value, path: &mut String, out: &mut HashMap<Key, String>) -> Result<(), String> {
    let Value::Object(map) = json else { return Err(format!("expected object at {path}")) };
    let prefix = path.len();
    for (name, value) in map {
        path.push_str(&name);
        if name.contains('.') {
            return Err(format!("use nested keys at {path}"));
        }
        if let Ok(index) = Key::BY_PATH.binary_search_by(|key| key.path().cmp(path.as_str())) {
            let key = Key::BY_PATH[index];
            let Value::String(text) = value else { return Err(format!("expected string at {path}")) };
            if text.matches("{}").count() != key.english().matches("{}").count() {
                return Err(format!("placeholder count differs at {path}"));
            }
            out.insert(key, text);
        } else {
            if !value.is_object() || !is_section(path) {
                return Err(format!("unknown translation key {path}"));
            }
            path.push('.');
            load(value, path, out)?;
        }
        path.truncate(prefix);
    }
    Ok(())
}

fn is_section(path: &str) -> bool {
    Key::BY_PATH.iter().any(|k| k.path().strip_prefix(path).is_some_and(|s| s.starts_with('.')))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sections_must_match_a_whole_path_component() {
        assert!(is_section("common"));
        assert!(!is_section("comm"));
    }
    #[test]
    fn reject_dotted_and_unknown_keys() {
        for json in [serde_json::json!({"common.reset":"x"}), serde_json::json!({"unknown":{}})] {
            assert!(load(json, &mut String::new(), &mut HashMap::new()).is_err());
        }
    }
}
