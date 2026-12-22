use std::{collections::HashMap, sync::LazyLock};

use super::{Definition, Language, table};

/// The languages a counter knows.
///
/// A definition added with [`Registry::with`] takes its names, extensions and file names over from
/// whichever language held them.
#[derive(Clone, Debug, Default)]
pub struct Registry {
    languages: Vec<Language>,
    names: HashMap<String, Language>,
    pub(super) extensions: HashMap<&'static str, Language>,
    pub(super) filenames: HashMap<&'static str, Language>,
    pub(super) interpreters: HashMap<&'static str, Language>,
}

static BUILTIN: LazyLock<Registry> = LazyLock::new(|| {
    let definitions = table::FAMILIES.iter().copied().flatten().cloned();
    definitions.fold(Registry::default(), Registry::with)
});

impl Registry {
    /// Every built-in language.
    pub fn builtin() -> &'static Self {
        &BUILTIN
    }

    /// Adds a language. Its definition is kept until the process ends.
    #[must_use]
    pub fn with(mut self, definition: Definition) -> Self {
        let language = Language::intern(definition);
        let definition = language.definition();
        self.languages.retain(|known| !known.name().eq_ignore_ascii_case(definition.name));
        self.languages.push(language);
        self.names.insert(definition.name.to_ascii_lowercase(), language);
        for alias in definition.aliases {
            self.names.insert((*alias).to_owned(), language);
        }
        let claims = [
            (definition.extensions, &mut self.extensions),
            (definition.filenames, &mut self.filenames),
            (definition.interpreters, &mut self.interpreters),
        ];
        for (keys, map) in claims {
            map.extend(keys.iter().map(|key| (*key, language)));
        }
        self
    }

    /// The language of this name, alias or extension, in any case.
    pub fn named(&self, name: &str) -> Option<Language> {
        let name = name.to_ascii_lowercase();
        self.names.get(&name).or_else(|| self.extensions.get(name.as_str())).copied()
    }

    /// Every language, in no particular order.
    pub fn languages(&self) -> impl Iterator<Item = Language> {
        self.languages.iter().copied()
    }
}
