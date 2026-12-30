use statementproof_application::{
    AiProblem, Direction, PrintedPage, ProposedTransaction, TransactionProposer,
};

const BETWEEN_COLUMNS: &str = "  ";

pub(crate) struct CarefulReader;

impl TransactionProposer for CarefulReader {
    fn propose(&self, page: &PrintedPage) -> Result<Vec<ProposedTransaction>, AiProblem> {
        let lines = (1..).zip(&page.lines);
        Ok(lines
            .filter_map(|(line, text)| read_line(line, text))
            .collect())
    }
}

fn read_line(line: usize, text: &str) -> Option<ProposedTransaction> {
    let columns: Vec<&str> = text.split(BETWEEN_COLUMNS).collect();
    let [made, posted, .., description, amount] = columns[..] else {
        return None;
    };
    let is_payment = amount.starts_with(['-', '–']);
    amount.contains('$').then(|| ProposedTransaction {
        first_line: line,
        last_line: line,
        transaction_date: Some(made.to_owned()),
        posting_date: Some(posted.to_owned()),
        description: description.to_owned(),
        amount: amount.to_owned(),
        direction: if is_payment {
            Direction::ReducesDebt
        } else {
            Direction::IncreasesDebt
        },
    })
}
