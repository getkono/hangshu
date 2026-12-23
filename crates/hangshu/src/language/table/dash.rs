//! Languages with `--` comments.

use super::{Definition, syntax::*};
use crate::language::{At, Token};

#[rustfmt::skip]
pub(super) static LANGUAGES: &[Definition] = &[
    Definition::new("8th").extensions(&["8th"]).syntax(&[Token::line("\\ "), Token::line("-- "), Token::block("(*", "*)").nested("(*"), DOUBLE]),
    Definition::new("Ada").extensions(&["ada", "adb", "ads", "pad"]).syntax(&[Token::line("--"), Token::string("\"", "\"").doubled()]),
    Definition::new("Agda").extensions(&["agda"]).syntax(HASKELL),
    Definition::new("Cabal").extensions(&["cabal"]).filenames(&["cabal.config", "cabal.project"]).syntax(HASKELL),
    Definition::new("Cogent").extensions(&["cogent"]).syntax(HASKELL),
    Definition::new("DAML").extensions(&["daml"]).syntax(HASKELL),
    Definition::new("Dhall").extensions(&["dhall"]).syntax(HASKELL),
    Definition::new("Eiffel").syntax(&[Token::line("--"), DOUBLE, CHAR]),
    Definition::new("Elm").extensions(&["elm"]).syntax(&[Token::line("--").at(At::NotInOperator), Token::block("{-", "-}").nested("{-"), TRIPLE, DOUBLE, CHAR_OR_PRIME]),
    Definition::new("Futhark").extensions(&["fut"]).syntax(HASKELL),
    Definition::new("Haskell").extensions(&["hs", "hs-boot", "hsc"]).interpreters(&["runghc", "runhaskell", "runhugs"]).syntax(HASKELL).verified(),
    Definition::new("Idris").extensions(&["idr", "lidr"]).syntax(&[Token::line("|||").doc(), Token::line("--").at(At::NotInOperator), Token::block("{-", "-}").nested("{-"), TRIPLE, DOUBLE, CHAR_OR_PRIME]),
    Definition::new("Isabelle").extensions(&["thy"]).syntax(&[Token::line("--"), Token::block("{*", "*}"), Token::block("(*", "*)"), Token::skip("(*)"), Token::string("‹", "›").multiline(), Token::string("\\<open>", "\\<close>").multiline(), Token::string("''", "''").multiline()]),
    Definition::new("Lean").extensions(&["lean", "hlean"]).syntax(&[Token::line("--"), Token::block("/-", "-/").nested("/-"), Token::block("/--", "-/").nested("/-").doc(), DOUBLE.multiline(), CHAR_OR_PRIME]),
    Definition::new("Lua").extensions(&["lua", "luau", "nse", "p8", "pd_lua", "rbxs", "rockspec", "wlua"]).filenames(&[".luacheckrc"]).interpreters(&["lua", "luajit", "luau"]).syntax(LUA).verified(),
    Definition::new("MoonScript").extensions(&["moon"]).interpreters(&["moon"]).syntax(&[Token::line("--"), Token::bracket("[", b'=', false), DOUBLE, SINGLE]),
    Definition::new("PureScript").extensions(&["purs"]).syntax(HASKELL),
    Definition::new("SQL").extensions(&["sql"]).syntax(&[Token::line("--"), STARS, Token::string("'", "'").doubled().multiline(), Token::string("\"", "\"").doubled().multiline()]).verified().note("`\\'` is an escaped quote, as in MySQL; other dialects end the string there."),
    Definition::new("Unison").extensions(&["u"]).syntax(HASKELL),
];
