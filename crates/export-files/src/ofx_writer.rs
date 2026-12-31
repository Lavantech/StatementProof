use quick_xml::escape::escape;
use statementproof_application::{PostedTransaction, VerifiedExport};
use statementproof_domain::Date;

use crate::amount::from_cents;
use crate::foreign_note::write_note;
use crate::original_currency::OriginalCurrency;

const HEADER: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>"#,
    "\n",
    r#"<?OFX OFXHEADER="200" VERSION="211" SECURITY="NONE" OLDFILEUID="NONE" NEWFILEUID="NONE"?>"#,
    "\n",
);
const NO_REQUEST: &str = "0";
const LONGEST_NAME: usize = 32;
pub(crate) const BETWEEN_NOTES: &str = " | ";

pub(crate) fn write_ofx(export: &VerifiedExport<'_>) -> Vec<u8> {
    let signon = aggregate(
        "SONRS",
        &[
            success(),
            element("DTSERVER", &noon(export.statement().balance_date)),
            element("LANGUAGE", "ENG"),
        ],
    );
    let response = aggregate(
        "CCSTMTTRNRS",
        &[
            element("TRNUID", NO_REQUEST),
            success(),
            credit_card_statement(export),
        ],
    );
    let document = aggregate(
        "OFX",
        &[
            aggregate("SIGNONMSGSRSV1", &[signon]),
            aggregate("CREDITCARDMSGSRSV1", &[response]),
        ],
    );
    format!("{HEADER}{document}").into_bytes()
}

fn credit_card_statement(export: &VerifiedExport<'_>) -> String {
    let statement = export.statement();
    let period = statement.key.period;
    let account = format!("XXXX{}", statement.key.account.last_digits());
    let mut transactions = vec![
        element("DTSTART", &noon(period.first())),
        element("DTEND", &noon(period.last())),
    ];
    transactions.extend(
        export
            .transactions()
            .iter()
            .map(|posted| transaction(posted)),
    );
    let owed = statement.closing_balance.cents();
    aggregate(
        "CCSTMTRS",
        &[
            element("CURDEF", statement.key.currency.code()),
            aggregate("CCACCTFROM", &[element("ACCTID", &account)]),
            aggregate("BANKTRANLIST", &transactions),
            aggregate(
                "LEDGERBAL",
                &[
                    element("BALAMT", &from_cents(owed.saturating_neg()).to_string()),
                    element("DTASOF", &noon(statement.balance_date)),
                ],
            ),
        ],
    )
}

fn transaction(transaction: &PostedTransaction) -> String {
    let cents = transaction.amount.cents();
    let mut fields = vec![
        element("TRNTYPE", if cents < 0 { "DEBIT" } else { "CREDIT" }),
        element("DTPOSTED", &noon(transaction.posted)),
    ];
    if let Some(transacted) = transaction.transacted {
        fields.push(element("DTUSER", &noon(transacted)));
    }
    fields.push(element("TRNAMT", &from_cents(cents).to_string()));
    if let Some(bank_id) = &transaction.bank_id {
        fields.push(element("FITID", bank_id));
    }
    let name: String = transaction.description.chars().take(LONGEST_NAME).collect();
    fields.push(element("NAME", name.trim_end()));
    let full_name = (name != transaction.description).then(|| transaction.description.clone());
    let notes: Vec<String> = full_name
        .into_iter()
        .chain(write_note(&transaction.foreign))
        .collect();
    if !notes.is_empty() {
        fields.push(element("MEMO", &notes.join(BETWEEN_NOTES)));
    }
    if let Some(original) = OriginalCurrency::of(&transaction.foreign, cents) {
        let rate = element("CURRATE", &original.rate.to_string());
        let code = element("CURSYM", original.code);
        fields.push(aggregate("ORIGCURRENCY", &[rate, code]));
    }
    aggregate("STMTTRN", &fields)
}

fn success() -> String {
    aggregate(
        "STATUS",
        &[element("CODE", "0"), element("SEVERITY", "INFO")],
    )
}

fn noon(date: Date) -> String {
    format!(
        "{:04}{:02}{:02}120000",
        date.year(),
        date.month(),
        date.day()
    )
}

fn element(tag: &str, text: &str) -> String {
    format!("<{tag}>{}</{tag}>\n", escape(text))
}

fn aggregate(tag: &str, content: &[String]) -> String {
    format!("<{tag}>\n{}</{tag}>\n", content.concat())
}
