use csv::{Reader, StringRecord};
use statementproof_application::{
    ExportReader, ExportedContents, ExportedRow, ExportedTransaction, UnreadableExport,
};

use crate::amount::to_cents;
use crate::columns::COLUMNS;
use crate::formula_guard::without_guard;

pub struct CsvReader;

impl ExportReader for CsvReader {
    fn read(&self, file: &[u8]) -> Result<ExportedContents, UnreadableExport> {
        read_rows(file)
            .map(ExportedContents::Rows)
            .ok_or(UnreadableExport)
    }
}

fn read_rows(file: &[u8]) -> Option<Vec<ExportedRow>> {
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
    Some(ExportedRow {
        account_digits: account.to_owned(),
        currency: currency.to_owned(),
        transaction: ExportedTransaction {
            posted: posted.parse().ok()?,
            transacted,
            cents: to_cents(amount)?,
            description: without_guard(description),
            bank_id: (!bank_id.is_empty()).then(|| without_guard(bank_id)),
        },
    })
}
