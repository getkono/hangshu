use crate::{Counts, Facts, Language, Roles, Rule};

/// How many lines there are of each language, roles and facts.
///
/// Any [`Rule`] can still be applied, and tallies add up, as those of the files in a directory:
///
/// ```
/// use hangshu::{Counter, Roles, Rule, Tally};
///
/// let counter = Counter::new();
/// let mut both = Tally::default();
/// for (path, text) in [("src/a.rs", "fn a() {}\n"), ("tests/b.rs", "fn b() {}\n// b\n")] {
///     both += counter.count(path.as_ref(), text.as_bytes())?.tally();
/// }
/// assert_eq!(both.counts(Rule::DEFAULT).lines(), 3);
/// let shipped = both.only(|_, roles| !roles.intersects(Roles::TEST | Roles::GENERATED));
/// assert_eq!(shipped.counts(Rule::DEFAULT).lines(), 1);
/// # Ok::<(), hangshu::Skip>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct Tally(Vec<Entry>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    language: Language,
    roles: Roles,
    facts: Facts,
    lines: u64,
}

impl Tally {
    pub(crate) fn add(&mut self, language: Language, roles: Roles, facts: Facts, lines: u64) {
        let same = |e: &&mut Entry| (e.language, e.roles, e.facts) == (language, roles, facts);
        match self.0.iter_mut().find(same) {
            Some(entry) => entry.lines += lines,
            None => self.0.push(Entry { language, roles, facts, lines }),
        }
    }

    #[cfg(feature = "walk")]
    pub(crate) fn set_role(&mut self, role: Roles, on: bool) {
        for entry in std::mem::take(&mut self.0) {
            let roles = if on { entry.roles | role } else { entry.roles.without(role) };
            self.add(entry.language, roles, entry.facts, entry.lines);
        }
    }

    /// Every line, folded by `rule`.
    pub fn counts(&self, rule: Rule) -> Counts {
        self.counts_of(rule, |_, _| true)
    }

    /// The lines whose language and roles `keep` accepts.
    #[must_use]
    pub fn only(&self, keep: impl Fn(Language, Roles) -> bool) -> Self {
        Self(self.0.iter().filter(|entry| keep(entry.language, entry.roles)).copied().collect())
    }

    /// The languages there are lines of, each once.
    pub fn languages(&self) -> Vec<Language> {
        let mut languages: Vec<_> = self.0.iter().map(|entry| entry.language).collect();
        languages.sort_unstable();
        languages.dedup();
        languages
    }

    /// The combinations of language and roles there are lines of, each once.
    pub fn parts(&self) -> Vec<(Language, Roles)> {
        let mut parts = Vec::new();
        for entry in &self.0 {
            if !parts.contains(&(entry.language, entry.roles)) {
                parts.push((entry.language, entry.roles));
            }
        }
        parts
    }

    pub(crate) fn counts_of(
        &self,
        rule: Rule,
        matches: impl Fn(Language, Roles) -> bool,
    ) -> Counts {
        let mut counts = Counts::default();
        for entry in self.0.iter().filter(|entry| matches(entry.language, entry.roles)) {
            counts.add(entry.facts, entry.lines, rule);
        }
        counts
    }
}

impl std::ops::AddAssign<&Self> for Tally {
    fn add_assign(&mut self, other: &Self) {
        for entry in &other.0 {
            self.add(entry.language, entry.roles, entry.facts, entry.lines);
        }
    }
}

impl<'a> std::iter::Sum<&'a Self> for Tally {
    fn sum<I: Iterator<Item = &'a Self>>(tallies: I) -> Self {
        tallies.fold(Self::default(), |mut total, next| {
            total += next;
            total
        })
    }
}
