use crate::private_debug;

const LONGEST_TEXT: usize = 40;
const INSIDE_A_NUMBER: [char; 6] = ['.', ',', '\'', '’', ' ', '\u{a0}'];

#[derive(Clone, Default, PartialEq, Eq)]
pub struct ForeignDetails {
    pub amount: Option<String>,
    pub currency: Option<String>,
    pub exchange_rate: Option<String>,
}

impl ForeignDetails {
    #[must_use]
    pub fn read(&self) -> Option<Self> {
        Some(Self {
            amount: read_if_printed(self.amount.as_deref(), number_in)?,
            currency: read_if_printed(self.currency.as_deref(), currency_in)?,
            exchange_rate: read_if_printed(self.exchange_rate.as_deref(), number_in)?,
        })
    }

    #[must_use]
    pub fn or(self, other: Self) -> Self {
        Self {
            amount: self.amount.or(other.amount),
            currency: self.currency.or(other.currency),
            exchange_rate: self.exchange_rate.or(other.exchange_rate),
        }
    }
}

fn read_if_printed(
    printed: Option<&str>,
    read: fn(&str) -> Option<&str>,
) -> Option<Option<String>> {
    match printed {
        None => Some(None),
        Some(text) => {
            let found = read(text).filter(|found| found.chars().count() <= LONGEST_TEXT)?;
            Some(Some(found.to_owned()))
        }
    }
}

fn number_in(text: &str) -> Option<&str> {
    let is_digit = |letter: char| letter.is_ascii_digit();
    let first_digit = text.find(is_digit)?;
    let has_no_whole_part = text
        .get(..first_digit)?
        .strip_suffix('.')
        .is_some_and(|before| !before.ends_with(char::is_alphabetic));
    let start = first_digit.checked_sub(has_no_whole_part.into())?;
    let number = text.get(start..=text.rfind(is_digit)?)?;
    let is_one_number = number
        .chars()
        .all(|letter| is_digit(letter) || INSIDE_A_NUMBER.contains(&letter));
    is_one_number.then_some(number)
}

fn currency_in(text: &str) -> Option<&str> {
    let is_around = |letter: char| {
        letter.is_numeric()
            || letter.is_whitespace()
            || letter.is_ascii_punctuation() && letter != '$'
    };
    let name = text.trim_matches(is_around);
    let is_a_name = !name.is_empty()
        && !name.contains(|letter: char| letter.is_numeric() || letter.is_control());
    is_a_name.then_some(name)
}

private_debug!(ForeignDetails {});
