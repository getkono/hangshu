//! Syntax that languages share.

use crate::language::{At, Heredoc, Token};

pub(super) const HASH: Token = Token::line("#");
pub(super) const SLASHES: Token = Token::line("//");
pub(super) const SLASHES_DOC: Token = Token::line("///").doc();
pub(super) const STARS: Token = Token::block("/*", "*/");
pub(super) const STARS_DOC: Token = Token::block("/**", "*/").doc();
pub(super) const STARS_NESTED: Token = STARS.nested("/*");
pub(super) const HTML_COMMENT: Token = Token::block("<!--", "-->");

pub(super) const DOUBLE: Token = Token::string("\"", "\"").escape(b'\\');
pub(super) const SINGLE: Token = Token::string("'", "'").escape(b'\\');
pub(super) const TRIPLE: Token = Token::string("\"\"\"", "\"\"\"").escape(b'\\').multiline();
pub(super) const TRIPLE_SINGLE: Token = Token::string("'''", "'''").escape(b'\\').multiline();
pub(super) const TRIPLE_RAW: Token = Token::string("\"\"\"", "\"\"\"").multiline().greedy();
pub(super) const BACKTICK: Token = Token::string("`", "`").multiline();
pub(super) const CHAR: Token = Token::char();
pub(super) const CHAR_OR_PRIME: Token = Token::char_or_prime();

const TEMPLATE: Token = BACKTICK.escape(b'\\').hole("${", b'}');
pub(super) const REGEX: Token = Token::regex(&[
    "return",
    "typeof",
    "instanceof",
    "in",
    "of",
    "new",
    "delete",
    "void",
    "throw",
    "case",
    "do",
    "else",
    "yield",
    "await",
]);

pub(super) const CS_INTERPOLATED: Token = DOUBLE.renamed("$\"").hole("{", b'}');
pub(super) const CS_VERBATIM: Token =
    Token::string("$@\"", "\"").doubled().multiline().hole("{", b'}');

pub(super) const C: &[Token] = &[STARS_DOC, SLASHES.spliced(), STARS, DOUBLE, CHAR];
pub(super) const CPP: &[Token] = &[
    SLASHES_DOC,
    STARS_DOC,
    SLASHES.spliced(),
    STARS,
    Token::delimited().prefixed(&["R", "LR", "uR", "UR", "u8R"]),
    DOUBLE,
    CHAR,
];
pub(super) const C_LIKE: &[Token] = &[SLASHES, STARS, DOUBLE];
pub(super) const C_QUOTES: &[Token] = &[SLASHES, STARS, DOUBLE, SINGLE];
pub(super) const JS: &[Token] = &[STARS_DOC, SLASHES, STARS, TEMPLATE, DOUBLE, SINGLE, REGEX];
/// Text between tags may hold a lone quote.
pub(super) const JSX: &[Token] =
    &[STARS_DOC, SLASHES, STARS, TEMPLATE, DOUBLE.lenient(), SINGLE.lenient(), REGEX];

pub(super) const GLIMMER: &[Token] =
    &[HTML_COMMENT, STARS_DOC, SLASHES, STARS, TEMPLATE, DOUBLE.lenient(), SINGLE.lenient(), REGEX];

pub(super) const HASH_ONLY: &[Token] = &[HASH];
pub(super) const HASH_QUOTES: &[Token] = &[HASH, DOUBLE, SINGLE];
/// Those a docstring may have; an f-string or bytes document nothing.
const DOC_PREFIXES: &[&str] = &["r", "u", "R", "U"];
pub(super) const PYTHON: &[Token] = &[
    HASH,
    TRIPLE.doc().prefixed(DOC_PREFIXES),
    TRIPLE_SINGLE.doc().prefixed(DOC_PREFIXES),
    DOUBLE.doc().prefixed(DOC_PREFIXES),
    SINGLE.doc().prefixed(DOC_PREFIXES),
];
pub(super) const POD: [Token; 7] = [
    Token::block("=begin", "=end").at(At::LineStart).doc(),
    Token::block("=pod", "=cut").at(At::LineStart).doc(),
    Token::block("=head", "=cut").at(At::LineStart).doc(),
    Token::block("=over", "=cut").at(At::LineStart).doc(),
    Token::block("=for", "=cut").at(At::LineStart).doc(),
    Token::block("=item", "=cut").at(At::LineStart).doc(),
    Token::block("=encoding", "=cut").at(At::LineStart).doc(),
];
/// These end at a blank line, not at `=cut`; only their first line is told.
pub(super) const RAKU_POD: [Token; 3] = [
    Token::line("=for").at(At::LineStart).doc(),
    Token::line("=head").at(At::LineStart).doc(),
    Token::line("=item").at(At::LineStart).doc(),
];
pub(super) const PERL: &[Token] = &[
    HASH,
    POD[0],
    POD[1],
    POD[2],
    POD[3],
    POD[4],
    POD[5],
    POD[6],
    Token::heredoc(Heredoc::Ruby),
    Token::skip("$"),
    DOUBLE.multiline(),
    SINGLE.multiline(),
    Token::quoted("q", 1),
    Token::quoted("qq", 1),
    Token::quoted("qw", 1),
    Token::quoted("qx", 1),
    Token::quoted("qr", 1),
    Token::quoted("m", 1),
    Token::quoted("s", 2),
    Token::quoted("tr", 2),
    Token::quoted("y", 2),
    Token::regex(&["split", "if", "unless", "and", "or", "not", "return", "grep", "while", "when"]),
];
pub(super) const RUBY: &[Token] = &[
    HASH,
    POD[0],
    Token::heredoc(Heredoc::Ruby),
    DOUBLE.multiline(),
    SINGLE.multiline(),
    Token::quoted("%w", 1),
    Token::quoted("%i", 1),
    Token::quoted("%q", 1),
    Token::quoted("%Q", 1),
    Token::quoted("%r", 1),
    Token::regex(&["if", "unless", "when", "and", "or", "not", "return", "while", "until"]),
];
pub(super) const SHELL: &[Token] = &[
    Token::line("#").at(At::WordStart),
    Token::skip("\\"),
    Token::heredoc(Heredoc::Shell),
    Token::string("$'", "'").escape(b'\\').multiline(),
    DOUBLE.multiline().hole("$(", b')'),
    Token::string("'", "'").multiline(),
];

pub(super) const HASKELL: &[Token] = &[
    Token::line("--").at(At::NotInOperator),
    Token::block("{-", "-}").nested("{-"),
    DOUBLE,
    CHAR_OR_PRIME,
];
pub(super) const LUA: &[Token] = &[
    Token::bracket("--[", b'=', true),
    Token::line("--"),
    Token::bracket("[", b'=', false),
    DOUBLE,
    SINGLE,
];
pub(super) const CLOJURE: &[Token] = &[Token::line(";"), Token::skip("\\"), DOUBLE.multiline()];
pub(super) const LISP: &[Token] = &[
    Token::line(";"),
    Token::block("#|", "|#").nested("#|"),
    Token::skip("#\\"),
    DOUBLE.multiline(),
];

pub(super) const SCRIPTS: Token = Token::tag(&[("script", "JavaScript"), ("style", "CSS")]);
pub(super) const XML: &[Token] =
    &[HTML_COMMENT, Token::string("<![CDATA[", "]]>").multiline(), Token::tag(&[])];
