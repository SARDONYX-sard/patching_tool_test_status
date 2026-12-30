//! Check the generated mod against every shipped translation.
use std::path::Path;

use localization::Locale;

pub fn all() -> Result<Vec<Locale>, Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
    let mut locales = vec![Locale::english()];
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") && path.file_stem().is_some_and(|name| name != "en") {
            locales.push(Locale::read(&path)?);
        }
    }
    Ok(locales)
}
