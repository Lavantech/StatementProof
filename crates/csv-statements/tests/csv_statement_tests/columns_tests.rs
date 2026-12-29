use syncengine_application::FormatDetector;
use syncengine_csv_statements::CsvStatementReader;
use syncengine_domain::SourceFormat::{Csv, Unknown};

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
