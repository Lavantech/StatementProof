use rust_xlsxwriter::{DocProperties, Format, Workbook, XlsxError};
use statementproof_application::VerifiedExport;
use statementproof_domain::ForeignDetails;

use crate::amount::from_cents;
use crate::columns::COLUMNS;
use crate::type_names::name_of;

const WIDTHS: [u16; 12] = [13, 16, 13, 45, 25, 12, 10, 15, 17, 14, 15, 30];

pub(crate) fn write_xlsx(export: &VerifiedExport<'_>) -> Result<Vec<u8>, XlsxError> {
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
        sheet.write_string(row, 3, &transaction.description)?;
        sheet.write_with_format(row, 5, from_cents(transaction.amount.cents()), &money)?;
        sheet.write_string(row, 6, statement.key.currency.code())?;
        sheet.write_string(row, 10, statement.key.account.last_digits())?;
        let ForeignDetails {
            amount,
            currency,
            exchange_rate,
        } = &transaction.foreign;
        for (column, text) in [
            (2, transaction.kind.map(name_of)),
            (4, transaction.category.as_deref()),
            (7, amount.as_deref()),
            (8, currency.as_deref()),
            (9, exchange_rate.as_deref()),
            (11, transaction.bank_id.as_deref()),
        ] {
            if let Some(text) = text {
                sheet.write_string(row, column, text)?;
            }
        }
    }
    workbook.save_to_buffer()
}
