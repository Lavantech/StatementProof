use rust_xlsxwriter::{DocProperties, Format, Workbook, XlsxError};
use statementproof_application::{ExportWriter, UnwritableExport, VerifiedExport};

use crate::amount::from_cents;
use crate::columns::COLUMNS;

const WIDTHS: [u16; 7] = [13, 16, 45, 12, 10, 15, 30];

pub struct XlsxWriter;

impl ExportWriter for XlsxWriter {
    fn write(&self, export: &VerifiedExport<'_>) -> Result<Vec<u8>, UnwritableExport> {
        write_workbook(export).map_err(|_| UnwritableExport)
    }
}

fn write_workbook(export: &VerifiedExport<'_>) -> Result<Vec<u8>, XlsxError> {
    let statement = export.statement();
    let day = Format::new().set_num_format("yyyy-mm-dd");
    let money = Format::new().set_num_format("0.00");
    let mut workbook = Workbook::new();
    workbook.set_properties(&DocProperties::new().set_creation_datetime(&statement.balance_date));
    let sheet = workbook.add_worksheet();
    sheet.set_name("Transactions")?;
    sheet.set_freeze_panes(1, 0)?;
    for (column, width) in (0..).zip(WIDTHS) {
        sheet.set_column_width(column, width)?;
    }
    sheet.write_row_with_format(0, 0, COLUMNS, &Format::new().set_bold())?;
    for (row, transaction) in (1..).zip(export.transactions()) {
        sheet.write_with_format(row, 0, &transaction.posted, &day)?;
        if let Some(transacted) = &transaction.transacted {
            sheet.write_with_format(row, 1, transacted, &day)?;
        }
        sheet.write_string(row, 2, &transaction.description)?;
        sheet.write_with_format(row, 3, from_cents(transaction.amount.cents()), &money)?;
        sheet.write_string(row, 4, statement.key.currency.code())?;
        sheet.write_string(row, 5, statement.key.account.last_digits())?;
        if let Some(bank_id) = &transaction.bank_id {
            sheet.write_string(row, 6, bank_id)?;
        }
    }
    workbook.save_to_buffer()
}
