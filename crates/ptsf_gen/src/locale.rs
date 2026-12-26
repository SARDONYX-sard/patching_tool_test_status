//! What people read in the game, in each language: English is in the code, the others are in `locales/<tag>.json`.
//!
//! ```json
//! { "right arm up": "右腕を上げる", "Only {}": "{}だけ" }
//! ```
//!
//! - The keys are the English texts. What has no key is shown in English, and `cargo dist` tells it.
//! - `{}` is where a name goes.
//!
//! So a new language is a new file: `cargo dist --lang <tag>` makes the mod in it. A package has one language only.
//!
//! Not translated: names of kinds, formats, events and files, and the results (`OK`, `NG (no ...)`), which are also
//! written to the log, so that the log of one person can be read by another.
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// The language that needs no file.
pub const ENGLISH: &str = "en-US";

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
        Self { tag: ENGLISH.to_owned(), ..Self::default() }
    }

    /// `json`: see the [module](self).
    fn new(tag: &str, json: &str) -> Result<Self, String> {
        let texts = serde_json::from_str(json).map_err(|error| error.to_string())?;
        Ok(Self { tag: tag.to_owned(), texts: Some(texts), ..Self::default() })
    }

    /// The language `tag`: English, or `<tag>.json` of `folder`.
    ///
    /// # Errors
    /// There is no such language, or its file is not as the [module](self) says.
    pub fn read(folder: &Path, tag: &str) -> Result<Self, String> {
        if tag == ENGLISH {
            return Ok(Self::english());
        }

        let tags = tags(folder)?;
        if !tags.iter().any(|known| known == tag) {
            return Err(format!("no language `{tag}`: there are {}", tags.join(", ")));
        }

        let path = folder.join(format!("{tag}.json"));
        let json = std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        Self::new(tag, &json).map_err(|error| format!("{}: {error}", path.display()))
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

/// The languages that there are: English, then the files of `folder`, by their names.
fn tags(folder: &Path) -> Result<Vec<String>, String> {
    let error = |error: std::io::Error| format!("{}: {error}", folder.display());
    let mut tags = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(error)? {
        let path = entry.map_err(error)?.path();
        if path.extension().is_some_and(|extension| extension == "json") {
            tags.push(path.file_stem().unwrap_or_default().to_string_lossy().into_owned());
        }
    }
    tags.sort();
    tags.insert(0, ENGLISH.to_owned());
    Ok(tags)
}

/// All languages of the repository.
#[cfg(test)]
pub fn all() -> Vec<Locale> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
    let tags = tags(&folder).unwrap();
    tags.iter().map(|tag| Locale::read(&folder, tag).unwrap()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_language_is_an_error_that_tells_the_known_ones() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
        let error = Locale::read(&folder, "xx-XX").unwrap_err();
        assert!(error.contains("en-US, ja-JP"), "{error}");
    }

    #[test]
    fn a_text_without_a_translation_is_english() {
        let locale = Locale::new("ja-JP", r#"{ "Reset": "リセット", "Old": "古い" }"#).unwrap();
        assert_eq!((locale.get("Reset"), locale.get("Close")), ("リセット", "Close"));
        assert_eq!(locale.problems(), [r#"ja-JP: not translated: "Close""#, r#"ja-JP: not used: "Old""#]);
        assert_eq!(Locale::english().get("Reset"), "Reset");
        assert!(Locale::new("ja-JP", "[]").is_err());
    }
}
