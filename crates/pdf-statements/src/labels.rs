use syncengine_application::Evidence;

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
        if word.to_lowercase() != expected {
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
    let Some(readings) = tiers.into_iter().find(|tier| !tier.is_empty()) else {
        return Evidence::NotFound;
    };
    let mut readings = readings.into_iter();
    let Some((page, value)) = readings.next() else {
        return Evidence::NotFound;
    };
    let mut pages: Vec<usize> = readings
        .filter(|(_, other)| *other != value)
        .map(|(page, _)| page)
        .collect();
    if pages.is_empty() {
        return Evidence::Found { value, page };
    }
    pages.push(page);
    pages.sort_unstable();
    pages.dedup();
    Evidence::Conflicting { pages }
}
