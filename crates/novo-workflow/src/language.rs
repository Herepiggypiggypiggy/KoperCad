//! Dutch aliases for command words (DESIGN.md section 3, "Language").
//!
//! Every command has its English label, keywords and verbs in
//! [`crate::commands`]; this table adds the Dutch words. Both languages
//! always match, whatever the UI language, so a colleague's habit still
//! works: `hernummer pagina` is `renumber page`, `alles accepteren` is
//! `accept all`. Device tags, IEC letter codes, units and potential names
//! are never translated, so nothing here touches them.

/// The Dutch words for one command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aliases {
    /// A command id from [`crate::commands::COMMANDS`].
    pub command: &'static str,
    /// Verb phrases, like the command's English `verbs`.
    pub verbs: &'static [&'static str],
    /// Search words, like the command's English label and keywords.
    pub words: &'static [&'static str],
}

const fn nl(
    command: &'static str,
    verbs: &'static [&'static str],
    words: &'static [&'static str],
) -> Aliases {
    Aliases {
        command,
        verbs,
        words,
    }
}

mod check;
mod draw;
mod edit;
mod export;
mod navigate;
mod project;
mod view;

const AREAS: [&[Aliases]; 7] = [
    project::ENTRIES,
    draw::ENTRIES,
    edit::ENTRIES,
    navigate::ENTRIES,
    view::ENTRIES,
    check::ENTRIES,
    export::ENTRIES,
];

const TOTAL: usize = {
    let mut total = 0;
    let mut a = 0;
    while a < AREAS.len() {
        total += AREAS[a].len();
        a += 1;
    }
    total
};

/// Joins the area tables in order into one array.
const fn merge() -> [Aliases; TOTAL] {
    let mut all = [AREAS[0][0]; TOTAL];
    let mut n = 0;
    let mut a = 0;
    while a < AREAS.len() {
        let mut i = 0;
        while i < AREAS[a].len() {
            all[n] = AREAS[a][i];
            n += 1;
            i += 1;
        }
        a += 1;
    }
    all
}

/// Dutch words per command (the tables of `language/*.rs`, in order).
pub const DUTCH: &[Aliases] = &merge();

/// Dutch command arguments and the English chip each one stands for.
pub const DUTCH_ARGUMENTS: &[(&str, &str)] = &[
    ("pagina", "page"),
    ("hoeken", "corners"),
    ("lijnen", "lines"),
    ("selectie", "selection"),
    ("project", "project"),
];

/// The Dutch words for a command, if it has any.
pub fn dutch(command: &str) -> Option<&'static Aliases> {
    DUTCH.iter().find(|a| a.command == command)
}

/// The English argument chip for a typed argument in either language.
pub fn english_argument(word: &str) -> &str {
    DUTCH_ARGUMENTS
        .iter()
        .find(|(nl, _)| nl.eq_ignore_ascii_case(word))
        .map_or(word, |(_, en)| en)
}

/// The Dutch name of an English argument chip, if it has one.
pub fn dutch_argument(english: &str) -> Option<&'static str> {
    DUTCH_ARGUMENTS
        .iter()
        .find(|(_, en)| *en == english)
        .map(|(nl, _)| *nl)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{COMMANDS, is_known};
    use std::collections::BTreeSet;

    #[test]
    fn every_command_has_dutch_words_once() {
        let mut seen = BTreeSet::new();
        for aliases in DUTCH {
            assert!(is_known(aliases.command), "{}", aliases.command);
            assert!(seen.insert(aliases.command), "{} twice", aliases.command);
            assert!(!aliases.verbs.is_empty() || !aliases.words.is_empty());
        }
        for info in COMMANDS {
            assert!(dutch(info.id).is_some(), "{} has no Dutch words", info.id);
            // A command with English verbs has Dutch verbs too.
            if !info.verbs.is_empty() {
                assert!(!dutch(info.id).unwrap().verbs.is_empty(), "{}", info.id);
            }
        }
    }

    #[test]
    fn verbs_are_lower_case_ascii() {
        // The command field matches verbs case-insensitively by ASCII
        // folding, which keeps byte offsets in the typed text valid.
        for verb in DUTCH.iter().flat_map(|a| a.verbs) {
            assert!(
                verb.is_ascii() && *verb == verb.to_ascii_lowercase(),
                "{verb}"
            );
        }
        for info in COMMANDS {
            for verb in info.verbs {
                assert!(
                    verb.is_ascii() && *verb == verb.to_ascii_lowercase(),
                    "{verb}"
                );
            }
        }
    }

    #[test]
    fn arguments_translate_both_ways() {
        assert_eq!(english_argument("Pagina"), "page");
        assert_eq!(english_argument("page"), "page");
        assert_eq!(dutch_argument("selection"), Some("selectie"));
    }
}
