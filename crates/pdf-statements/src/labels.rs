use statementproof_application::{Candidate, Evidence};

use crate::layout::Page;

pub(crate) type Reading<T> = (usize, T);

pub(crate) fn read_labelled<T>(
    pages: &[Page],
    labels: &[&str],
    read: impl Fn(&str) -> Option<T>,
) -> Vec<Reading<T>> {
    let mut readings = Vec::new();
    for page in pages {
        for line in &page.lines {
            for (index, segment) in line.segments.iter().enumerate() {
                let right = line.segments.iter().skip(index).nth(1);
                let reading = labels
                    .iter()
                    .filter_map(|label| after_label(&segment.text, label))
                    .find_map(|rest| {
                        let with = |value: &str| read(&format!("{rest} {value}"));
                        read(&rest)
                            .or_else(|| with(&right?.text))
                            .or_else(|| with(&page.segment_below(line, segment)?.text))
                    });
                readings.extend(reading.map(|value| (page.number, value)));
            }
        }
    }
    readings
}

pub(crate) fn starts_with_label(text: &str, labels: &[&str]) -> bool {
    labels
        .iter()
        .any(|label| after_label(text, label).is_some())
}

fn after_label(text: &str, label: &str) -> Option<String> {
    let mut words = text.split_whitespace();
    for expected in label.split(' ') {
        let word = words.next()?.trim_end_matches([':', '.', ',', '*', '†']);
        if !word
            .chars()
            .flat_map(char::to_lowercase)
            .eq(expected.chars())
        {
            return None;
        }
    }
    let is_filler = |word: &&str| word.chars().all(|c| matches!(c, '.' | '…' | '_' | ':'));
    Some(
        words
            .filter(|word| !is_filler(word))
            .collect::<Vec<_>>()
            .join(" "),
    )
}

pub(crate) fn settle<T: PartialEq>(
    tiers: impl IntoIterator<Item = Vec<Reading<T>>>,
) -> Evidence<T> {
    let readings = tiers.into_iter().find(|tier| !tier.is_empty());
    let mut candidates: Vec<Candidate<T>> = Vec::new();
    for (page, value) in readings.unwrap_or_default() {
        if !candidates.iter().any(|candidate| candidate.value == value) {
            candidates.push(Candidate { value, page });
        }
    }
    candidates.sort_by_key(|candidate| candidate.page);
    match candidates.pop() {
        None => Evidence::NotFound,
        Some(Candidate { value, page }) if candidates.is_empty() => Evidence::Found { value, page },
        Some(last) => {
            candidates.push(last);
            Evidence::Conflicting { candidates }
        }
    }
}
