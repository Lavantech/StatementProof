use statementproof_application::{
    ConfirmedFacts, FormatDetector, NeededColumn, RowProblem, StatementParser, StatementProblem,
};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::SourceFormat::{Csv, Unknown};
use statementproof_domain::{Currency, SourceSign};

use crate::reading::{parse, parse_with};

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
        "Date;Libellé;Montant",
        "DATE DE LA TRANSACTION;DATE D'INSCRIPTION;DESCRIPTION;DÉBIT;CRÉDIT",
        "date de comptabilisation;libelle;montant au debit;montant au credit",
        "Date d\u{2019}achat;Nom du commerc\u{327}ant;Montant (CAD)",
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
fn french_names_are_read_as_the_same_fields_as_english_ones() {
    let read = |header: &str| {
        let row = "7;2026-03-02;2026-03-03;SYNTHETIC CAFE;Sale;4.50;;CAD";
        let mut statement = parse(&format!("{header}\n{row}\n"));
        assert_eq!(statement.unused_columns, Vec::<String>::new(), "{header}");
        statement.rows.remove(0).outcome.unwrap()
    };
    let expected = read(
        "Transaction Number;Transaction Date;Post Date;Description;Transaction Type;Debit;Credit;Currency",
    );

    for header in [
        "Numéro de transaction;Date de transaction;Date d'inscription;Libellé;Type de transaction;Débit;Crédit;Devise",
        "NO DE REFERENCE;DATE D'ACHAT;DATE DE REPORT;COMMERCANT;TYPE D'OPERATION;RETRAITS;DEPOTS;CODE DE DEVISE",
        "n° de référence;date de l\u{2019}achat;date comptable;détails de la transaction;type opération;montant débit;montant crédit;code devise",
        "Identifiant de transaction;Date transaction;Date de traitement;Bénéficiaire;Type;Retrait;Dépôt;Devise",
    ] {
        assert_eq!(read(header), expected, "{header}");
    }
}

#[test]
fn a_french_name_with_two_meanings_is_left_to_the_owner() {
    for (header, missing) in [
        ("Date d'opération;Libellé;Montant (CAD)", NeededColumn::Date),
        ("Date;Opération;Montant (CAD)", NeededColumn::Description),
        ("Date;Libellé;Valeur (CAD)", NeededColumn::Amount),
    ] {
        let document = format!("{header}\n2026-03-02;SYNTHETIC;4,50\n");
        let read = CsvStatementReader.parse(document.as_bytes(), &ConfirmedFacts::default());
        let Err(StatementProblem::UnknownColumns(unknown)) = read else {
            panic!("{header}: {read:?}");
        };
        assert_eq!(unknown.missing, [missing], "{header}");
    }
    let with_a_reference =
        parse("Date;Libellé;Débit (CAD);Crédit (CAD);Référence\n2026-03-02;SYNTHETIC;4,50;;1\n");
    assert_eq!(with_a_reference.unused_columns, ["Référence"]);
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
