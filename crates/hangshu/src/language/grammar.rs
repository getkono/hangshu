use super::{
    Definition, Mode, Token,
    token::{At, Escape, Shape},
};
use crate::{Facts, simd::ByteSet};

/// A definition's syntax, indexed by the byte that gives each token away.
#[derive(Debug)]
pub(crate) struct Grammar {
    heads: [u8; 256],
    groups: Vec<Vec<Head>>,
    pub(crate) events: ByteSet,
    /// Line-comment markers made only of punctuation.
    pub(crate) markers: Vec<&'static str>,
    /// Whether ` * ` continues a block comment.
    pub(crate) starred: bool,
    /// Whether a string is documentation when it is a statement, so outside every bracket.
    pub(crate) docstrings: bool,
}

/// A token, and what tells at a glance whether it starts somewhere.
#[derive(Debug)]
pub(crate) struct Head {
    /// The first eight bytes of the opener, and which of them there are.
    open: u64,
    mask: u64,
    pub(crate) quick: Option<Quick>,
    pub(crate) token: Token,
}

/// The tokens nearly all others are, without a condition on where they start.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Quick {
    Line { facts: Facts, spliced: bool },
    Quote { close: u8, escape: Option<u8>, doc: bool },
}

impl Head {
    fn new(token: Token) -> Self {
        let mut open = [0; 8];
        let length = token.open.len().min(8);
        open[..length].copy_from_slice(&token.open.as_bytes()[..length]);
        // Words match in any case, which only the full comparison knows.
        let mask = if token.word { 0 } else { !0 >> (64 - 8 * length) };
        Self { open: u64::from_le_bytes(open), mask, quick: Quick::of(&token), token }
    }

    /// Whether the token could start where the next eight bytes are `here`.
    pub(crate) fn fits(&self, here: u64) -> bool {
        (here ^ self.open) & self.mask == 0
    }
}

impl Quick {
    fn of(token: &Token) -> Option<Self> {
        if token.word
            || token.at != At::Anywhere
            || !token.unless.is_empty()
            || token.open.len() > 8
        {
            return None;
        }
        match token.shape {
            Shape::Line if token.prefixes.is_empty() => {
                let facts = if token.doc { Facts::COMMENT | Facts::DOC } else { Facts::COMMENT };
                Some(Self::Line { facts, spliced: token.spliced })
            }
            Shape::Str { close, escape, hole: None, greedy: false, .. } => {
                let &[close] = close.as_bytes() else { return None };
                let escape = match escape {
                    Escape::None => None,
                    Escape::Byte(byte) => Some(byte),
                    Escape::Doubled => return None,
                };
                (close != b'\n').then_some(Self::Quote { close, escape, doc: token.doc })
            }
            _ => None,
        }
    }
}

impl Grammar {
    pub(crate) fn new(definition: &Definition) -> Self {
        let mut heads = [0; 256];
        let mut groups: Vec<Vec<Head>> = Vec::new();
        let mut events = Vec::new();
        for token in definition.syntax {
            let head = token.open.as_bytes()[0];
            let both = [head, head.to_ascii_lowercase(), head.to_ascii_uppercase()];
            for &head in if token.word { &both[1..] } else { &both[..1] } {
                let slot = &mut heads[usize::from(head)];
                if *slot == 0 {
                    groups.push(Vec::new());
                    *slot = u8::try_from(groups.len()).expect("a syntax has few distinct openers");
                }
                groups[usize::from(*slot) - 1].push(Head::new(*token));
                events.push(head);
            }
            token.inner_bytes(&mut events);
        }
        if definition.mode == Mode::Prose {
            events.extend(*b"`~");
        }
        for group in &mut groups {
            group.sort_by_key(|Head { token, .. }| {
                (std::cmp::Reverse(token.open.len()), token.prefixes.is_empty())
            });
        }
        let line = |token: &&Token| matches!(token.shape, Shape::Line);
        let symbolic = |open: &&str| !open.chars().any(char::is_alphanumeric);
        let lines = definition.syntax.iter().filter(line);
        let markers: Vec<_> = lines.map(|token| token.open.trim()).filter(symbolic).collect();
        let starred = markers.contains(&"//")
            && definition.syntax.iter().any(|token| token.open.starts_with("/*"));
        let docstrings = definition.syntax.iter().any(Token::documents_as_statement);
        Self { heads, groups, events: ByteSet::new(events), markers, starred, docstrings }
    }

    pub(crate) fn tokens(&self, head: u8) -> &[Head] {
        match self.heads[usize::from(head)] {
            0 => &[],
            slot => &self.groups[usize::from(slot) - 1],
        }
    }
}

impl Token {
    pub(crate) fn documents_as_statement(&self) -> bool {
        self.doc && self.at != At::FirstOnLine && matches!(self.shape, Shape::Str { .. })
    }

    /// The bytes that matter once inside the token.
    fn inner_bytes(&self, events: &mut Vec<u8>) {
        match self.shape {
            Shape::Block { close, nest } => {
                events.push(close.as_bytes()[0]);
                events.extend(nest.map(|nest| nest.as_bytes()[0]));
            }
            Shape::Str { close, escape, hole, .. } => {
                events.push(close.as_bytes()[0]);
                if let Escape::Byte(byte) = escape {
                    events.push(byte);
                }
                if let Some(hole) = hole {
                    let open = hole.open.as_bytes();
                    events.extend([open[0], open[open.len() - 1], hole.close]);
                }
            }
            Shape::Bracket { .. } => events.push(b']'),
            Shape::Tag { .. } => events.extend(*b">\"'"),
            _ => {}
        }
    }
}
