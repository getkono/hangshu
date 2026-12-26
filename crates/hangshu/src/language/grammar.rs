use super::{
    Definition, Mode, Token,
    token::{At, Escape, Shape},
};
use crate::simd::ByteSet;

/// A definition's syntax, indexed by the byte that gives each token away.
#[derive(Debug)]
pub(crate) struct Grammar {
    heads: [u8; 256],
    groups: Vec<Vec<Token>>,
    pub(crate) events: ByteSet,
    /// Line-comment markers made only of punctuation.
    pub(crate) markers: Vec<&'static str>,
    /// Whether ` * ` continues a block comment.
    pub(crate) starred: bool,
    /// Whether a string is documentation when it is a statement, so outside every bracket.
    pub(crate) docstrings: bool,
}

impl Grammar {
    pub(crate) fn new(definition: &Definition) -> Self {
        let mut heads = [0; 256];
        let mut groups: Vec<Vec<Token>> = Vec::new();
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
                groups[usize::from(*slot) - 1].push(*token);
                events.push(head);
            }
            token.inner_bytes(&mut events);
        }
        if definition.mode == Mode::Prose {
            events.extend(*b"`~");
        }
        for group in &mut groups {
            group.sort_by_key(|token| {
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

    pub(crate) fn tokens(&self, head: u8) -> &[Token] {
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
