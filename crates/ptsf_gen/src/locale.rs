//! What people read in the game, in each language: English is in the code, the others are in `locales/<tag>.json`.
//!
//! ```json
//! { "right arm up": "右腕を上げる", "Only {}": "{}だけ" }
//! ```
//!
//! - The keys are the English texts. What has no key is shown in English, and `cargo dist` tells it.
//! - `{}` is where a name goes.
//! - `English` is the name of the language in the installer.
//!
//! So a new language is a new file: `cargo dist` makes a plugin of it, and the installer asks which one to install.
//!
//! Not translated: names of kinds, formats, events and files, and the results (`OK`, `NG (no ...)`), which are also
//! written to the log, so that the log of one person can be read by another.
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// The texts of one language.
#[derive(Debug, Default)]
pub struct Locale {
    /// e.g. `ja-JP`: the name of the file.
    tag: String,
    /// `None` for English.
    texts: Option<BTreeMap<String, String>>,
    /// The English texts that were asked for.
    used: RefCell<BTreeSet<&'static str>>,
}

impl Locale {
    #[must_use]
    pub fn english() -> Self {
        Self { tag: "en-US".to_owned(), ..Self::default() }
    }

    /// `json`: see the [module](self).
    fn new(tag: &str, json: &str) -> Result<Self, String> {
        let texts = serde_json::from_str(json).map_err(|error| error.to_string())?;
        Ok(Self { tag: tag.to_owned(), texts: Some(texts), ..Self::default() })
    }

    /// English, then those of `folder`, by their names.
    ///
    /// # Errors
    /// The folder or a file cannot be read, or is not as the [module](self) says.
    pub fn read_all(folder: &Path) -> Result<Vec<Self>, String> {
        let error = |path: &Path, error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
        let mut paths = Vec::new();
        for entry in std::fs::read_dir(folder).map_err(|e| error(folder, &e))? {
            paths.push(entry.map_err(|e| error(folder, &e))?.path());
        }
        paths.retain(|path| path.extension().is_some_and(|extension| extension == "json"));
        paths.sort();

        let mut locales = vec![Self::english()];
        for path in paths {
            let tag = path.file_stem().unwrap_or_default().to_string_lossy();
            let json = std::fs::read_to_string(&path).map_err(|e| error(&path, &e))?;
            locales.push(Self::new(&tag, &json).map_err(|e| error(&path, &e))?);
        }
        Ok(locales)
    }

    /// The part of the mod with the plugin in this language, e.g. `core_ja-JP`.
    #[must_use]
    pub fn part(&self) -> String {
        format!("core_{}", self.tag)
    }

    /// An English text in this language.
    #[must_use]
    pub fn get(&self, english: &'static str) -> &str {
        self.used.borrow_mut().insert(english);
        self.texts.as_ref().and_then(|texts| texts.get(english)).map_or(english, String::as_str)
    }

    /// What a translator has to do, once all texts were asked for: those without a key, and the keys that nothing asks
    /// for, as the English text was changed.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        let Some(texts) = &self.texts else { return Vec::new() };
        let used = self.used.borrow();
        let missing = used.iter().filter(|text| !texts.contains_key(**text));
        let unused = texts.keys().filter(|key| !used.contains(key.as_str()));
        let missing = missing.map(|text| format!("{}: not translated: {text:?}", self.tag));
        missing.chain(unused.map(|key| format!("{}: not used: {key:?}", self.tag))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_without_a_translation_is_english() {
        let locale = Locale::new("ja-JP", r#"{ "Reset": "リセット", "Old": "古い" }"#).unwrap();
        assert_eq!((locale.get("Reset"), locale.get("Close")), ("リセット", "Close"));
        assert_eq!(locale.problems(), [r#"ja-JP: not translated: "Close""#, r#"ja-JP: not used: "Old""#]);
        assert_eq!(Locale::english().get("Reset"), "Reset");
        assert!(Locale::new("ja-JP", "[]").is_err());
    }
}
