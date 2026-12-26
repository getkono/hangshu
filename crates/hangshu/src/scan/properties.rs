//! Sources assembled from each language's own definition, so what every line is comes for free.

use std::collections::HashMap;

use proptest::prelude::*;

use crate::{
    Counter, Counts, Kind, Language, Registry, Rule, Token,
    language::{At, Escape, Mode, Shape},
};
use Kind::{Blank, Code, Comment};

type Piece = (String, Vec<Kind>);

/// Every opener of `language` that does not hold one of `without`, as text to be ignored.
fn decoys(language: Language, without: &[&str]) -> String {
    let openers = language.definition().syntax.iter().map(|token| token.open);
    let harmless = |open: &&str| {
        let clash =
            |part: &&str| !part.is_empty() && (open.contains(*part) || part.contains(*open));
        !without.iter().any(clash)
    };
    openers.filter(harmless).collect::<Vec<_>>().join(" ")
}

fn comments(language: Language, token: &Token, pieces: &mut Vec<Piece>) {
    let open = token.open;
    match token.shape {
        Shape::Line => {
            let text = decoys(language, &["\\"]);
            pieces.push((format!("{open} {text} z\n"), vec![Comment]));
            // Where this is no comment, what follows it is not hidden.
            let text = if token.at == At::Anywhere { text } else { String::new() };
            pieces.push((format!("x {open} {text} z\n"), vec![Code]));
        }
        Shape::Block { close, nest } => {
            let text = decoys(language, &[open, close, nest.unwrap_or("")]);
            let lines = vec![Comment, Comment, Blank, Comment];
            pieces.push((format!("{open}\nz {text} z\n \t\n{close}\n"), lines));
            if let Some(nest) = nest {
                let body = format!("{open}\n{nest}\nz\n{close}\nz\n{close}\n");
                pieces.push((body, vec![Comment; 6]));
            }
            if token.at == At::Anywhere {
                pieces.push((format!("{open} {text} {close}\n"), vec![Comment]));
                pieces.push((format!("x {open} {text} {close}\n"), vec![Code]));
                pieces.push((format!("{open} z\n{close} x\n"), vec![Comment, Code]));
            }
        }
        _ => {}
    }
}

fn strings(language: Language, token: &Token, pieces: &mut Vec<Piece>) {
    let prefix = token.prefixes.first().unwrap_or(&"");
    let (open, close, multiline, avoid) = match token.shape {
        Shape::Str { close, escape, multiline, hole, .. } => {
            let hole = hole.map_or("", |hole| hole.open);
            let escape = if matches!(escape, Escape::Byte(_)) { "\\" } else { "" };
            (token.open.to_owned(), close.to_owned(), multiline, [close, hole, escape, "`"])
        }
        Shape::Raw { quote, fill, .. } => {
            let fill = char::from(fill).to_string().repeat(2);
            (format!("{fill}{quote}"), format!("{quote}{fill}"), true, [quote, "", "", ""])
        }
        Shape::Bracket { fill, comment: false } => {
            let fill = char::from(fill).to_string().repeat(2);
            (format!("[{fill}["), format!("]{fill}]"), true, ["]", "", "", ""])
        }
        _ => return,
    };
    let text = decoys(language, &avoid);
    if !close.starts_with('\n') {
        pieces.push((format!("x {prefix}{open} {text} {close}\n"), vec![Code]));
    }
    if multiline {
        let close = close.trim_start_matches('\n');
        let body = format!("x {prefix}{open}\n{text} z\n\n{close}\n");
        pieces.push((body, vec![Code, Code, Blank, Code]));
    }
}

fn pieces(language: Language) -> Vec<Piece> {
    let mut pieces = vec![("x\n".to_owned(), vec![Code]), (" \t\n".to_owned(), vec![Blank])];
    for token in language.definition().syntax.iter().filter(|token| token.at != At::FileStart) {
        comments(language, token, &mut pieces);
        strings(language, token, &mut pieces);
    }
    pieces
}

fn kinds(language: Language, source: &[u8]) -> Vec<Kind> {
    let mut kinds = Vec::new();
    Counter::new().scan(language, source, |line| kinds.push(line.kind));
    kinds
}

fn code_languages() -> impl Iterator<Item = Language> {
    let plain = |language: &Language| {
        let definition = language.definition();
        definition.mode == Mode::Code && definition.outside.is_none()
    };
    Registry::builtin().languages().filter(plain)
}

#[test]
fn every_piece_of_every_language_counts_as_built() {
    let mut wrong = Vec::new();
    for language in code_languages() {
        for (source, expected) in pieces(language) {
            let found = kinds(language, source.as_bytes());
            if found != expected {
                wrong
                    .push(format!("{language}: {source:?}\n  want {expected:?}\n  got  {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn pieces_do_not_disturb_each_other(picks in prop::collection::vec(any::<prop::sample::Index>(), 1..12)) {
        for language in code_languages() {
            let pieces = pieces(language);
            let picked: Vec<_> = picks.iter().map(|pick| pick.get(&pieces)).collect();
            let source: String = picked.iter().map(|(source, _)| source.as_str()).collect();
            let expected: Vec<_> = picked.iter().flat_map(|(_, kinds)| kinds.clone()).collect();
            prop_assert_eq!(kinds(language, source.as_bytes()), expected, "{}\n{}", language, source);
        }
    }

    #[test]
    fn any_bytes_give_every_line_once(
        parts in prop::collection::vec((any::<prop::sample::Index>(), prop::collection::vec(any::<u8>(), 0..4)), 0..60),
    ) {
        const NOISE: &[&str] = &[
            "\n", "\r\n", "\n\n", " ", "\t", "\\", "<<A", "\nA\n", "```rust\n", "\n```", "---\n", "{", "}",
            "<script lang=ts>", "</script>", "\u{a0}", "#[cfg(test)]", "mod a", "test", "(", ")", "[", "]",
            "    plain(text)\n", " \t \n", "a line that alone is longer than the block of bytes that is read at once\n", "\u{3000}\n",
            "\"cells\": [{\"cell_type\": \"code\", \"source\": [\n", "\"a\\n\",\n",
        ];
        for language in Registry::builtin().languages() {
            let closers = language.definition().syntax.iter().filter_map(|token| match token.shape {
                Shape::Block { close, .. } | Shape::Str { close, .. } | Shape::Embed { close, .. } => Some(close),
                _ => None,
            });
            let openers = language.definition().syntax.iter().map(|token| token.open);
            let vocabulary: Vec<&str> = NOISE.iter().copied().chain(openers).chain(closers).collect();
            let mut source = Vec::new();
            for (pick, bytes) in &parts {
                source.extend_from_slice(pick.get(&vocabulary).as_bytes());
                source.extend_from_slice(bytes);
            }
            let newlines = source.split(|&byte| byte == b'\n').count() - 1;
            let physical = newlines + usize::from(source.last().is_some_and(|&byte| byte != b'\n'));
            prop_assert_eq!(kinds(language, &source).len(), physical, "{}\n{:?}", language, source);
            let report = Counter::new().count_as(language, &source);
            prop_assert_eq!(report.counts().lines(), physical as u64);
            let mut parts = HashMap::<_, Counts>::new();
            Counter::new().scan(language, &source, |line| {
                parts.entry((line.language.name(), line.roles)).or_default().add(line.facts, 1, Rule::DEFAULT);
            });
            let runs: HashMap<_, _> = report.parts().map(|(of, roles, counts)| ((of.name(), roles), counts)).collect();
            prop_assert_eq!(runs, parts, "in runs, then line by line: {}\n{:?}", language, source);
        }
    }
}
