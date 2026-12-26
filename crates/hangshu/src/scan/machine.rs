use super::{Context, Sink, heredoc::Body};
use crate::{
    Facts, Issue, Language,
    language::{At, Escape, Grammar, Hole, Mode, Quick, Shape, Token},
    simd,
};

const ZERO_WIDTH: [char; 5] = ['\u{200b}', '\u{200c}', '\u{200d}', '\u{2060}', '\u{feff}'];

/// What each byte of code adds to the number of open brackets. A table, as code comes in spans too
/// short for SIMD, and docstrings make every one of them count.
const NESTING: [i8; 256] = {
    let mut table = [0; 256];
    table[b'(' as usize] = 1;
    table[b'[' as usize] = 1;
    table[b'{' as usize] = 1;
    table[b')' as usize] = -1;
    table[b']' as usize] = -1;
    table[b'}' as usize] = -1;
    table
};

pub(super) struct Scan<'a, S> {
    pub(super) context: Context<'a>,
    pub(super) sink: &'a mut S,
    pub(super) source: &'a [u8],
    pub(super) language: Language,
    pub(super) grammar: &'static Grammar,
    masks: Vec<simd::Masks>,
    /// Some byte is outside ASCII.
    wide: bool,
    /// Everything before this has been accounted for.
    pub(super) at: usize,
    pub(super) line: u32,
    pub(super) line_start: usize,
    /// What the current line holds so far.
    pub(super) facts: Facts,
    /// What a line holds just by being inside the open construct.
    pub(super) open: Facts,
    /// One past the last byte of code or string.
    pub(super) last: usize,
    pub(super) bodies: Vec<Body>,
    /// Here-document openers whose closing word was not found.
    pub(super) misses: u32,
    /// How many string holes, or embedded languages, this is inside.
    pub(super) holes: u32,
    pub(super) depth: u32,
    /// How many brackets are open, where docstrings make that matter.
    pub(super) brackets: i32,
}

/// Where a token was found: its first byte, one past its opener, and its repeat count.
#[derive(Clone, Copy)]
pub(super) struct Found {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) fill: usize,
}

pub(super) fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
}

impl<'a, S: Sink> Scan<'a, S> {
    pub(super) fn new(
        context: Context<'a>,
        language: Language,
        source: &'a [u8],
        sink: &'a mut S,
    ) -> Self {
        let grammar = language.grammar();
        let mut masks = context.pool.pop().unwrap_or_default();
        masks.clear();
        let wide = simd::classify(source, &grammar.events, &mut masks);
        Self {
            context,
            sink,
            source,
            language,
            grammar,
            masks,
            wide,
            at: 0,
            line: 1,
            line_start: 0,
            facts: Facts::NONE,
            open: Facts::NONE,
            last: 0,
            bodies: Vec::new(),
            misses: 0,
            holes: 0,
            depth: 0,
            brackets: 0,
        }
    }

    /// Scans everything, and returns the number of the line after the last.
    pub(super) fn run(mut self) -> u32 {
        match self.language.definition().mode {
            Mode::Code => {
                if self.source.starts_with(b"#!") && self.source.get(2) != Some(&b'[') {
                    self.facts |= Facts::COMMENT;
                    self.at = self.next_newline(0);
                }
                if let Some((language, open)) = self.language.definition().outside {
                    self.outside(language, open);
                }
                self.code(None);
            }
            Mode::Prose => self.prose(),
            Mode::Text => self.text(),
            Mode::Notebook => self.notebook(),
        }
        if self.line_start < self.source.len() {
            self.newline(self.source.len());
        }
        self.context.pool.push(std::mem::take(&mut self.masks));
        self.line
    }

    fn next(&self, from: usize, mask: impl Fn(&simd::Masks) -> u64) -> usize {
        let mut word = from / 64;
        let mut bits = self.masks.get(word).map_or(0, &mask) & (!0 << (from % 64));
        while bits == 0 {
            word += 1;
            let Some(masks) = self.masks.get(word) else { return self.source.len() };
            bits = mask(masks);
        }
        (word * 64 + bits.trailing_zeros() as usize).min(self.source.len())
    }

