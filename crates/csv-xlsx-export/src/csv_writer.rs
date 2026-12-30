use csv::Writer;
use statementproof_application::{ExportWriter, UnwritableExport, VerifiedExport};
use statementproof_domain::Date;

use crate::amount::from_cents;
use crate::columns::COLUMNS;
use crate::formula_guard::guard;

pub struct CsvWriter;

impl ExportWriter for CsvWriter {
    fn write(&self, export: &VerifiedExport<'_>) -> Result<Vec<u8>, UnwritableExport> {
        let mut writer = Writer::from_writer(Vec::new());
        write_rows(&mut writer, export).map_err(|_| UnwritableExport)?;
        writer.into_inner().map_err(|_| UnwritableExport)
    }
}

fn write_rows(writer: &mut Writer<Vec<u8>>, export: &VerifiedExport<'_>) -> csv::Result<()> {
    let key = &export.statement().key;
    writer.write_record(COLUMNS)?;
    for transaction in export.transactions() {
        let transacted = transaction.transacted.as_ref().map(Date::to_string);
        let bank_id = transaction.bank_id.as_deref().map(guard);
        writer.write_record([
            transaction.posted.to_string().as_str(),
            transacted.as_deref().unwrap_or_default(),
            &guard(&transaction.description),
            &from_cents(transaction.amount.cents()).to_string(),
            key.currency.code(),
            key.account.last_digits(),
            bank_id.as_deref().unwrap_or_default(),
        ])?;
    }
    Ok(())
}
