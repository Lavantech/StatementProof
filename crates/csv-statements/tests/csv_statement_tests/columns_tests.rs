use statementproof_application::{ConfirmedFacts, FormatDetector, RowProblem};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::SourceFormat::{Csv, Unknown};
use statementproof_domain::{Currency, SourceSign};

use crate::reading::parse_with;

#[test]
fn columns_are_found_by_name_in_any_order_and_style() {
    for header in [
        "Date,Description,Amount",
        "AMOUNT,DATE,DESCRIPTION",
        "\"Posted Date\",\"Payee\",\"Amount\"",
        "trans. date,date posted,merchant name,transaction amount",
        "Booking-Date;Narrative;Money Out;Money In",
        "Date\tDescription 1\tDescription 2\tCAD$",
        "transaction_date,description,paid_out,paid_in,balance",
        "Date,Date Processed,Description,Amount",
        "Transaction Date,Description,CAD$,USD$",
    ] {
        assert_eq!(
            CsvStatementReader.detect(header.as_bytes()),
            Csv,
            "{header}"
        );
    }
}

#[test]
fn a_layout_without_a_date_description_and_amount_is_unknown() {
    for document in [
        &b""[..],
        b"\n",
        b"%PDF-1.7",
        b"PK\x03\x04",
        b"\xff\xfe",
        b"Description,Amount",
        b"Date,Amount",
        b"Date,Description",
        b"Date,Description,Debit",
        b"Date,Description,Credit",
        b"Date|Description|Amount",
        b"SYNTHETIC GROCER,84.20,CAD",
        b"2026-03-02,SYNTHETIC GROCER,CAD",
        b"2026-03-02,84.20",
        b"Date,Description,Amount\r2026-03-02,SYNTHETIC,1.00\r",
    ] {
        assert_eq!(CsvStatementReader.detect(document), Unknown);
    }
}

#[test]
fn a_layout_with_two_columns_for_the_same_fact_is_unknown() {
    for header in [
        "Date,Description,Amount,Amount",
        "Date,Description,Amount,Billing Amount",
        "Date,Description,CAD$,CAD$",
        "Date,Description,CAD$,USD$,Currency",
        "Date,Description,Debit (CAD),Credit (USD)",
        "Date,Description,Amount,Debit,Credit",
        "Date,Transaction Date,Post Date,Description,Amount",
        "Date,Description,Amount,Currency,Currency",
    ] {
        assert_eq!(
            CsvStatementReader.detect(header.as_bytes()),
            Unknown,
            "{header}"
        );
    }
}

#[test]
fn a_currency_column_must_not_contradict_the_name_of_the_amount() {
    let read = |amount: &str, currency: &str| {
        let document = format!(
            "Post Date,Description,{amount},Currency\n2026-03-03,SYNTHETIC,1.00,{currency}\n"
        );
        let confirmed = ConfirmedFacts {
            source_sign: Some(SourceSign::PurchasesPositive),
            ..ConfirmedFacts::default()
        };
        let row = parse_with(&document, confirmed).rows.remove(0);
        row.outcome.map(|row| row.source_amount().currency())
    };

    assert_eq!(read("Amount", "USD"), Ok(Currency::Usd));
    assert_eq!(read("Amount (CAD)", "CAD"), Ok(Currency::Cad));
    assert_eq!(
        read("Amount (CAD)", "USD"),
        Err(RowProblem::UnsupportedCurrency)
    );
}
