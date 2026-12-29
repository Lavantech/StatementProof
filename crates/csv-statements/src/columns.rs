use syncengine_domain::Currency;

const SOURCE_ID: &[&str] = &[
    "transaction id",
    "fitid",
    "transaction number",
    "transaction no",
    "transaction reference number",
    "reference number",
    "reference no",
    "ref number",
    "ref no",
];
const TRANSACTION_DATE: &[&str] = &[
    "transaction date",
    "trans date",
    "date of transaction",
    "purchase date",
];
const POSTING_DATE: &[&str] = &[
    "post date",
    "posting date",
    "posted date",
    "date posted",
    "booking date",
    "settlement date",
    "date processed",
    "processed date",
];
const DESCRIPTION: &[&str] = &[
    "description",
    "transaction description",
    "details",
    "transaction details",
    "description 1",
    "payee",
    "merchant",
    "merchant name",
    "narrative",
    "name",
    "memo",
];
const TYPE: &[&str] = &["type", "transaction type", "type of transaction"];
const AMOUNT: &[&str] = &["amount", "transaction amount", "billing amount"];
const DEBIT: &[&str] = &[
    "debit",
    "debits",
    "debit amount",
    "withdrawal",
    "withdrawals",
    "money out",
    "paid out",
];
const CREDIT: &[&str] = &[
    "credit",
    "credits",
    "credit amount",
    "deposit",
    "deposits",
    "money in",
    "paid in",
];

pub(crate) struct Columns {
    pub(crate) count: usize,
    pub(crate) source_id: Option<usize>,
    pub(crate) dates: DateColumns,
    pub(crate) description: usize,
    pub(crate) source_type: Option<usize>,
    pub(crate) amount: AmountColumns,
    pub(crate) currency: CurrencySource,
    pub(crate) unused: Vec<String>,
}

pub(crate) enum DateColumns {
    Posted(usize),
    Transacted(usize),
    Both { transacted: usize, posted: usize },
}

pub(crate) enum AmountColumns {
    Signed(usize),
    OnePerCurrency(Vec<(usize, Currency)>),
    DebitAndCredit { debit: usize, credit: usize },
}

pub(crate) enum CurrencySource {
    Column(usize),
    Header(Currency),
    AmountColumn,
    NotStated,
}

struct ColumnName {
    text: String,
    currency: Option<Currency>,
}

struct MoreThanOne;

impl Columns {
    pub(crate) fn from_names(header: &[&str]) -> Option<Self> {
        let names: Vec<ColumnName> = header.iter().copied().map(ColumnName::new).collect();
        let only = |choices| only_match(&names, choices).ok();

        let dates = match (
            only(TRANSACTION_DATE)?,
            only(POSTING_DATE)?,
            only(&["date"])?,
        ) {
            (Some(transacted), Some(posted), None)
            | (Some(transacted), None, Some(posted))
            | (None, Some(posted), Some(transacted)) => DateColumns::Both { transacted, posted },
            (Some(transacted), None, None) => DateColumns::Transacted(transacted),
            (None, Some(posted), None) | (None, None, Some(posted)) => DateColumns::Posted(posted),
            _ => return None,
        };
        let amount_columns: Vec<usize> = matches(&names, AMOUNT).collect();
        let amount = match (amount_columns.as_slice(), only(DEBIT)?, only(CREDIT)?) {
            ([amount], None, None) => AmountColumns::Signed(*amount),
            ([], Some(debit), Some(credit)) => AmountColumns::DebitAndCredit { debit, credit },
            ([_, _, ..], None, None) => {
                AmountColumns::OnePerCurrency(one_per_currency(&names, &amount_columns)?)
            }
            _ => return None,
        };
        let description = best_match(&names, DESCRIPTION)?;
        let source_type = best_match(&names, TYPE);
        let source_id = best_match(&names, SOURCE_ID);
        let currency_column = only(&["currency", "currency code"])?;

        let mut used = vec![description];
        used.extend(source_type);
        used.extend(source_id);
        used.extend(currency_column);
        match dates {
            DateColumns::Posted(date) | DateColumns::Transacted(date) => used.push(date),
            DateColumns::Both { transacted, posted } => used.extend([transacted, posted]),
        }
        let currency = match (currency_column, &amount) {
            (Some(column), AmountColumns::Signed(_) | AmountColumns::DebitAndCredit { .. }) => {
                CurrencySource::Column(column)
            }
            (None, AmountColumns::Signed(amount)) => currency_in_header(&names, &[*amount])?,
            (None, AmountColumns::DebitAndCredit { debit, credit }) => {
                currency_in_header(&names, &[*debit, *credit])?
            }
            (None, AmountColumns::OnePerCurrency(_)) => CurrencySource::AmountColumn,
            (Some(_), AmountColumns::OnePerCurrency(_)) => return None,
        };
        match &amount {
            AmountColumns::Signed(_) | AmountColumns::OnePerCurrency(_) => {
                used.extend(&amount_columns);
            }
            AmountColumns::DebitAndCredit { debit, credit } => used.extend([*debit, *credit]),
        }
        let unused = header
            .iter()
            .enumerate()
            .filter(|(index, name)| !used.contains(index) && !name.trim().is_empty())
            .map(|(_, name)| name.trim().to_owned())
            .collect();

        Some(Self {
            count: header.len(),
            source_id,
            dates,
            description,
            source_type,
            amount,
            currency,
            unused,
        })
    }
}

impl ColumnName {
    fn new(name: &str) -> Self {
        let lowercase = name.to_lowercase();
        let mut currency = None;
        let words: Vec<&str> = lowercase
            .split(|character: char| !character.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .filter(|word| match Currency::from_code(&word.to_uppercase()) {
                Ok(found) => {
                    currency = Some(found);
                    false
                }
                Err(_) => true,
            })
            .collect();
        let text = if words.is_empty() && currency.is_some() {
            "amount".to_owned()
        } else {
            words.join(" ")
        };
        Self { text, currency }
    }
}

fn matches<'a>(names: &'a [ColumnName], choices: &'a [&str]) -> impl Iterator<Item = usize> + 'a {
    names
        .iter()
        .enumerate()
        .filter(|(_, name)| choices.contains(&name.text.as_str()))
        .map(|(index, _)| index)
}

fn only_match(names: &[ColumnName], choices: &[&str]) -> Result<Option<usize>, MoreThanOne> {
    let mut found = matches(names, choices);
    let first = found.next();
    match found.next() {
        Some(_) => Err(MoreThanOne),
        None => Ok(first),
    }
}

fn best_match(names: &[ColumnName], choices: &[&str]) -> Option<usize> {
    choices
        .iter()
        .find_map(|choice| matches(names, &[choice]).next())
}

fn one_per_currency(names: &[ColumnName], columns: &[usize]) -> Option<Vec<(usize, Currency)>> {
    let mut found: Vec<(usize, Currency)> = Vec::new();
    for column in columns {
        let currency = names.get(*column)?.currency?;
        if found.iter().any(|(_, earlier)| *earlier == currency) {
            return None;
        }
        found.push((*column, currency));
    }
    Some(found)
}

fn currency_in_header(names: &[ColumnName], amount_columns: &[usize]) -> Option<CurrencySource> {
    let mut stated = amount_columns
        .iter()
        .filter_map(|column| names.get(*column)?.currency);
    let Some(first) = stated.next() else {
        return Some(CurrencySource::NotStated);
    };
    stated
        .all(|currency| currency == first)
        .then_some(CurrencySource::Header(first))
}
