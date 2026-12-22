//! Holds docs/languages.md to the languages there are.

use std::{env, fmt::Write, fs, path::Path};

use hangshu::{Confidence, Registry};

/// Run with `mise run languages` to rewrite the list.
#[test]
fn the_documented_languages_are_the_ones_there_are() {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    if !docs.exists() {
        return; // Not in the published crate.
    }
    let mut languages = Registry::builtin().languages().collect::<Vec<_>>();
    languages.sort_by_key(|language| language.name().to_lowercase());
    let is_tested = |confidence| matches!(confidence, Confidence::Verified);
    let tested = languages.iter().filter(|language| is_tested(language.confidence())).count();
    let mut text = format!(
        "# Languages\n\n{} languages. The {tested} marked ✓ have tests of their own; the rest have a \
         definition, checked only against\nsources generated from it. See [validation](validation.md).\n\n\
         | Language | Tested | Extensions | File names |\n| --- | :-: | --- | --- |\n",
        languages.len()
    );
    let code = |names: &[&str], dot: &str| {
        names.iter().map(|name| format!("`{dot}{name}`")).collect::<Vec<_>>().join(" ")
    };
    for language in languages {
        let name = language.name().replace('|', "\\|").replace('*', "\\*");
        let tested = if is_tested(language.confidence()) { "✓" } else { "" };
        let (extensions, files) =
            (code(language.extensions(), "."), code(language.filenames(), ""));
        writeln!(text, "| {name} | {tested} | {extensions} | {files} |").unwrap();
    }
    let path = docs.join("languages.md");
    if env::var_os("REWRITE_DOCS").is_some() {
        fs::write(&path, &text).unwrap();
    }
    let documented = fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(documented == text, "docs/languages.md is out of date: `mise run languages`");
}
