//! Which language a file is written in.

mod content;
mod shebang;

use std::path::Path;

use super::{Language, Registry};

/// The language found for a file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Detection {
    /// The language to count it as.
    pub language: Language,
    /// Every language it could be, when its content does not settle that.
    pub candidates: Vec<Language>,
}

impl From<Language> for Detection {
    fn from(language: Language) -> Self {
        Self { language, candidates: Vec::new() }
    }
}

impl Registry {
    /// The language of the file at `path` holding `text`.
    ///
    /// Its name decides, then its extension, then for a file without one its `#!` line. Where
    /// languages share an extension, the text decides between them.
    pub fn detect(&self, path: &Path, text: &[u8]) -> Option<Detection> {
        let full = path.file_name()?.to_str()?;
        let name = full.to_ascii_lowercase();
        let named = |name: &str| self.filenames.get(name).copied();
        if let Some(language) = named(full).or_else(|| named(&name)) {
            return Some(language.into());
        }
        let name = name.strip_suffix(".in").filter(|name| name.contains('.')).unwrap_or(&name);
        let visible = name.trim_start_matches('.');
        if !visible.contains('.') {
            let dotfile = || self.extensions.get(visible).filter(|_| name.starts_with('.'));
            let interpreter = shebang::interpreter(text);
            let language = interpreter.and_then(|name| self.interpreters.get(name));
            return language.or_else(dotfile).map(|language| (*language).into());
        }
        for (at, _) in name.match_indices('.') {
            let extension = as_written(&full[..name.len()], at)
                .filter(|written| self.extensions.contains_key(written))
                .unwrap_or(&name[at + 1..]);
            if let Some(language) = self.extensions.get(extension) {
                return Some(content::settle(self, extension, *language, text));
            }
        }
        // `Dockerfile.dev`, `Kconfig.debug`.
        visible.split('.').next().and_then(named).map(Into::into)
    }

    /// Whether [`Registry::detect`] could find a language without reading the file.
    #[cfg(feature = "walk")]
    pub(crate) fn may_detect(&self, path: &Path) -> bool {
        let Some(full) = path.file_name().and_then(|name| name.to_str()) else { return false };
        let name = full.to_ascii_lowercase();
        if self.filenames.contains_key(name.split('.').next().unwrap_or_default()) {
            return true;
        }
        let known = |(at, _): (usize, &str)| {
            let claimed = |extension: &str| {
                let bare = extension.strip_suffix(".in").unwrap_or(extension);
                self.extensions.contains_key(bare)
            };
            claimed(&name[at + 1..]) || as_written(full, at).is_some_and(claimed)
        };
        !name.trim_start_matches('.').contains('.')
            || self.filenames.contains_key(name.as_str())
            || name.match_indices('.').any(known)
    }
}

