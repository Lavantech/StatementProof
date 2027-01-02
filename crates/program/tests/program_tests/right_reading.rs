use statementproof_application::ProposedTransaction;
use statementproof_domain::ForeignDetails;
use statementproof_made_up_statements::{KnownTransaction, Line, made_up_statements};

const BETWEEN_COLUMNS: &str = "  ";
pub(crate) const MOST_STATEMENTS: usize = 40;

pub(crate) fn read_right(lines: &[String]) -> Vec<ProposedTransaction> {
    let pages: Vec<Vec<Line>> = made_up_statements(MOST_STATEMENTS)
        .into_iter()
        .flat_map(|statement| statement.pages)
        .collect();
    let page = pages
        .iter()
        .find(|page| is_printed_as(page, lines))
        .unwrap();
    entries(page, lines)
        .map(|(number, known, columns)| {
            let foreign = known.is_foreign().then(|| foreign_details(&lines[number]));
            transaction(number, known, &columns, foreign)
        })
        .collect()
}

fn is_printed_as(page: &[Line], lines: &[String]) -> bool {
    page.len() == lines.len()
        && entries(page, lines).all(|(_, known, columns)| {
            columns
                .iter()
                .zip(&known.dates)
                .all(|(column, date)| column == date)
        })
}

fn entries<'a>(
    page: &'a [Line],
    lines: &'a [String],
) -> impl Iterator<Item = (usize, &'a KnownTransaction, Vec<&'a str>)> {
    page.iter().zip(lines).filter_map(|(line, printed)| {
        let Line::Entry(known) = line else {
            return None;
        };
        let (number, text) = printed.split_once("| ").unwrap();
        let columns = text.split(BETWEEN_COLUMNS).collect();
        Some((number.parse().unwrap(), known, columns))
    })
}

fn foreign_details(line: &str) -> ForeignDetails {
    let words: Vec<&str> = line.split_whitespace().skip(1).collect();
    let [currency, amount, "at", exchange_rate] = words[..] else {
        panic!("a line with foreign details has a currency, an amount and a rate");
    };
    ForeignDetails {
        amount: Some(amount.to_owned()),
        currency: Some(currency.to_owned()),
        exchange_rate: Some(exchange_rate.to_owned()),
    }
}

fn transaction(
    line: usize,
    known: &KnownTransaction,
    columns: &[&str],
    foreign: Option<ForeignDetails>,
) -> ProposedTransaction {
    let [.., description, amount] = columns else {
        panic!("a transaction has a description and an amount");
    };
    let date = |position: usize| known.dates.get(position).cloned();
    ProposedTransaction {
        category: None,
        first_line: line,
        last_line: line + usize::from(foreign.is_some()),
        transaction_date: date(0),
        posting_date: date(1),
        description: (*description).to_owned(),
        amount: (*amount).to_owned(),
        kind: known.kind,
        foreign: foreign.unwrap_or_default(),
    }
}
