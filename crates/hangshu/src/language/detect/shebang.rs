/// The program a `#!` line runs, without its directory or version.
pub(super) fn interpreter(text: &[u8]) -> Option<&str> {
    let line = text.strip_prefix(b"#!")?.split(|&byte| byte == b'\n').next()?;
    let mut words = std::str::from_utf8(line).ok()?.split_whitespace();
    let program = |word: &'_ str| word.rsplit('/').next().map(str::len);
    let mut word = words.next()?;
    if word.ends_with("/env") || word == "env" {
        word = words.find(|word| !word.starts_with('-') && !word.contains('='))?;
    }
    let name = &word[word.len() - program(word)?..];
    Some(name.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | '-')))
}

#[cfg(test)]
mod tests {
    #[test]
    fn interpreters() {
        for (line, name) in [
            ("#!/bin/sh", Some("sh")),
            ("#! /usr/bin/env python3.12\n", Some("python")),
            ("#!/usr/bin/env -S A=1 deno run\n", Some("deno")),
            ("#!/usr/bin/perl -w\n", Some("perl")),
            ("#!", None),
            ("# !/bin/sh", None),
        ] {
            assert_eq!(super::interpreter(line.as_bytes()), name, "{line}");
        }
    }
}