/// The extension after the dot at `at`, unless the name is all in capitals, as DOS wrote them.
fn as_written(name: &str, at: usize) -> Option<&str> {
    name[..at].contains(|letter: char| letter.is_ascii_lowercase()).then(|| &name[at + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detect(path: &str, text: &str) -> Option<&'static str> {
        let found = Registry::builtin().detect(Path::new(path), text.as_bytes())?;
        assert!(found.candidates.is_empty(), "{path}: {found:?}");
        Some(found.language.name())
    }

    #[test]
    fn names_then_extensions_then_interpreters() {
        for (path, text, name) in [
            ("a/main.rs", "", Some("Rust")),
            ("Makefile", "", Some("Makefile")),
            ("Dockerfile.dev", "", Some("Dockerfile")),
            ("BUILD", "", Some("Bazel")),
            ("Build", "", None),
            ("PklProject", "", Some("Pkl")),
            ("config.toml.in", "", Some("TOML")),
            ("a.blade.php", "", Some("Blade")),
            (".bashrc", "", Some("Bash")),
            (".gitignore", "", Some("Ignore List")),
            (".containerignore", "", Some("Ignore List")),
            ("app.dockerignore", "", Some("Ignore List")),
            ("app.Dockerfile.dockerignore", "", Some("Ignore List")),
            ("run", "#!/usr/bin/env perl\n", Some("Perl")),
            ("run", "text", None),
            ("rs", "", None),
            ("icoFoam.C", "", Some("C++")),
            ("icoFoam.C.in", "", Some("C++")),
            ("fvCFD.H", "", Some("C++ Header")),
            ("2D.C", "", Some("C")),
            ("2D.H", "", Some("C Header")),
            ("a.c", "", Some("C")),
            ("a.CPP", "", Some("C++")),
            ("a.c++m", "", Some("C++ Module")),
            ("a.S", "", Some("GNU Style Assembly")),
            ("a.unheard-of", "#!/bin/sh\n", None),
        ] {
            assert_eq!(detect(path, text), name, "{path}");
        }
    }

    #[test]
    fn content_settles_shared_extensions() {
        for (path, text, name) in [
            ("a.h", "", "C Header"),
            ("a.h", "int a;\n /* using a\n   virtual\n + (b) */\n", "C Header"),
            ("a.h", "namespace a {\nclass B;\n}\n", "C++ Header"),
            ("a.h", "#import <a.h>\n@interface A\n", "Objective-C"),
            ("a.m", "#import \"a.h\"\n", "Objective-C"),
            ("a.m", "% note\nfunction a()\n", "MATLAB"),
            ("a.v", "module a;\nendmodule\n", "Verilog"),
            ("a.v", "fn main() {\n", "V"),
            ("a.d", "import std;\n", "D"),
            ("a.pl", ":- module(a).\n", "Prolog"),
            ("a.pl", "use strict;\n", "Perl"),
            ("a.y", "%{\n%}\n", "Yacc"),
            ("a.inc", "<?php\n", "PHP"),
            ("a.inc", "#!/bin/sh\n", "Shell"),
            ("a.pl", "#!/usr/bin/perl\n%a = ();\n", "Perl"),
            ("a.t", "use v6;\nmy $a;\nsub b {}\n", "Raku"),
            ("a.t", "use strict;\n", "Perl"),
            ("a.m", ":- module a.\n% b\n% c\n", "Mercury"),
            ("a.pp", "unit A;\ninterface\n", "Pascal"),
            ("a.pp", "class a {\n", "Puppet"),
            ("a.spec", "Gem::Specification.new\n", "Ruby"),
            ("a.spec", "Name: a\n", "RPM Specfile"),
            ("a.cfg", "[a]\nb = 1\n", "INI"),
            ("a.x", "SECTIONS\n{\n", "LD Script"),
            ("a.yy", "{\n  \"a\": 1\n}\n", "JSON"),
            ("a.rs", "<?xml version=\"1.0\"?>\n<a/>\n", "XML"),
            ("a.svg", "<?xml version=\"1.0\"?>\n<svg/>\n", "SVG"),
        ] {
            assert_eq!(detect(path, text), Some(name), "{path}: {text}");
        }
    }

    #[test]
    fn an_even_split_is_reported() {
        let found = Registry::builtin().detect(Path::new("a.m"), b"x = 1\n").unwrap();
        assert_eq!(found.language.name(), "MATLAB");
        assert!(found.candidates.len() > 1);
    }

    #[test]
    #[cfg(feature = "walk")]
    fn an_extension_in_capitals_alone_is_read() {
        const FOO: crate::Definition = crate::Definition::new("Foo").extensions(&["Q"]);
        let registry = Registry::default().with(FOO);
        assert!(Registry::builtin().may_detect(Path::new("a.in")));
        for (path, known) in [("a.Q", true), ("a.Q.in", true), ("a.q", false), ("A.Q", false)] {
            assert_eq!(registry.may_detect(Path::new(path)), known, "{path}");
            assert_eq!(registry.detect(Path::new(path), b"").is_some(), known, "{path}");
        }
    }

    #[test]
    fn every_candidate_is_a_language() {
        for name in content::candidates() {
            assert!(Registry::builtin().named(name).is_some(), "{name}");
        }
    }
}
