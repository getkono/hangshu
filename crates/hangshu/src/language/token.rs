/// One piece of a language's lexical syntax: a comment, a string, or something that would
/// otherwise be mistaken for one.
///
/// ```
/// use hangshu::Token;
/// const SYNTAX: &[Token] = &[
///     Token::line("//"),
///     Token::block("/*", "*/").nested("/*"),
///     Token::string("\"", "\"").escape(b'\\'),
/// ];
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub(crate) open: &'static str,
    pub(crate) shape: Shape,
    pub(crate) at: At,
    pub(crate) prefixes: &'static [&'static str],
    pub(crate) word: bool,
    pub(crate) doc: bool,
    pub(crate) spliced: bool,
    pub(crate) lenient: bool,
    pub(crate) unless: &'static [&'static str],
}

/// Where a [`Token`] may start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum At {
    /// Anywhere in code.
    Anywhere,
    /// At the first byte of a line; a block then also ends only there, and takes its whole line.
    LineStart,
    /// Before anything else on its line but whitespace.
    FirstOnLine,
    /// Alone on its line; a block then also ends only on a line of its own.
    AloneOnLine,
    /// At the start of a shell word.
    WordStart,
    /// Not directly after a letter, a digit or `_`.
    NotInWord,
    /// Not next to another operator character, as in Haskell's `-->`.
    NotInOperator,
    /// At the first byte of the file; the closer must then start a line.
    FileStart,
}

