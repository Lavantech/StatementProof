use csv::{Reader, StringRecord};
use statementproof_application::{ExportedRow, ExportedTransaction};
use statementproof_domain::ForeignDetails;

use crate::amount::to_cents;
use crate::columns::COLUMNS;
use crate::formula_guard::without_guard;

pub(crate) fn read_csv(file: &[u8]) -> Option<Vec<ExportedRow>> {
    let mut reader = Reader::from_reader(file);
    if !reader.headers().ok()?.iter().eq(COLUMNS) {
        return None;
    }
    reader
        .records()
        .map(|record| read_row(&record.ok()?))
        .collect()
}

fn read_row(record: &StringRecord) -> Option<ExportedRow> {
    let fields: Vec<&str> = record.iter().collect();
    let [
        posted,
        transacted,
        description,
        amount,
        currency,
        foreign_amount,
        foreign_currency,
        exchange_rate,
        account,
        bank_id,
    ] = fields[..]
    else {
        return None;
    };
    let transacted = match transacted {
        "" => None,
        date => Some(date.parse().ok()?),
    };
    let unless_empty = |text: &str| (!text.is_empty()).then(|| without_guard(text));
    Some(ExportedRow {
        account_digits: account.to_owned(),
        currency: currency.to_owned(),
        transaction: ExportedTransaction {
            posted: posted.parse().ok()?,
            transacted,
            cents: to_cents(amount)?,
            description: without_guard(description),
            foreign: ForeignDetails {
                amount: unless_empty(foreign_amount),
                currency: unless_empty(foreign_currency),
                exchange_rate: unless_empty(exchange_rate),
            },
            bank_id: unless_empty(bank_id),
        },
    })
}