    /// The next byte that could matter: a newline, or part of a token.
    pub(super) fn next_event(&self, from: usize) -> usize {
        self.next(from, |masks| masks.event)
    }

    pub(super) fn next_newline(&self, from: usize) -> usize {
        self.next(from, |masks| masks.newline)
    }

    /// The last byte in `from..to` that is not whitespace.
    pub(super) fn ink(&self, from: usize, to: usize) -> Option<usize> {
        if from >= to {
            return None;
        }
        let (first, mut word) = (from / 64, (to - 1) / 64);
        let mut bits = self.masks[word].ink & (!0 >> (63 - (to - 1) % 64));
        while bits == 0 && word > first {
            word -= 1;
            bits = self.masks[word].ink;
        }
        let at = (word * 64 + 63).checked_sub(bits.leading_zeros() as usize)?;
        (bits != 0 && at >= from).then_some(at)
    }

    pub(super) fn follows(&self, at: usize, text: &str) -> bool {
        // Compared in place: openers are a few bytes, and rarely match past the first.
        let found = self.source.get(at..at + text.len());
        found.is_some_and(|found| found.iter().eq(text.as_bytes()))
    }

    /// The eight bytes from `at` on, or zeros past the end.
    fn eight(&self, at: usize) -> u64 {
        let rest = &self.source[at..];
        let bytes = rest.first_chunk().copied().unwrap_or_else(|| {
            let mut bytes = [0; 8];
            bytes[..rest.len()].copy_from_slice(rest);
            bytes
        });
        u64::from_le_bytes(bytes)
    }

    pub(super) fn byte(&self, at: usize) -> u8 {
        self.source.get(at).copied().unwrap_or(b'\n')
    }

    pub(super) fn before(&self, at: usize) -> Option<u8> {
        at.checked_sub(1).map(|at| self.source[at])
    }

    /// Accounts for everything up to `to` as code.
    pub(super) fn code_to(&mut self, to: usize) {
        if let Some(at) = self.ink(self.at, to) {
            self.facts |= Facts::CODE;
            self.last = at + 1;
            if self.grammar.docstrings {
                self.count_brackets(at + 1);
            }
        }
        self.at = to;
    }

    #[inline(never)]
    fn count_brackets(&mut self, to: usize) {
        let code = &self.source[self.at..to];
        let change: i32 = code.iter().map(|&byte| i32::from(NESTING[usize::from(byte)])).sum();
        self.brackets = (self.brackets + change).max(0);
    }

    /// Ends the current line at the newline at `at`.
    pub(super) fn newline(&mut self, at: usize) {
        let mut facts = self.facts;
        if facts.has(Facts::CODE) && !self.wide {
            return self.end_line(at, self.language, facts);
        }
        match self.ink(self.line_start, at) {
            None => facts |= Facts::BLANK,
            Some(_) if self.wide && self.looks_blank(at) => facts = self.open | Facts::BLANK,
            Some(last) if !facts.has(Facts::CODE) && self.is_bare(last) => facts |= Facts::BARE,
            Some(_) => {}
        }
        let documents = facts.has(Facts::COMMENT | Facts::DOC) && !facts.has(Facts::CODE);
        let language = self.context.docs.filter(|_| documents).unwrap_or(self.language);
        self.end_line(at, language, facts);
    }

    fn end_line(&mut self, at: usize, language: Language, facts: Facts) {
        self.sink.line(language, facts);
        self.line += 1;
        self.line_start = at + 1;
        self.facts = self.open;
    }

    /// Whether the line shows nothing, though it holds bytes outside ASCII.
    fn looks_blank(&self, end: usize) -> bool {
        let line = self.source[self.line_start..end].trim_ascii_start();
        line.first().is_some_and(|&byte| byte >= 0x80)
            && std::str::from_utf8(line).is_ok_and(|line| {
                line.chars().all(|c| c.is_whitespace() || ZERO_WIDTH.contains(&c))
            })
    }

