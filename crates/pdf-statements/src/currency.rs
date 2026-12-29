use statementproof_domain::Currency;

use crate::labels::Reading;
use crate::layout::Page;

const NAMES: [(&str, Currency); 8] = [
    ("canadian dollars", Currency::Cad),
    ("canadian funds", Currency::Cad),
    ("cad", Currency::Cad),
    ("us dollars", Currency::Usd),
    ("u.s. dollars", Currency::Usd),
    ("usd", Currency::Usd),
    ("australian dollars", Currency::Aud),
    ("aud", Currency::Aud),
];

pub(crate) fn take_currency<'a>(words: &[&'a str]) -> (Option<Currency>, Vec<&'a str>) {
    let mut currency = None;
    let others = words
        .iter()
        .copied()
        .filter(|word| match Currency::from_code(word) {
            Ok(found) => {
                currency = Some(found);
                false
            }
            Err(_) => true,
        })
        .collect();
    (currency, others)
}

pub(crate) fn currencies_of_amounts(pages: &[Page]) -> Vec<Reading<Currency>> {
    pages
        .iter()
        .flat_map(|page| page.segments().map(move |segment| (page.number, segment)))
        .filter_map(|(page, segment)| Some((page, stated_for_amounts(&segment.text)?)))
        .collect()
}

fn stated_for_amounts(text: &str) -> Option<Currency> {
    let text = text.to_lowercase();
    let starts_with_amount = ["amount", "all amounts"]
        .iter()
        .any(|start| text.starts_with(start));
    if !starts_with_amount {
        return None;
    }
    let words = format!(
        " {} ",
        text.replace(['(', ')', ',', ':', '$'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    );
    NAMES
        .iter()
        .find(|(name, _)| words.contains(&format!(" {name} ")))
        .map(|(_, currency)| *currency)
}
