use crate::{Counts, Facts, Language, Roles, Rule};

/// How many lines hold each combination of facts, so any rule can be applied afterwards.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tally(Vec<Entry>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    language: Language,
    roles: Roles,
    facts: Facts,
    lines: u32,
}

impl Tally {
    pub(crate) fn add(&mut self, language: Language, roles: Roles, facts: Facts, lines: u32) {
        let same = |e: &&mut Entry| (e.language, e.roles, e.facts) == (language, roles, facts);
        match self.0.iter_mut().find(same) {
            Some(entry) => entry.lines += lines,
            None => self.0.push(Entry { language, roles, facts, lines }),
        }
    }

    #[cfg(feature = "walk")]
    pub(crate) fn add_role(&mut self, role: Roles) {
        for entry in std::mem::take(&mut self.0) {
            self.add(entry.language, entry.roles | role, entry.facts, entry.lines);
        }
    }

    pub(crate) fn languages(&self) -> Vec<Language> {
        let mut languages: Vec<_> = self.0.iter().map(|entry| entry.language).collect();
        languages.sort_unstable();
        languages.dedup();
        languages
    }

    pub(crate) fn parts(&self) -> Vec<(Language, Roles)> {
        let mut parts = Vec::new();
        for entry in &self.0 {
            if !parts.contains(&(entry.language, entry.roles)) {
                parts.push((entry.language, entry.roles));
            }
        }
        parts
    }

    pub(crate) fn counts(&self, rule: Rule, matches: impl Fn(Language, Roles) -> bool) -> Counts {
        let mut counts = Counts::default();
        for entry in self.0.iter().filter(|entry| matches(entry.language, entry.roles)) {
            counts.add(entry.facts, u64::from(entry.lines), rule);
        }
        counts
    }
}
