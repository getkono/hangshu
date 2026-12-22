//! Languages with `;` comments.

use super::{Definition, syntax::*};
use crate::language::{At, Token};

#[rustfmt::skip]
pub(super) static LANGUAGES: &[Definition] = &[
    Definition::new("ABNF").extensions(&["abnf"]).syntax(&[Token::line(";")]),
    Definition::new("Arturo").extensions(&["art"]).syntax(&[Token::line(";"), DOUBLE]),
    Definition::new("Assembly").extensions(&["asm"]).syntax(&[Token::line(";"), SLASHES, STARS, DOUBLE.lenient(), SINGLE.lenient()]),
    Definition::new("Autoit").extensions(&["au3"]).syntax(&[Token::line(";"), Token::block("#comments-start", "#comments-end"), Token::block("#cs", "#ce")]),
    Definition::new("Bean").extensions(&["bean", "beancount"]).syntax(&[Token::line(";"), DOUBLE]),
    Definition::new("CIL (SELinux)").extensions(&["cil"]).syntax(&[Token::line(";"), DOUBLE]),
    Definition::new("Clojure").extensions(&["clj"]).syntax(CLOJURE).verified(),
    Definition::new("ClojureC").extensions(&["cljc"]).syntax(CLOJURE),
    Definition::new("ClojureScript").extensions(&["cljs"]).syntax(CLOJURE),
    Definition::new("Common Lisp").extensions(&["lisp", "lsp", "asd"]).syntax(LISP),
    Definition::new("Edn").extensions(&["edn"]).syntax(CLOJURE),
    Definition::new("Emacs Dev Env").extensions(&["ede"]).syntax(&[Token::line(";")]),
    Definition::new("Emacs Lisp").extensions(&["el"]).syntax(&[Token::line(";"), Token::skip("?"), Token::skip("\\"), DOUBLE.multiline()]),
    Definition::new("Fennel").extensions(&["fnl", "fnlm"]).syntax(&[Token::line(";"), Token::skip("?"), Token::skip("\\"), DOUBLE.multiline()]),
    Definition::new("Godot TextScene").extensions(&["tscn"]).syntax(&[Token::line(";")]),
    Definition::new("Hy").extensions(&["hy"]).syntax(&[Token::line(";"), Token::skip("?"), Token::skip("\\"), DOUBLE.multiline()]),
    Definition::new("INI").extensions(&["ini"]).syntax(&[Token::line(";").at(At::FirstOnLine), Token::line("#").at(At::FirstOnLine)]),
    Definition::new("LLVM").extensions(&["ll"]).syntax(&[Token::line(";"), DOUBLE, SINGLE]),
    Definition::new("Module-Definition").extensions(&["def"]).syntax(&[Token::line(";")]),
    Definition::new("Racket").extensions(&["rkt", "scrbl"]).interpreters(&["racket"]).syntax(LISP),
    Definition::new("Scheme").extensions(&["scm", "ss"]).syntax(LISP),
    Definition::new("SRecode Template").extensions(&["srt"]).syntax(&[Token::line(";;")]),
    Definition::new("WebAssembly").extensions(&["wat", "wast"]).syntax(&[Token::line(";;"), DOUBLE, SINGLE]),
];
