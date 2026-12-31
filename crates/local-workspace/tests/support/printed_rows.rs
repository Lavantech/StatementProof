use statementproof_application::ProposedTransaction;
use statementproof_domain::{ForeignDetails, TransactionKind};

pub(crate) fn read_rows(lines: &[String]) -> Vec<ProposedTransaction> {
    lines.iter().filter_map(|line| read_line(line)).collect()
}

fn read_line(line: &str) -> Option<ProposedTransaction> {
    let (number, text) = line.split_once("| ")?;
    let number: usize = number.parse().ok()?;
    let columns: Vec<&str> = text.split("  ").collect();
    let (transacted, posted, description, amount) = match columns[..] {
        [transacted, posted, description, amount] => {
            (transacted, Some(posted), description, amount)
        }
        [transacted, description, amount] => (transacted, None, description, amount),
        _ => return None,
    };
    let is_refund = description.ends_with("REFUND");
    let is_a_row = is_amount(amount) && !transacted.split(' ').any(is_amount);
    is_a_row.then(|| ProposedTransaction {
        category: None,
        first_line: number,
        last_line: number,
        transaction_date: Some(transacted.to_owned()),
        posting_date: posted.map(str::to_owned),
        description: description.to_owned(),
        amount: amount.to_owned(),
        kind: if is_refund {
            TransactionKind::Refund
        } else {
            TransactionKind::Purchase
        },
        foreign: ForeignDetails::default(),
    })
}

fn is_amount(word: &str) -> bool {
    let code = word.strip_prefix('-').unwrap_or(word);
    code.strip_prefix('A')
        .is_some_and(|number| number.parse::<usize>().is_ok())
}
