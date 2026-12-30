use std::io::Cursor;

use calamine::{Data, Reader, Xlsx};
use statementproof_application::{
    ExportReader, ExportedContents, ExportedRow, ExportedTransaction, UnreadableExport,
};
use statementproof_domain::Date;

use crate::amount::to_cents;
use crate::columns::COLUMNS;

pub struct XlsxReader;

impl ExportReader for XlsxReader {
    fn read(&self, file: &[u8]) -> Result<ExportedContents, UnreadableExport> {
        read_rows(file)
            .map(ExportedContents::Rows)
            .ok_or(UnreadableExport)
    }
}

fn read_rows(file: &[u8]) -> Option<Vec<ExportedRow>> {
    let mut workbook = Xlsx::new(Cursor::new(file)).ok()?;
    let sheet = workbook.worksheet_range_at(0)?.ok()?;
    let mut rows = sheet.rows();
    let names: Option<Vec<String>> = rows.next()?.iter().map(text).collect();
    if names? != COLUMNS {
        return None;
    }
    rows.map(read_row).collect()
}

fn read_row(cells: &[Data]) -> Option<ExportedRow> {
    let [
        posted,
        transacted,
        description,
        amount,
        currency,
        account,
        bank_id,
    ] = cells
    else {
        return None;
    };
    let Data::Float(amount) = amount else {
        return None;
    };
    Some(ExportedRow {
        account_digits: text(account)?,
        currency: text(currency)?,
        transaction: ExportedTransaction {
            posted: day(posted)?,
            transacted: unless_empty(transacted, day)?,
            cents: to_cents(&amount.to_string())?,
            description: unless_empty(description, text)?.unwrap_or_default(),
            bank_id: unless_empty(bank_id, text)?,
        },
    })
}

fn unless_empty<T>(cell: &Data, read: fn(&Data) -> Option<T>) -> Option<Option<T>> {
    match cell {
        Data::Empty => Some(None),
        filled => read(filled).map(Some),
    }
}

fn text(cell: &Data) -> Option<String> {
    match cell {
        Data::String(text) => Some(text.clone()),
        _ => None,
    }
}

fn day(cell: &Data) -> Option<Date> {
    let Data::DateTime(moment) = cell else {
        return None;
    };
    let (year, month, day, 0, 0, 0, 0) = moment.to_ymd_hms_milli() else {
        return None;
    };
    Date::new(
        year.try_into().ok()?,
        month.try_into().ok()?,
        day.try_into().ok()?,
    )
    .ok()
}
