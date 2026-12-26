#[cfg(feature = "walk")]
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::{borrow::Cow, cell::RefCell, path::Path};

use crate::{
    Detection, Encoding, Facts, FileReport, Issue, Language, Line, Registry, Roles, Rule, Skip,
    decode,
    language::Mode,
    report::Tally,
    role,
    scan::{self, Cells, Context, Sink},
    simd::Masks,
};

thread_local! {
    static POOL: RefCell<Vec<Vec<Masks>>> = const { RefCell::new(Vec::new()) };
}

/// Counts lines.
///
/// ```
/// let report = hangshu::Counter::new().count("a.rs".as_ref(), b"// Hi.\n\nfn main() {}\n")?;
/// let counts = report.counts();
/// assert_eq!((counts.code, counts.comments, counts.blanks), (1, 1, 1));
/// # Ok::<(), hangshu::Skip>(())
/// ```
#[derive(Clone, Debug)]
pub struct Counter {
    registry: Cow<'static, Registry>,
    rule: Rule,
    doc_markup: bool,
    cells_only: bool,
    roles: bool,
    #[cfg(feature = "walk")]
    cancelled: Option<Arc<AtomicBool>>,
}

impl Default for Counter {
    fn default() -> Self {
        Self::new()
    }
}

impl Counter {
    /// A counter with the built-in languages and the default [`Rule`].
    pub fn new() -> Self {
        Self {
            registry: Cow::Borrowed(Registry::builtin()),
            rule: Rule::DEFAULT,
            doc_markup: false,
            cells_only: false,
            roles: true,
            #[cfg(feature = "walk")]
            cancelled: None,
        }
    }

    /// Counts with the languages in `registry`.
    #[must_use]
    pub fn registry(mut self, registry: Registry) -> Self {
        self.registry = Cow::Owned(registry);
        self
    }

    /// Folds lines by `rule`.
    #[must_use]
    pub fn rule(mut self, rule: Rule) -> Self {
        self.rule = rule;
        self
    }

    /// Whether doc comments are filed under Markdown rather than their own language.
    #[must_use]
    pub fn doc_markup(mut self, on: bool) -> Self {
        self.doc_markup = on;
        self
    }

    /// Whether to find test, benchmark, example and generated code. On by default.
    #[must_use]
    pub fn roles(mut self, on: bool) -> Self {
        self.roles = on;
        self
    }

    /// Whether to count only the cells of a Jupyter notebook, as if they were a file of their own,
    /// and not the JSON around them, which also holds what they printed. Off by default, so that the
    /// lines of every file add up to those it has on disk.
    #[must_use]
    pub fn cells_only(mut self, on: bool) -> Self {
        self.cells_only = on;
        self
    }

    /// Stops counting many files soon after `flag` is set, from any thread.
    ///
    /// The report then holds the files counted so far, and
    /// [`TreeReport::cancelled`](crate::TreeReport::cancelled) is set.
    #[cfg(feature = "walk")]
    #[must_use]
    pub fn cancelled_by(mut self, flag: Arc<AtomicBool>) -> Self {
        self.cancelled = Some(flag);
        self
    }

    /// Counts the file at `path`, which holds `bytes`. The path is not opened; its directories
    /// say what the file is for, so it should be relative to the project.
    pub fn count(&self, path: &Path, bytes: &[u8]) -> Result<FileReport, Skip> {
        self.count_below(path, path, bytes)
    }

    /// As [`Counter::count`], also calling `each` with every line and its text, without the
    /// newline.
    pub fn inspect(
        &self,
        path: &Path,
        bytes: &[u8],
        mut each: impl FnMut(Line, &[u8]),
    ) -> Result<FileReport, Skip> {
        let text = decode::decode(bytes).ok_or(Skip::Binary)?;
        let detection = self.registry.detect(path, &text.bytes).ok_or(Skip::Unrecognized)?;
        let cells = self.cells(detection.language, &text.bytes).flatten();
        let mut rows =
            cells.as_ref().map_or(&*text.bytes, |cells| &cells.text).split(|&byte| byte == b'\n');
        let mut each = |line| each(line, rows.next().unwrap_or_default());
        Ok(self.report(detection, path, path, &text, Some(&mut each)))
    }

    /// As [`Counter::count`], where `below` is the part of `path` that says what the file is for.
    pub(crate) fn count_below(
        &self,
        path: &Path,
        below: &Path,
        bytes: &[u8],
    ) -> Result<FileReport, Skip> {
        let text = decode::decode(bytes).ok_or(Skip::Binary)?;
        let detection = self.registry.detect(path, &text.bytes).ok_or(Skip::Unrecognized)?;
        Ok(self.report(detection, path, below, &text, None))
    }

    /// The languages it counts.
    pub fn languages(&self) -> &Registry {
        &self.registry
    }

    /// Counts `bytes` as `language`.
    pub fn count_as(&self, language: Language, bytes: &[u8]) -> FileReport {
        let text = decode::decode(bytes).unwrap_or(decode::Text {
            bytes: Cow::Borrowed(bytes),
            encoding: Encoding::Utf8,
            valid: false,
        });
        self.report(language.into(), Path::new(""), Path::new(""), &text, None)
    }

    /// Calls `each` for every line of `text` in order, and returns the issues found.
    ///
    /// `text` is taken as UTF-8, and roles come from the text alone.
    pub fn scan(&self, language: Language, text: &[u8], mut each: impl FnMut(Line)) -> Vec<Issue> {
        let found = self.find(language, Path::new(""), Path::new(""), text);
        let mut lines = Tallied::new(&found);
        self.run(
            language,
            text,
            &mut Inspected { rule: self.rule, lines: &mut lines, each: &mut each },
        );
        lines.issues
    }

