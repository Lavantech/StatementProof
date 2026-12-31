use statementproof_application::ProposedTransaction;
use statementproof_made_up_statements::{KnownTransaction, Line, MADE_UP_STATEMENTS};

const BETWEEN_COLUMNS: &str = "  ";

pub(crate) fn read_right(lines: &[String]) -> Vec<ProposedTransaction> {
    let mut pages = MADE_UP_STATEMENTS
        .iter()
        .flat_map(|statement| statement.pages);
    let page = pages.find(|page| is_printed_as(page, lines)).unwrap();
    entries(page, lines)
        .map(|(number, known, columns)| transaction(number, known, &columns))
        .collect()
}

fn is_printed_as(page: &[Line], lines: &[String]) -> bool {
    page.len() == lines.len()
        && entries(page, lines).all(|(_, known, columns)| columns.starts_with(known.dates))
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

fn transaction(line: usize, known: &KnownTransaction, columns: &[&str]) -> ProposedTransaction {
    let [.., description, amount] = columns else {
        panic!("a transaction has a description and an amount");
    };
    let date = |position: usize| known.dates.get(position).map(ToString::to_string);
    ProposedTransaction {
        first_line: line,
        last_line: line,
        transaction_date: date(0),
        posting_date: date(1),
        description: (*description).to_owned(),
        amount: (*amount).to_owned(),
        direction: known.direction,
    }
}
