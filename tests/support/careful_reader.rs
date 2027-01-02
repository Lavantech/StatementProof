use statementproof_application::{PrintedPage, ProposedTransaction};
use statementproof_domain::{ForeignDetails, TransactionKind};

const BETWEEN_COLUMNS: &str = "  ";

pub(crate) fn read_carefully(page: &PrintedPage) -> Vec<ProposedTransaction> {
    let lines = (1..).zip(&page.lines);
    lines
        .filter_map(|(line, text)| read_line(line, text))
        .collect()
}

fn read_line(line: usize, text: &str) -> Option<ProposedTransaction> {
    let is_a_row_number = |column: &&str| column.chars().all(|c| c.is_ascii_digit());
    let columns: Vec<&str> = text
        .split(BETWEEN_COLUMNS)
        .skip_while(is_a_row_number)
        .collect();
    let [made, posted, .., description, amount] = columns[..] else {
        return None;
    };
    let is_payment = amount.starts_with(['-', '–']);
    amount.contains('$').then(|| ProposedTransaction {
        category: None,
        first_line: line,
        last_line: line,
        transaction_date: Some(made.to_owned()),
        posting_date: Some(posted.to_owned()),
        description: description.to_owned(),
        amount: amount.to_owned(),
        kind: if is_payment {
            TransactionKind::Payment
        } else {
            TransactionKind::Purchase
        },
        foreign: ForeignDetails::default(),
    })
}