    #[cfg(feature = "walk")]
    pub(crate) fn finds_roles(&self) -> bool {
        self.roles
    }

    #[cfg(feature = "walk")]
    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancelled.as_ref().is_some_and(|flag| flag.load(Ordering::Relaxed))
    }

    /// What `text` and its path say about it, before any line is counted.
    fn find(&self, language: Language, path: &Path, below: &Path, text: &[u8]) -> role::Found {
        if !self.roles {
            return role::Found::default();
        }
        let mut found =
            role::find(language, path, below, text, |sink| self.run(language, text, sink));
        if found.generated.is_some() {
            found.whole |= Roles::GENERATED;
        }
        found
    }

    /// The cells of `text`, if only those count; `Some(None)` if it holds none that can be read.
    fn cells(&self, language: Language, text: &[u8]) -> Option<Option<Cells>> {
        (self.cells_only && language.definition().mode == Mode::Notebook).then(|| Cells::read(text))
    }

    fn run<S: Sink>(&self, language: Language, text: &[u8], sink: &mut S) {
        let docs = if self.doc_markup { self.registry.named("Markdown") } else { None };
        let mut pool = POOL.take();
        let context = Context { registry: &self.registry, docs, pool: &mut pool };
        match self.cells(language, text) {
            Some(Some(cells)) => cells.scan(context, language, sink),
            Some(None) => {
                scan::scan(context, language, text, sink);
                sink.issue(Issue::MalformedNotebook);
            }
            None => scan::scan(context, language, text, sink),
        }
        POOL.set(pool);
    }

    fn report(
        &self,
        detection: Detection,
        path: &Path,
        below: &Path,
        text: &decode::Text<'_>,
        each: Option<&mut dyn FnMut(Line)>,
    ) -> FileReport {
        let Detection { language, candidates } = detection;
        let found = self.find(language, path, below, &text.bytes);
        let mut lines = Tallied::new(&found);
        match each {
            None => self.run(language, &text.bytes, &mut lines),
            Some(each) => {
                let mut lines = Inspected { rule: self.rule, lines: &mut lines, each };
                self.run(language, &text.bytes, &mut lines);
            }
        }
        lines.flush();
        let Tallied { tally, mut issues, .. } = lines;
        if !text.valid {
            issues.push(Issue::InvalidEncoding);
        }
        if !candidates.is_empty() {
            issues.push(Issue::AmbiguousLanguage { candidates });
        }
        FileReport {
            path: path.to_owned(),
            language,
            encoding: text.encoding,
            generated: found.generated,
            issues,
            test_modules: found.test_modules,
            tally,
            rule: self.rule,
        }
    }
}

/// Adds lines up.
struct Tallied<'a> {
    found: &'a role::Found,
    number: u32,
    /// What the lines up to `same_until` are.
    roles: Roles,
    same_until: u32,
    language: Option<Language>,
    /// Lines of `language` and `roles` not in `tally` yet, by facts.
    pending: [u32; 64],
    tally: Tally,
    issues: Vec<Issue>,
}

impl<'a> Tallied<'a> {
    fn new(found: &'a role::Found) -> Self {
        Self {
            found,
            number: 0,
            roles: Roles::NONE,
            same_until: 0,
            language: None,
            pending: [0; 64],
            tally: Tally::default(),
            issues: Vec::new(),
        }
    }

    fn flush(&mut self) {
        let Some(language) = self.language else { return };
        for (facts, lines) in (0u8..).zip(&mut self.pending).filter(|(_, lines)| **lines > 0) {
            let lines = u64::from(std::mem::take(lines));
            self.tally.add(language, self.roles, Facts::from_bits(facts), lines);
        }
    }

    /// Makes sure that `roles` are those of the next line.
    fn turn(&mut self) {
        if self.number >= self.same_until {
            self.flush();
            let next = self.number.saturating_add(1);
            (self.roles, self.same_until) = (self.found.roles(next), self.found.same_until(next));
        }
    }

    fn speak(&mut self, language: Language) {
        if self.language != Some(language) {
            self.flush();
            self.language = Some(language);
        }
    }
}

impl Sink for Tallied<'_> {
    fn line(&mut self, language: Language, facts: Facts) {
        self.turn();
        self.speak(language);
        self.number += 1;
        self.pending[usize::from(facts.bits() & 63)] += 1;
    }

    fn issue(&mut self, issue: Issue) {
        self.issues.push(issue);
    }

    fn takes(&mut self) -> u32 {
        self.turn();
        self.same_until - self.number
    }

    fn run(&mut self, language: Language, facts: Facts, inked: u32, blank: u32) {
        self.speak(language);
        self.number += inked + blank;
        self.pending[usize::from(facts.bits() & 63)] += inked;
        self.pending[usize::from(Facts::BLANK.bits())] += blank;
    }
}

/// Shows every line to `each`, in order, once `lines` has it.
struct Inspected<'a, 'f> {
    rule: Rule,
    lines: &'a mut Tallied<'f>,
    each: &'a mut dyn FnMut(Line),
}

impl Sink for Inspected<'_, '_> {
    fn line(&mut self, language: Language, facts: Facts) {
        self.lines.line(language, facts);
        let Tallied { number, roles, .. } = *self.lines;
        (self.each)(Line { number, kind: self.rule.kind(facts), language, facts, roles });
    }

    fn issue(&mut self, issue: Issue) {
        self.lines.issue(issue);
    }
}
