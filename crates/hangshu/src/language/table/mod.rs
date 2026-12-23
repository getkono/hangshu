//! The built-in languages, by comment style. Names, extensions and the plainer syntaxes derive from
//! tokei's `languages.json`: MIT OR Apache-2.0, copyright 2016 Erin Power and contributors. More
//! names and extensions come from GitHub Linguist: MIT, copyright 2017 GitHub, Inc.

mod c;
mod dash;
mod data;
mod hash;
mod lisp;
mod markup;
mod ml;
mod syntax;

use super::Definition;

pub(super) const FAMILIES: &[&[Definition]] = &[
    c::LANGUAGES,
    dash::LANGUAGES,
    data::LANGUAGES,
    hash::LANGUAGES,
    lisp::LANGUAGES,
    markup::LANGUAGES,
    ml::LANGUAGES,
];
