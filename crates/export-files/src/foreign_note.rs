use statementproof_domain::ForeignDetails;

const START: &str = "Foreign ";
const AMOUNT: &str = "amount ";
const CURRENCY: &str = "currency ";
const RATE: &str = "exchange rate ";
const BEFORE_THE_RATE: &str = ", ";

pub(crate) fn write_note(foreign: &ForeignDetails) -> Option<String> {
    let money = match (&foreign.amount, &foreign.currency) {
        (Some(amount), Some(currency)) => Some(format!("{AMOUNT}{amount} {currency}")),
        (Some(amount), None) => Some(format!("{AMOUNT}{amount}")),
        (None, Some(currency)) => Some(format!("{CURRENCY}{currency}")),
        (None, None) => None,
    };
    let rate = foreign.exchange_rate.as_ref();
    let rate = rate.map(|rate| format!("{RATE}{rate}"));
    let parts: Vec<String> = money.into_iter().chain(rate).collect();
    (!parts.is_empty()).then(|| format!("{START}{}", parts.join(BEFORE_THE_RATE)))
}

pub(crate) fn read_note(note: &str) -> Option<ForeignDetails> {
    let details = note.strip_prefix(START)?;
    let (money, exchange_rate) = match details.rsplit_once(RATE) {
        Some(("", rate)) => (None, Some(rate)),
        Some((money, rate)) => (Some(money.strip_suffix(BEFORE_THE_RATE)?), Some(rate)),
        None => (Some(details), None),
    };
    let (amount, currency) = match money {
        Some(money) => read_money(money)?,
        None => (None, None),
    };
    Some(ForeignDetails {
        amount,
        currency,
        exchange_rate: exchange_rate.map(str::to_owned),
    })
}

fn read_money(money: &str) -> Option<(Option<String>, Option<String>)> {
    if let Some(currency) = money.strip_prefix(CURRENCY) {
        return Some((None, Some(currency.to_owned())));
    }
    let money = money.strip_prefix(AMOUNT)?;
    let amount = money.trim_end_matches(|letter: char| !letter.is_ascii_digit());
    let currency = money.strip_prefix(amount)?.strip_prefix(' ');
    Some((Some(amount.to_owned()), currency.map(str::to_owned)))
}