    fn is_bare(&self, last: usize) -> bool {
        if !self.source[last].is_ascii_punctuation() {
            return false;
        }
        let line = self.source[self.line_start..=last].trim_ascii_start();
        if self.grammar.starred && line.iter().all(|&byte| byte == b'*') {
            return true;
        }
        self.grammar.markers.iter().any(|marker| {
            line.strip_prefix(marker.as_bytes()).is_some_and(|rest| {
                rest.iter().all(|b| matches!(b, b'/' | b'!') || marker.as_bytes().contains(b))
            })
        })
    }

    /// Scans code to the end of the source or, in a string's hole, to its closing byte.
    pub(super) fn code(&mut self, hole: Option<Hole>) {
        let mut nested = 0u32;
        self.plain_lines(Facts::CODE);
        let mut from = self.at;
        loop {
            let at = self.next_event(from);
            if at == self.source.len() {
                return self.code_to(at);
            }
            let byte = self.source[at];
            if byte == b'\n' {
                self.code_to(at);
                self.newline(at);
                self.at = at + 1;
                if !self.bodies.is_empty() {
                    self.heredoc_bodies();
                }
                self.plain_lines(Facts::CODE);
                from = self.at;
                continue;
            }
            if let Some(hole) = hole {
                if byte == hole.close {
                    if nested == 0 {
                        return self.code_to(at);
                    }
                    nested -= 1;
                } else if hole.open.as_bytes().ends_with(&[byte]) {
                    nested += 1;
                }
            }
            let grammar = self.grammar;
            let heads = grammar.tokens(byte);
            let here = if heads.is_empty() { 0 } else { self.eight(at) };
            let consumed = heads.iter().any(|head| {
                head.fits(here)
                    && (head
                        .quick
                        .is_some_and(|quick| self.quick(quick, at, head.token.open.len()))
                        || self.token(&head.token, at))
            });
            from = if consumed { self.at } else { at + 1 };
        }
    }

    /// Ends the lines before the next event, by arithmetic on whole blocks. Those with ink hold
    /// `facts`.
    ///
    /// It only saves time: line by line gives the same, as `properties` checks.
    #[inline]
    pub(super) fn plain_lines(&mut self, facts: Facts) {
        let Some(first) = self.masks.get(self.at / 64) else { return };
        let events = first.event & (!0 << (self.at % 64));
        let is_token_next = events & events.wrapping_neg() & !first.newline != 0;
        if !is_token_next && self.at == self.line_start && (self.facts | self.open).is_empty() {
            self.run_of_lines(facts);
        }
    }

    #[inline(never)]
    fn run_of_lines(&mut self, facts: Facts) {
        let start = self.at;
        let limit = self.sink.takes();
        if limit == 0 {
            return;
        }
        let (mut inked, mut blank, mut carry, mut end) = (0, 0, false, start);
        let mut keep = !0 << (start % 64);
        for (block, masks) in self.masks.iter().enumerate().skip(start / 64) {
            let tokens = masks.event & !masks.newline & keep;
            let before = keep & tokens.wrapping_sub(1) & !tokens;
            let newlines = masks.newline & before;
            let ends = newlines.count_ones();
            let bytes = block * 64..self.source.len().min(block * 64 + 64);
            if inked + blank + ends > limit || self.wide && !self.source[bytes].is_ascii() {
                break;
            }
            // Added to ones everywhere but at newlines, ink carries to the end of its line.
            let (sum, over) = (!newlines).overflowing_add(masks.ink & before);
            let (sum, more) = sum.overflowing_add(u64::from(carry));
            carry = over || more;
            let with_ink = (sum & newlines).count_ones();
            inked += with_ink;
            blank += ends - with_ink;
            if ends > 0 {
                end = block * 64 + 64 - newlines.leading_zeros() as usize;
            }
            if tokens != 0 {
                break;
            }
            keep = !0;
        }
        if end == start {
            return;
        }
        if self.grammar.docstrings {
            while self.at < end {
                let newline = self.next_newline(self.at);
                self.count_brackets(newline);
                self.at = newline + 1;
            }
        }
        if let Some(last) = self.ink(start, end) {
            self.last = last + 1;
        }
        self.sink.run(self.language, facts, inked, blank);
        self.line += inked + blank;
        self.line_start = end;
        self.at = end;
    }

