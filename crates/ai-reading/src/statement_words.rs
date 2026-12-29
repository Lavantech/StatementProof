use syncengine_domain::Currency;

const WORDS: &str = include_str!("statement_words.txt");
const MONTHS: &str = include_str!("month_names.txt");
const LONGEST_MONTH_OR_DAY: usize = 2;
const LENGTH_OF_A_YEAR: usize = 4;
const DIGITS_OF_CENTS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Meaning {
    PartOfEveryStatement,
    Amount { is_negative: bool },
    Private,
}

pub(crate) fn meaning_of(before: &[&str], word: &str, next: Option<&str>) -> Meaning {
    let is_symbol = !word.contains(char::is_alphanumeric);
    if is_symbol
        || is_statement_word(word)
        || is_part_of_a_date(word)
        || (is_year(without_end_mark(word)) && is_beside_a_month(before, next))
    {
        Meaning::PartOfEveryStatement
    } else if is_amount(word) {
        Meaning::Amount {
            is_negative: word.contains(['-', '–', '−', '(']) || word.ends_with("CR"),
        }
    } else {
        Meaning::Private
    }
}

fn is_statement_word(word: &str) -> bool {
    let word = word.trim_matches(|letter: char| !letter.is_alphanumeric());
    let is_known = |part: &str| {
        Currency::from_code(part).is_ok() || is_listed(WORDS, part) || is_listed(MONTHS, part)
    };
    word.split('/').all(is_known)
}

fn is_listed(list: &str, word: &str) -> bool {
    list.split_whitespace()
        .any(|known| known.eq_ignore_ascii_case(word))
}

fn is_beside_a_month(before: &[&str], next: Option<&str>) -> bool {
    let is_month = |word: &str| is_listed(MONTHS, without_end_mark(word));
    let follows_a_month = match before {
        [.., month, day] if is_month_or_day(without_end_mark(day)) => is_month(month),
        [.., month] => is_month(month),
        [] => false,
    };
    follows_a_month || next.is_some_and(is_month)
}

fn without_end_mark(word: &str) -> &str {
    word.trim_end_matches([',', '.'])
}

fn is_part_of_a_date(word: &str) -> bool {
    let word = without_end_mark(word);
    let parts: Vec<&str> = word.split(['/', '-', '.']).collect();
    let years = parts.iter().filter(|part| is_year(part)).count();
    let others = parts.iter().filter(|part| is_month_or_day(part)).count();
    match parts.len() {
        1 => others == 1,
        2 => others == 2 && !word.contains('.'),
        3 => (years == 1 && others == 2) || others == 3,
        _ => false,
    }
}

fn is_year(part: &str) -> bool {
    part.len() == LENGTH_OF_A_YEAR
        && is_number(part)
        && (part.starts_with("19") || part.starts_with("20"))
}

fn is_month_or_day(part: &str) -> bool {
    (1..=LONGEST_MONTH_OR_DAY).contains(&part.len()) && is_number(part)
}

fn is_amount(word: &str) -> bool {
    let number = word.trim_matches(|letter: char| !letter.is_ascii_digit());
    number
        .rsplit_once(['.', ','])
        .is_some_and(|(whole, cents)| {
            cents.len() == DIGITS_OF_CENTS
                && is_number(cents)
                && whole
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || b".,".contains(&byte))
        })
}

fn is_number(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}
