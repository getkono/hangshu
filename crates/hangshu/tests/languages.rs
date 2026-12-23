//! Holds docs/languages.md to the languages there are.

use std::{collections::HashMap, env, fmt::Write, fs, path::Path};

use hangshu::{Confidence, Registry};

/// Run with `mise run languages` to rewrite the list.
#[test]
fn the_documented_languages_are_the_ones_there_are() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !root.join("docs").exists() {
        return; // Not in the published crate.
    }
    let results = fs::read_to_string(root.join("validation/results/languages.tsv")).unwrap();
    let compared: HashMap<&str, Vec<u32>> = results
        .lines()
        .skip(1)
        .map(|row| {
            let (name, counts) = row.split_once('\t').unwrap();
            (name, counts.split('\t').map(|count| count.parse().unwrap()).collect())
        })
        .collect();
    let mut languages = Registry::builtin().languages().collect::<Vec<_>>();
    languages.sort_by_key(|language| language.name().to_lowercase());

    let (mut rows, mut tested, mut read, mut totals) = (String::new(), 0, 0, 0);
    let code = |names: &[&str], dot: &str| {
        names.iter().map(|name| format!("`{dot}{name}`")).collect::<Vec<_>>().join(" ")
    };
    for &language in &languages {
        let is_tested = matches!(language.confidence(), Confidence::Verified);
        tested += u32::from(is_tested);
        // Files, lines, contested, by Pygments, by grammar, by tokei, not as tokei.
        let counts = compared.get(language.name()).unwrap_or_else(|| {
            panic!("{} is not in validation/results: `mise run validate`", language.name())
        });
        let (lines, contested) = match counts[..] {
            [_, 0, _, _, _, 0, _] => (String::new(), String::new()),
            [_, 0, _, _, _, _, _] => {
                totals += 1;
                ("totals".into(), String::new())
            }
            [_, lines, contested, ..] => {
                read += 1;
                (lines.to_string(), contested.to_string())
            }
            _ => unreachable!(),
        };
        let name = language.name().replace('|', "\\|").replace('*', "\\*");
        let tested = if is_tested { "✓" } else { "" };
        let extensions = code(language.extensions(), ".");
        let files = code(language.filenames(), "");
        let note = language.note().unwrap_or_default();
        writeln!(
            rows,
            "| {name} | {tested} | {lines} | {contested} | {extensions} | {files} | {note} |"
        )
        .unwrap();
    }
    let text = format!(
        "# Languages\n\n{} languages, from the definitions in the source.\n\n\
         - **Tested**: {tested} have tests of their own.\n\
         - **Compared**: the lines of {read} were compared with what Pygments or a TextMate grammar \
         makes of them, and of\n  {totals} more only tokei's totals. The rest were compared with nothing.\n\
         - **Contested**: lines the others read differently, whoever is right. \
         [Why](../validation/results/contested.tsv).\n\n\
         | Language | Tested | Compared | Contested | Extensions | File names | Notes |\n\
         | --- | :-: | --: | --: | --- | --- | --- |\n{rows}",
        languages.len()
    );
    let path = root.join("docs/languages.md");
    if env::var_os("REWRITE_DOCS").is_some() {
        fs::write(&path, &text).unwrap();
    }
    let documented = fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(documented == text, "docs/languages.md is out of date: `mise run languages`");
}
