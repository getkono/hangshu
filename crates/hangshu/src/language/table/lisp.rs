//! Languages with `;` comments.

use super::{Definition, syntax::*};
use crate::language::{At, Token};

#[rustfmt::skip]
pub(super) static LANGUAGES: &[Definition] = &[
    Definition::new("ABNF").extensions(&["abnf"]).syntax(&[Token::line(";")]),
    Definition::new("Arturo").extensions(&["art"]).syntax(&[Token::line(";"), DOUBLE]),
    Definition::new("Assembly").extensions(&["asm", "a51", "nasm"]).syntax(&[Token::line(";"), SLASHES, STARS, DOUBLE.lenient(), SINGLE.lenient()]),
    Definition::new("Autoit").extensions(&["au3"]).syntax(&[Token::line(";"), Token::block("#comments-start", "#comments-end"), Token::block("#cs", "#ce")]),
    Definition::new("Bean").extensions(&["bean", "beancount"]).syntax(&[Token::line(";"), DOUBLE]),
    Definition::new("CIL (SELinux)").extensions(&["cil"]).syntax(&[Token::line(";"), DOUBLE]),
    Definition::new("Clojure").extensions(&["clj", "boot", "cl2", "cljs.hl", "cljscm", "cljx", "hic"]).interpreters(&["bb"]).filenames(&["riemann.config"]).syntax(CLOJURE).verified(),
    Definition::new("ClojureC").extensions(&["cljc"]).syntax(CLOJURE),
    Definition::new("ClojureScript").extensions(&["cljs"]).syntax(CLOJURE),
    Definition::new("Common Lisp").extensions(&["lisp", "lsp", "asd", "ny", "podsl", "sexp"]).interpreters(&["ccl", "clisp", "ecl", "lisp", "sbcl"]).syntax(LISP),
    Definition::new("Edn").extensions(&["edn"]).syntax(CLOJURE),
    Definition::new("Emacs Dev Env").extensions(&["ede"]).syntax(&[Token::line(";")]),
    Definition::new("Emacs Lisp").extensions(&["el", "eld", "emacs", "emacs.desktop"]).filenames(&[".abbrev_defs", ".emacs", ".emacs.desktop", ".gnus", ".spacemacs", ".viper", "_emacs", "abbrev_defs", "cask", "eask", "project.ede"]).syntax(&[Token::line(";"), Token::skip("?"), Token::skip("\\"), DOUBLE.multiline()]),
    Definition::new("Fennel").extensions(&["fnl", "fnlm"]).interpreters(&["fennel"]).syntax(&[Token::line(";"), Token::skip("?"), Token::skip("\\"), DOUBLE.multiline()]),
    Definition::new("Godot TextScene").extensions(&["tscn", "gdnlib", "gdns", "tres"]).filenames(&["project.godot"]).syntax(&[Token::line(";")]),
    Definition::new("Hy").extensions(&["hy"]).interpreters(&["hy"]).syntax(&[Token::line(";"), Token::skip("?"), Token::skip("\\"), DOUBLE.multiline()]),
    Definition::new("INI").extensions(&["ini", "cnf", "dof", "lektorproject", "mount", "network", "prefs", "service", "socket", "target", "timer", "url"]).filenames(&[".buckconfig", ".codespellrc", ".coveragerc", ".flake8", ".gitreview", ".perlcriticrc", ".pylintrc", "buildozer.spec", "pylintrc", "vlcrc"]).syntax(&[Token::line(";").at(At::FirstOnLine), Token::line("#").at(At::FirstOnLine)]),
    Definition::new("LLVM").extensions(&["ll"]).syntax(&[Token::line(";"), DOUBLE, SINGLE]),
    Definition::new("Module-Definition").extensions(&["def"]).syntax(&[Token::line(";")]),
    Definition::new("Racket").extensions(&["rkt", "scrbl", "rktd", "rktl"]).interpreters(&["racket"]).syntax(LISP).note("What `#;` comments out counts as code."),
    Definition::new("Scheme").extensions(&["scm", "ss", "sld", "sps"]).interpreters(&["bigloo", "chicken", "csi", "gosh", "guile", "r6rs", "scheme"]).syntax(LISP).note("What `#;` comments out counts as code."),
    Definition::new("SRecode Template").extensions(&["srt"]).syntax(&[Token::line(";;")]),
    Definition::new("WebAssembly").extensions(&["wat", "wast"]).syntax(&[Token::line(";;"), DOUBLE, SINGLE]),
];
