use csv::Writer;
use statementproof_application::VerifiedExport;
use statementproof_domain::Date;

use crate::amount::from_cents;
use crate::columns::COLUMNS;
use crate::formula_guard::guard;
use crate::type_names::name_of;

pub(crate) fn write_csv(export: &VerifiedExport<'_>) -> Option<Vec<u8>> {
    let mut writer = Writer::from_writer(Vec::new());
    write_rows(&mut writer, export).ok()?;
    writer.into_inner().ok()
}

fn write_rows(writer: &mut Writer<Vec<u8>>, export: &VerifiedExport<'_>) -> csv::Result<()> {
    let key = &export.statement().key;
    writer.write_record(COLUMNS)?;
    for transaction in export.transactions() {
        let transacted = transaction.transacted.as_ref().map(Date::to_string);
        let category = transaction.category.as_deref().map(guard);
        let bank_id = transaction.bank_id.as_deref().map(guard);
        let foreign = &transaction.foreign;
        let foreign_currency = foreign.currency.as_deref().map(guard);
        writer.write_record([
            transaction.posted.to_string().as_str(),
            transacted.as_deref().unwrap_or_default(),
            transaction.kind.map(name_of).unwrap_or_default(),
            &guard(&transaction.description),
            category.as_deref().unwrap_or_default(),
            &from_cents(transaction.amount.cents()).to_string(),
            key.currency.code(),
            foreign.amount.as_deref().unwrap_or_default(),
            foreign_currency.as_deref().unwrap_or_default(),
            foreign.exchange_rate.as_deref().unwrap_or_default(),
            key.account.last_digits(),
            bank_id.as_deref().unwrap_or_default(),
        ])?;
    }
    Ok(())
}
