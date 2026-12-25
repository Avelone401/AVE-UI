//! Name shown to the user.
//!
//! AVE UI is based on Seelen UI and its translations keep the original name, so they can still be
//! updated from that project. The name is replaced while building.
//!
//! `scripts/build/plugins/brand.ts` does the same for the interface: both have to give the same
//! result for `brand.examples.json`.

const APP_NAME: &str = "AVE UI";
const ORIGINAL_NAME: &str = "Seelen";

pub fn apply_brand(text: &str) -> String {
    let text = text.replace("slu-service", "ave-ui-service");
    let mut branded = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(start) = rest.find(ORIGINAL_NAME) {
        branded.push_str(&rest[..start]);
        rest = &rest[start + ORIGINAL_NAME.len()..];
        if continues_identifier(rest) {
            branded.push_str(ORIGINAL_NAME);
            continue;
        }
        branded.push_str(APP_NAME);
        rest = strip_ui(rest);
        // a suffix written together with the name
        if rest.starts_with(char::is_lowercase) {
            branded.push('-');
        }
    }
    branded.push_str(rest);
    branded
}

/// Code names like `SeelenCommand`.
fn continues_identifier(rest: &str) -> bool {
    let mut chars = rest.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
}

/// Removes the second word of the name from the start of `rest`. The long texts are split into
/// lines, so there can be a line break between both words.
fn strip_ui(rest: &str) -> &str {
    let word = rest.trim_start();
    let same_line = !rest[..rest.len() - word.len()].contains('\n');
    let word = word.strip_prefix('-').unwrap_or(word);
    if let Some(after) = word.strip_prefix("UI") {
        // on the next line it can also be a key of the file
        return if same_line || !after.starts_with(':') {
            after
        } else {
            rest
        };
    }
    match word.strip_prefix("Ui").or_else(|| word.strip_prefix("ui")) {
        Some(after) if same_line && !after.starts_with(char::is_lowercase) => after,
        _ => rest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_the_result_of_the_examples() {
        let examples: Vec<(String, String)> =
            serde_json::from_str(include_str!("brand.examples.json")).unwrap();
        assert!(!examples.is_empty());
        for (original, expected) in examples {
            assert_eq!(apply_brand(&original), expected);
        }
    }

    #[test]
    fn no_translation_of_the_app_keeps_the_original_name() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/background/i18n");
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let text = apply_brand(&std::fs::read_to_string(&path).unwrap());
            assert!(!text.contains(ORIGINAL_NAME), "{}", path.display());
            assert!(!text.contains("AVE UI UI"), "{}", path.display());
        }
    }
}