/// How a here-document names and ends itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Heredoc {
    /// `<<END`, `<<-END`, `<<'END'`.
    Shell,
    /// `<<END`, `<<~END`, `<<-END`, quoted; a bare word must start upper-case.
    Ruby,
    /// `<<<END`, quoted; code may follow the closing word.
    Php,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Shape {
    Line,
    Block {
        close: &'static str,
        nest: Option<&'static str>,
    },
    Str {
        close: &'static str,
        escape: Escape,
        multiline: bool,
        hole: Option<Hole>,
        greedy: bool,
    },
    /// A quote with `fill` repeated around it: `r##"…"##`.
    Raw {
        quote: &'static str,
        fill: u8,
        min: usize,
    },
    /// A bracket with `fill` repeated inside it: `[==[ … ]==]`.
    Bracket {
        fill: u8,
        comment: bool,
    },
    /// Three or more quotes, closed by as many.
    QuoteRun,
    /// `R"xy( … )xy"`, or with `braces` `{xy| … |xy}`.
    Delimited {
        braces: bool,
    },
    Char {
        primed: bool,
    },
    Skip,
    Heredoc(Heredoc),
    /// `s{…}{…}`: an operator, then this many parts in delimiters of the author's choice.
    Quoted {
        parts: u8,
    },
    Regex {
        after: &'static [&'static str],
    },
    Embed {
        close: &'static str,
        language: &'static str,
        optional: bool,
    },
    Tag {
        embeds: &'static [(&'static str, &'static str)],
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Escape {
    None,
    Byte(u8),
    Doubled,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Hole {
    pub(crate) open: &'static str,
    pub(crate) close: u8,
}

impl Token {
    const fn new(open: &'static str, shape: Shape) -> Self {
        Self {
            open,
            shape,
            at: At::Anywhere,
            prefixes: &[],
            word: false,
            doc: false,
            spliced: false,
            lenient: false,
            unless: &[],
        }
    }

    /// A comment that runs to the end of the line.
    pub const fn line(open: &'static str) -> Self {
        Self::new(open, Shape::Line)
    }

    /// A comment between two markers.
    pub const fn block(open: &'static str, close: &'static str) -> Self {
        Self::new(open, Shape::Block { close, nest: None })
    }

    /// A string that ends at `close` or, unterminated, at the end of its line.
    pub const fn string(open: &'static str, close: &'static str) -> Self {
        let (escape, multiline, hole, greedy) = (Escape::None, false, None, false);
        Self::new(open, Shape::Str { close, escape, multiline, hole, greedy })
    }

    /// A string that runs to the end of the line, like Zig's `\\`.
    pub const fn line_string(open: &'static str) -> Self {
        Self::string(open, "\n")
    }

    /// A raw string: `min` or more `fill` before the quote, and as many after the closing one.
    pub const fn raw(quote: &'static str, fill: u8, min: usize) -> Self {
        Self::new(quote, Shape::Raw { quote, fill, min })
    }

    /// `open`, any number of `fill`, `[`; closed by `]`, as many `fill`, `]`. `open` includes the
    /// first bracket.
    pub const fn bracket(open: &'static str, fill: u8, comment: bool) -> Self {
        Self::new(open, Shape::Bracket { fill, comment })
    }

    /// Three or more double quotes, closed by as many.
    pub const fn quote_run() -> Self {
        Self::new("\"\"\"", Shape::QuoteRun)
    }

    /// C++'s `R"tag( … )tag"`.
    pub const fn delimited() -> Self {
        Self::new("\"", Shape::Delimited { braces: false }).prefixed(&["R"])
    }

    /// OCaml's `{tag| … |tag}`.
    pub const fn delimited_braces() -> Self {
        Self::new("{", Shape::Delimited { braces: true })
    }

    /// A character literal. A quote that does not form one is code.
    pub const fn char() -> Self {
        Self::new("'", Shape::Char { primed: false })
    }

    /// As [`Token::char`], where a quote may also end a name (`x'`).
    pub const fn char_or_prime() -> Self {
        Self::new("'", Shape::Char { primed: true })
    }

    /// Code, together with the byte after it: an escape outside any string.
    pub const fn skip(open: &'static str) -> Self {
        Self::new(open, Shape::Skip)
    }

    /// An operator such as Perl's `q` or `s`, or Ruby's `%w`, followed by `parts` strings in any
    /// delimiters: `q(…)`, `s/…/…/`, `s{…} {…}`.
    pub const fn quoted(open: &'static str, parts: u8) -> Self {
        Self::new(open, Shape::Quoted { parts })
    }

    /// A here-document.
    pub const fn heredoc(style: Heredoc) -> Self {
        let open = if matches!(style, Heredoc::Php) { "<<<" } else { "<<" };
        Self::new(open, Shape::Heredoc(style))
    }

    /// A `/regular expression/`, where a value may start: after an operator, or one of `after`.
    pub const fn regex(after: &'static [&'static str]) -> Self {
        Self::new("/", Shape::Regex { after })
    }

    /// Another language between two markers. The lines strictly between them are counted as it.
    pub const fn embed(open: &'static str, close: &'static str, language: &'static str) -> Self {
        Self::new(open, Shape::Embed { close, language, optional: false })
    }

    /// Markup tags. `embeds` names the elements that hold another language, and their default one.
    pub const fn tag(embeds: &'static [(&'static str, &'static str)]) -> Self {
        Self::new("<", Shape::Tag { embeds })
    }

    /// The same token under another opener.
    pub(crate) const fn renamed(mut self, open: &'static str) -> Self {
        self.open = open;
        self
    }

    /// Restricts where the token may start.
    #[must_use]
    pub const fn at(mut self, at: At) -> Self {
        self.at = at;
        self
    }

    /// Letters that may stand directly before the opener, and belong to it.
    #[must_use]
    pub const fn prefixed(mut self, prefixes: &'static [&'static str]) -> Self {
        self.prefixes = prefixes;
        self
    }

    /// The opener is a word, in any case, and must not run on into a longer one.
    #[must_use]
    pub const fn word(mut self) -> Self {
        self.word = true;
        self
    }

    /// Not a token when one of `words` follows directly.
    #[must_use]
    pub const fn unless(mut self, words: &'static [&'static str]) -> Self {
        self.unless = words;
        self
    }

    /// Documentation. For a string, only where it stands alone as a statement.
    #[must_use]
    pub const fn doc(mut self) -> Self {
        self.doc = true;
        self
    }

    /// A backslash at the end of the line continues the comment.
    #[must_use]
    pub const fn spliced(mut self) -> Self {
        self.spliced = true;
        self
    }

    /// Left open, this is ordinary text, and no issue.
    #[must_use]
    pub const fn lenient(mut self) -> Self {
        self.lenient = true;
        if let Shape::Embed { close, language, .. } = self.shape {
            self.shape = Shape::Embed { close, language, optional: true };
        }
        self
    }

    /// The block comment nests at `open`.
    #[must_use]
    pub const fn nested(mut self, open: &'static str) -> Self {
        if let Shape::Block { close, .. } = self.shape {
            self.shape = Shape::Block { close, nest: Some(open) };
        }
        self
    }

    /// `byte` keeps the string open past whatever follows it.
    #[must_use]
    pub const fn escape(self, byte: u8) -> Self {
        self.string_with(Some(Escape::Byte(byte)), false, None, false)
    }

    /// The closer, written twice, stands for itself.
    #[must_use]
    pub const fn doubled(self) -> Self {
        self.string_with(Some(Escape::Doubled), false, None, false)
    }

    /// The string may span lines.
    #[must_use]
    pub const fn multiline(self) -> Self {
        self.string_with(None, true, None, false)
    }

    /// Code may sit inside the string, from `open` to the matching `close`.
    #[must_use]
    pub const fn hole(self, open: &'static str, close: u8) -> Self {
        self.string_with(None, false, Some(Hole { open, close }), false)
    }

    /// Extra quotes directly before the closer belong to the string.
    #[must_use]
    pub const fn greedy(self) -> Self {
        self.string_with(None, false, None, true)
    }

    const fn string_with(
        mut self,
        with: Option<Escape>,
        lines: bool,
        code: Option<Hole>,
        run: bool,
    ) -> Self {
        if let Shape::Str { close, escape, multiline, hole, greedy } = self.shape {
            self.shape = Shape::Str {
                close,
                escape: if let Some(with) = with { with } else { escape },
                multiline: multiline || lines,
                hole: if code.is_some() { code } else { hole },
                greedy: greedy || run,
            };
        }
        self
    }
}