    /// Consumes a token that opens at `at`, unless it takes [`Scan::token`] to read it right.
    #[inline(always)]
    fn quick(&mut self, quick: Quick, at: usize, open: usize) -> bool {
        match quick {
            Quick::Line { facts, spliced } => {
                let end = self.next_newline(at + open);
                if spliced && matches!(self.source[end - 1], b'\\' | b'\r') {
                    return false;
                }
                self.code_to(at);
                self.facts |= facts;
                self.at = end;
                self.sink.hidden(at..end);
            }
            Quick::Quote { close, escape, doc } => {
                // Behind code it is no statement, so no documentation.
                if doc && !self.facts.has(Facts::CODE) {
                    return false;
                }
                let mut from = at + open;
                let end = loop {
                    let next = self.next_event(from);
                    let byte = self.byte(next);
                    if byte == b'\n' {
                        return false;
                    }
                    if Some(byte) == escape {
                        if matches!(self.byte(next + 1), b'\r' | b'\n') {
                            return false;
                        }
                        from = next + 2;
                    } else if byte == close {
                        break next;
                    } else {
                        from = next + 1;
                    }
                };
                self.code_to(at);
                self.facts |= Facts::STRING;
                self.at = end + 1;
                self.last = end + 1;
                self.sink.hidden(at + open..end);
            }
        }
        true
    }

    /// Consumes `token` if it starts at `at`.
    fn token(&mut self, token: &'static Token, at: usize) -> bool {
        let Some(found) = self.find(token, at) else { return false };
        match token.shape {
            Shape::Line => self.line_comment(token, found),
            Shape::Block { close, nest } => self.block_comment(token, found, close, nest),
            Shape::Str { .. } => self.string(token, found),
            Shape::Raw { quote, fill, .. } => {
                let mut close = quote.as_bytes().to_vec();
                close.resize(quote.len() + found.fill, fill);
                self.fenced(found, &close, Facts::STRING);
            }
            Shape::Bracket { fill, comment } => {
                let mut close = vec![fill; found.fill + 2];
                close[0] = b']';
                close[found.fill + 1] = b']';
                self.fenced(found, &close, if comment { Facts::COMMENT } else { Facts::STRING });
            }
            Shape::QuoteRun => {
                self.fenced(found, &vec![b'"'; found.fill], Facts::STRING);
                while self.byte(self.at) == b'"' {
                    self.at += 1;
                }
            }
            Shape::Delimited { braces } => {
                let tag = &self.source[at + 1..found.end - 1];
                let (before, after): (&[u8], &[u8]) =
                    if braces { (b"|", b"}") } else { (b")", b"\"") };
                let close = [before, tag, after].concat();
                self.fenced(found, &close, Facts::STRING);
            }
            Shape::Skip => self.code_to(found.end + usize::from(self.byte(found.end) != b'\n')),
            Shape::Char { primed } => return self.char(at, primed),
            Shape::Heredoc(style) => return self.heredoc(at, style),
            Shape::Quoted { parts } => return self.quoted(found, parts),
            Shape::Regex { after } => return self.regex(at, after),
            Shape::Embed { close, language, optional } => {
                return self.embed(token, found, close, language, optional);
            }
            Shape::Tag { embeds } => return self.tag(at, embeds),
        }
        true
    }

