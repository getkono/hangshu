//! Languages with `(* *)` comments.

use super::{Definition, syntax::*};
use crate::language::Token;

#[rustfmt::skip]
pub(super) static LANGUAGES: &[Definition] = &[
    Definition::new("Coq").extensions(&["coq"]).syntax(&[Token::block("(*", "*)").nested("(*"), Token::string("\"", "\"").doubled().multiline(), CHAR_OR_PRIME]),
    Definition::new("F#").extensions(&["fs", "fsi", "fsx", "fsscript"]).aliases(&["fsharp"]).syntax(&[SLASHES_DOC, SLASHES, Token::block("(*", "*)").nested("(*"), TRIPLE_RAW, Token::string("@\"", "\"").doubled().multiline(), DOUBLE.multiline(), CHAR_OR_PRIME]).verified(),
    Definition::new("F*").extensions(&["fst", "fsti"]).syntax(&[SLASHES, Token::block("(*", "*)").nested("(*"), DOUBLE.multiline(), CHAR_OR_PRIME]),
    Definition::new("OCaml").extensions(&["ml", "mli", "eliom", "eliomi", "ml4"]).interpreters(&["ocamlrun", "ocamlscript"]).syntax(&[Token::block("(**", "*)").nested("(*").doc(), Token::block("(*", "*)").nested("(*"), Token::delimited_braces(), DOUBLE.multiline(), CHAR_OR_PRIME]).verified(),
    Definition::new("Pascal").extensions(&["pas", "dpr", "dpk", "lpr", "dfm", "pascal"]).interpreters(&["instantfpc"]).aliases(&["delphi"]).syntax(&[SLASHES, Token::block("{", "}"), Token::block("(*", "*)"), Token::string("'", "'").doubled()]).verified(),
    Definition::new("Standard ML (SML)").extensions(&["sml"]).aliases(&["sml"]).syntax(&[Token::block("(*", "*)").nested("(*"), DOUBLE.multiline(), CHAR_OR_PRIME]),
    Definition::new("Ur/Web").extensions(&["ur", "urs"]).syntax(&[Token::block("(*", "*)").nested("(*"), DOUBLE.multiline(), CHAR_OR_PRIME]),
    Definition::new("Wolfram").extensions(&["nb", "wl", "cdf", "ma", "mathematica", "mt", "nbp", "wls"]).interpreters(&["MathKernel", "Mathematica", "MathematicaScript", "WolframKernel", "WolframNB", "math", "wolfram", "wolframscript"]).syntax(&[Token::block("(*", "*)").nested("(*"), DOUBLE.multiline(), CHAR_OR_PRIME]),
];
