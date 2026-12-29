use std::collections::HashMap;

use crate::statement_words::{Meaning, meaning_of};

#[derive(Default)]
pub(crate) struct HiddenWords {
    originals: HashMap<String, String>,
}

impl HiddenWords {
    pub(crate) fn hide(&mut self, line: &str) -> String {
        let printed: Vec<&str> = line.split(' ').collect();
        let words: Vec<String> = printed
            .iter()
            .enumerate()
            .map(|(position, word)| {
                let before = printed.get(..position).unwrap_or_default();
                let after = printed
                    .get(position.saturating_add(1)..)
                    .unwrap_or_default();
                (*word, meaning_of(before, word, after))
            })
            .map(|(word, meaning)| match meaning {
                Meaning::PartOfEveryStatement => word.to_owned(),
                Meaning::Amount { is_negative } => {
                    let sign = if is_negative { "-" } else { "" };
                    format!("{sign}{}", self.replace('A', word))
                }
                Meaning::Private => self.replace('W', word),
            })
            .collect();
        words.join(" ")
    }

    pub(crate) fn reveal(&self, text: &str) -> String {
        let words: Vec<&str> = text
            .split_whitespace()
            .map(|word| {
                let code = word.strip_prefix('-').unwrap_or(word);
                self.originals.get(code).map_or(word, String::as_str)
            })
            .collect();
        words.join(" ")
    }

    fn replace(&mut self, kind: char, word: &str) -> String {
        let number = self.originals.len().saturating_add(1);
        let code = format!("{kind}{number}");
        self.originals.insert(code.clone(), word.to_owned());
        code
    }
}