    fn find(&self, token: &Token, at: usize) -> Option<Found> {
        let mut found = Found { start: at, end: at + token.open.len(), fill: 0 };
        if token.word {
            let text = self.source.get(at..found.end)?;
            let bounded = !self.before(at).is_some_and(is_word) && !is_word(self.byte(found.end));
            if !bounded || !text.eq_ignore_ascii_case(token.open.as_bytes()) {
                return None;
            }
        } else if !self.follows(at, token.open) {
            return None;
        }
        match token.shape {
            Shape::Raw { fill, min, .. } => {
                while found.start > self.at && self.source[found.start - 1] == fill {
                    found.start -= 1;
                }
                found.fill = at - found.start;
                if found.fill < min {
                    return None;
                }
            }
            Shape::Bracket { fill, .. } => {
                while self.byte(found.end) == fill {
                    found.end += 1;
                    found.fill += 1;
                }
                if self.byte(found.end) != b'[' {
                    return None;
                }
                found.end += 1;
            }
            Shape::QuoteRun => {
                while self.byte(found.end) == b'"' {
                    found.end += 1;
                }
                found.fill = found.end - at;
            }
            Shape::Delimited { braces } => {
                let tag = self.source[found.end..].iter().take(17);
                let opener = if braces { b'|' } else { b'(' };
                let length = tag.clone().position(|&byte| byte == opener)?;
                let stray = |&byte: &u8| match braces {
                    true => !is_word(byte),
                    false => b" )\\\t\n\"".contains(&byte),
                };
                if tag.take(length).any(stray) {
                    return None;
                }
                found.end += length + 1;
            }
            // `/**/` is a whole comment, not the start of a documentation one.
            Shape::Block { close, .. } if token.doc => {
                let overlap = close.as_bytes()[0] == token.open.as_bytes()[token.open.len() - 1];
                if overlap && self.follows(found.end, &close[1..]) {
                    return None;
                }
            }
            _ => {}
        }
        if !token.prefixes.is_empty() {
            let prefix = token.prefixes.iter().find(|prefix| {
                let start = found.start.wrapping_sub(prefix.len());
                start >= self.at
                    && start < found.start
                    && self.follows(start, prefix)
                    && !self.before(start).is_some_and(is_word)
            });
            match prefix {
                Some(prefix) => found.start -= prefix.len(),
                None if matches!(token.shape, Shape::Str { .. }) => {}
                None => return None,
            }
        }
        let unless = token.unless.iter().any(|word| self.follows(found.end, word));
        (!unless && self.may_start(token.at, found.start, found.end)).then_some(found)
    }

    /// Whether `start..end` sits where `at` allows a token.
    pub(super) fn may_start(&self, at: At, start: usize, end: usize) -> bool {
        let first = || self.ink(self.line_start, start).is_none();
        let operator = |byte: u8| b"!#$%&*+./<=>?@\\^|-~:".contains(&byte);
        match at {
            At::Anywhere => true,
            At::LineStart => start == self.line_start,
            At::FirstOnLine => first(),
            At::AloneOnLine => first() && self.ink(end, self.next_newline(end)).is_none(),
            At::WordStart => self.before(start).is_none_or(|byte| {
                byte.is_ascii_whitespace()
                    || matches!(byte, b';' | b'|' | b'&' | b'(' | b')' | b'`')
            }),
            At::NotInWord => !self.before(start).is_some_and(is_word),
            At::NotInOperator => {
                let last = self.source[end - 1];
                let run = self.source[end..].iter().take_while(|&&byte| byte == last).count();
                !self.before(start).is_some_and(operator) && !operator(self.byte(end + run))
            }
            At::FileStart => start == 0,
        }
    }

    pub(super) fn issue(&mut self, issue: Issue) {
        self.sink.issue(issue);
    }

    /// Whether the newline at `at` follows an odd number of `escape`.
    pub(super) fn is_spliced(&self, at: usize, escape: Escape) -> bool {
        let Escape::Byte(escape) = escape else { return false };
        let line = &self.source[self.line_start..at];
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        line.iter().rev().take_while(|&&byte| byte == escape).count() % 2 == 1
    }
}
