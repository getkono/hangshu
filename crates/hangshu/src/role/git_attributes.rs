//! What `.gitattributes` files say about `linguist-generated`.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};

use ignore::{
    Match,
    gitignore::{Gitignore, GitignoreBuilder},
};

use super::Generated;

/// The lines of one file.
struct Rules {
    directory: PathBuf,
    patterns: Gitignore,
    /// By pattern; `None` leaves it to whatever else says so.
    generated: HashMap<String, Option<bool>>,
}

/// The rules for the files below some roots, from there up to the top of their repository.
#[derive(Default)]
pub(crate) struct GitAttributes {
    /// Each root as it was given, and where it really is.
    roots: Vec<(PathBuf, PathBuf)>,
    /// The deepest directory first.
    rules: Vec<Rules>,
}

impl GitAttributes {
    /// `roots` are relative to `base`, and `texts` are the files at and below them, by directory.
    pub(crate) fn new<'r>(
        base: &Path,
        roots: impl IntoIterator<Item = &'r Path>,
        texts: Vec<(PathBuf, String)>,
    ) -> Self {
        let mut attributes = Self::default();
        let mut found = BTreeMap::new();
        for root in roots {
            let from = base.join(root);
            let from = if from.as_os_str().is_empty() { Path::new(".") } else { &from };
            let Ok(real) = from.canonicalize() else { continue };
            let mut above = real.ancestors().skip(1);
            if !is_top(&real)
                && let Some(top) = above.clone().position(is_top)
            {
                for directory in above.by_ref().take(top + 1) {
                    if let Some(text) = read(directory) {
                        found.insert(directory.to_owned(), text);
                    }
                }
            }
            attributes.roots.push((root.to_owned(), real));
        }
        for (directory, text) in texts {
            if let Some(directory) = attributes.real(&directory) {
                found.insert(directory, text);
            }
        }
        // A directory sorts before what is in it, so macros are known where they are used.
        let mut macros = HashMap::new();
        for (directory, text) in found {
            attributes.rules.extend(Rules::new(directory, &text, &mut macros));
        }
        attributes.rules.sort_by_key(|rules| Reverse(rules.directory.components().count()));
        attributes
    }

    fn real(&self, path: &Path) -> Option<PathBuf> {
        self.roots.iter().find_map(|(given, real)| {
            let below = path.strip_prefix(given).ok()?;
            Some(if below.as_os_str().is_empty() { real.clone() } else { real.join(below) })
        })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// `found`, unless a line for `path` says otherwise.
    pub(crate) fn apply(&self, path: &Path, found: Option<Generated>) -> Option<Generated> {
        let Some(real) = self.real(path) else { return found };
        let mut above = self.rules.iter().filter(|rules| real.starts_with(&rules.directory));
        match above.find_map(|rules| rules.decide(&real)) {
            Some(Some(true)) => Some(Generated::Attribute),
            Some(Some(false)) => None,
            _ => found,
        }
    }
}

impl Rules {
    fn new(
        directory: PathBuf,
        text: &str,
        macros: &mut HashMap<String, Option<bool>>,
    ) -> Option<Self> {
        let mut patterns = GitignoreBuilder::new(&directory);
        let mut generated = HashMap::new();
        for line in text.lines() {
            let Some((pattern, attributes)) = split(line) else { continue };
            let states = attributes.split_whitespace().filter_map(|a| state(a, macros));
            let Some(state) = states.reduce(|_, last| last) else { continue };
            if let Some(name) = pattern.strip_prefix("[attr]") {
                macros.insert(name.to_owned(), state);
            } else if !pattern.starts_with('!') && patterns.add_line(None, &pattern).is_ok() {
                generated.insert(pattern, state);
            }
        }
        let patterns = patterns.build().ok().filter(|_| !generated.is_empty())?;
        Some(Self { directory, patterns, generated })
    }

    /// What the last line that matches `path` says.
    fn decide(&self, path: &Path) -> Option<Option<bool>> {
        match self.patterns.matched(path, false) {
            Match::Ignore(glob) => self.generated.get(glob.original()).copied(),
            _ => None,
        }
    }
}

/// Whether a repository starts at `directory`.
fn is_top(directory: &Path) -> bool {
    directory.join(".git").exists()
}

/// The text of the `.gitattributes` in `directory`, if there is one.
pub(crate) fn read(directory: &Path) -> Option<String> {
    std::fs::read_to_string(directory.join(".gitattributes")).ok()
}

/// The pattern of a line, unquoted, and the attributes after it.
fn split(line: &str) -> Option<(String, &str)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let Some(quoted) = line.strip_prefix('"') else {
        let end = line.find(char::is_whitespace)?;
        return Some((line[..end].to_owned(), &line[end..]));
    };
    let mut pattern = String::new();
    let mut characters = quoted.char_indices();
    while let Some((at, character)) = characters.next() {
        match character {
            '"' => return Some((pattern, &quoted[at + 1..])),
            // Git writes other characters as they are, or in octal, which hardly anyone does by hand.
            '\\' => match characters.next()?.1 {
                't' => pattern.push('\t'),
                escaped @ ('"' | '\\') => pattern.push(escaped),
                _ => return None,
            },
            character => pattern.push(character),
        }
    }
    None
}

/// What one attribute says about `linguist-generated`, if anything.
fn state(attribute: &str, macros: &HashMap<String, Option<bool>>) -> Option<Option<bool>> {
    match attribute {
        "linguist-generated" => Some(Some(true)),
        "-linguist-generated" => Some(Some(false)),
        "!linguist-generated" => Some(None),
        _ => match attribute.strip_prefix("linguist-generated=") {
            Some(value) => Some(Some(value != "false")),
            None => macros.get(attribute).copied(),
        },
    }
}
