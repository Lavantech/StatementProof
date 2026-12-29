use statementproof_application::NeededColumn::{Amount, Date, Description};
use statementproof_application::StatementField as Field;
use statementproof_application::{
    ConfirmedColumns, ConfirmedFacts, FormatDetector, MatchedColumn, MissingFact, NeededColumn,
    ParsedStatement, StatementParser, StatementProblem, UnknownColumns,
};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::{Currency, SourceFormat, SourceSign};

const UNKNOWN: &str = "Datum;Boekdatum;Omschrijving;Bedrag CAD;Saldo\n\
    2026-03-02;2026-03-03;SYNTHETIC GROCER;84.20;84.20\n\
    2026-03-14;2026-03-15;SYNTHETIC TRANSIT;3.35;87.55\n";

fn parse(
    document: &str,
    columns: Option<ConfirmedColumns>,
) -> Result<ParsedStatement, StatementProblem> {
    let confirmed = ConfirmedFacts {
        columns,
        source_sign: Some(SourceSign::PurchasesPositive),
        ..ConfirmedFacts::default()
    };
    CsvStatementReader.parse(document.as_bytes(), &confirmed)
}

fn unknown(document: &str) -> UnknownColumns {
    match parse(document, None) {
        Err(StatementProblem::UnknownColumns(unknown)) => unknown,
        other => panic!("{other:?}"),
    }
}

fn missing_after(document: &str, columns: ConfirmedColumns) -> Vec<NeededColumn> {
    match parse(document, Some(columns)) {
        Err(StatementProblem::UnknownColumns(unknown)) => unknown.missing,
        other => panic!("{other:?}"),
    }
}

fn matched<const N: usize>(columns: [(&str, Option<Field>); N]) -> ConfirmedColumns {
    let columns = columns.map(|(name, field)| MatchedColumn {
        name: name.to_owned(),
        field,
    });
    ConfirmedColumns::Matched(columns.to_vec())
}

fn matching(amount: Option<Field>) -> ConfirmedColumns {
    matched([
        ("Datum", Some(Field::TransactionDate)),
        ("Boekdatum", Some(Field::PostingDate)),
        ("Omschrijving", Some(Field::Description)),
        ("Bedrag CAD", amount),
        ("Saldo", None),
    ])
}

#[test]
fn unknown_names_are_reported_with_an_example_and_what_is_missing() {
    let unknown = unknown(UNKNOWN);

    let columns: Vec<(&str, &str)> = unknown
        .columns
        .iter()
        .map(|column| (column.name.as_str(), column.example.as_str()))
        .collect();
    assert_eq!(
        columns,
        [
            ("Datum", "2026-03-02"),
            ("Boekdatum", "2026-03-03"),
            ("Omschrijving", "SYNTHETIC GROCER"),
            ("Bedrag CAD", "84.20"),
            ("Saldo", "84.20"),
        ]
    );
    assert_eq!(unknown.missing, [Date, Description, Amount]);
    assert_eq!(
        CsvStatementReader.detect(UNKNOWN.as_bytes()),
        SourceFormat::Csv
    );
}

#[test]
fn names_the_reader_knows_are_reported_as_known() {
    let rows = "\n2026-03-02,2026-03-03,1.00,SYNTHETIC,2.00,CAD,7\n";
    for (header, known, missing) in [
        (
            "Date,Post Date,Betaald,Memo,Withdrawal,Currency,Reference No",
            [
                Some(Field::TransactionDate),
                Some(Field::PostingDate),
                None,
                Some(Field::Description),
                Some(Field::Debit),
                Some(Field::Currency),
                Some(Field::TransactionId),
            ],
            vec![Amount],
        ),
        (
            "Date,Purchase Date,Deposit,Soort,Debit,Type,Memo 2",
            [
                Some(Field::PostingDate),
                Some(Field::TransactionDate),
                Some(Field::Credit),
                None,
                Some(Field::Debit),
                Some(Field::Type),
                None,
            ],
            vec![Description],
        ),
        (
            "Trans Date,Purchase Date,Amount,Memo,Description,A,B",
            [
                None,
                None,
                Some(Field::Amount),
                None,
                Some(Field::Description),
                None,
                None,
            ],
            vec![Date],
        ),
        (
            "Date,A,CAD$,Memo,USD$,Currency,B",
            [
                Some(Field::PostingDate),
                None,
                Some(Field::Amount),
                Some(Field::Description),
                Some(Field::Amount),
                Some(Field::Currency),
                None,
            ],
            vec![NeededColumn::Currency],
        ),
    ] {
        let unknown = unknown(&format!("{header}{rows}"));

        let known_as: Vec<_> = unknown
            .columns
            .iter()
            .map(|column| column.known_as)
            .collect();
        assert_eq!(known_as, known, "{header}");
        assert_eq!(unknown.missing, missing, "{header}");
    }
}

#[test]
fn a_confirmed_match_reads_the_rows_below_the_header() {
    let statement = parse(UNKNOWN, Some(matching(Some(Field::Amount)))).unwrap();

    assert_eq!(statement.header_line, Some(1));
    assert_eq!(statement.unused_columns, ["Saldo"]);
    let rows: Vec<_> = statement
        .rows
        .iter()
        .map(|row| {
            let transaction = row.outcome.as_ref().unwrap();
            (
                row.line,
                transaction.transaction_date().unwrap().to_string(),
                transaction.posting_date().unwrap().to_string(),
                transaction.description(),
                transaction.source_amount().cents(),
                transaction.source_amount().currency(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (
                2,
                "2026-03-02".to_owned(),
                "2026-03-03".to_owned(),
                "SYNTHETIC GROCER",
                8420,
                Currency::Cad
            ),
            (
                3,
                "2026-03-14".to_owned(),
                "2026-03-15".to_owned(),
                "SYNTHETIC TRANSIT",
                335,
                Currency::Cad
            ),
        ]
    );
}

#[test]
fn every_field_can_be_matched() {
    let document = "Kenmerk,Datum,Soort,Tekst,Af,Bij,Munt\n\
        SYN-1,2026-03-14,Purchase,SYNTHETIC GROCER,84.20,,AUD\n\
        SYN-2,2026-03-15,Payment,SYNTHETIC PAYMENT,,20.00,AUD\n";
    let columns = matched([
        ("Kenmerk", Some(Field::TransactionId)),
        ("Datum", Some(Field::PostingDate)),
        ("Soort", Some(Field::Type)),
        ("Tekst", Some(Field::Description)),
        ("Af", Some(Field::Debit)),
        ("Bij", Some(Field::Credit)),
        ("Munt", Some(Field::Currency)),
    ]);

    let statement = parse(document, Some(columns)).unwrap();

    assert_eq!(statement.unused_columns, Vec::<String>::new());
    let rows: Vec<_> = statement
        .rows
        .iter()
        .map(|row| {
            let transaction = row.outcome.as_ref().unwrap();
            (
                transaction.source_id(),
                transaction.source_type(),
                transaction.customer_amount().cents(),
                transaction.customer_amount().currency(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (Some("SYN-1"), Some("Purchase"), -8420, Currency::Aud),
            (Some("SYN-2"), Some("Payment"), 2000, Currency::Aud),
        ]
    );
}

#[test]
fn a_known_name_the_owner_does_not_use_is_unused() {
    let document = "Date,Transaction Date,Post Date,Description,Amount\n\
        2026-03-01,2026-03-14,2026-03-15,SYNTHETIC,1.00\n";
    assert_eq!(unknown(document).missing, [Date]);

    let columns = matched([
        ("Date", None),
        ("Transaction Date", Some(Field::TransactionDate)),
        ("Post Date", Some(Field::PostingDate)),
        ("Description", Some(Field::Description)),
        ("Amount", Some(Field::Amount)),
    ]);
    let confirmed = ConfirmedFacts {
        columns: Some(columns),
        currency: Some(Currency::Cad),
        source_sign: Some(SourceSign::PurchasesPositive),
        ..ConfirmedFacts::default()
    };
    let statement = CsvStatementReader
        .parse(document.as_bytes(), &confirmed)
        .unwrap();

    assert_eq!(statement.unused_columns, ["Date"]);
    let transaction = statement.rows[0].outcome.as_ref().unwrap();
    assert_eq!(transaction.posting_date().unwrap().day(), 15);
}

#[test]
fn a_match_that_leaves_something_out_is_still_unknown() {
    assert_eq!(missing_after(UNKNOWN, matching(None)), [Amount]);
    assert_eq!(
        missing_after(UNKNOWN, matching(Some(Field::Debit))),
        [Amount]
    );
    assert_eq!(
        missing_after(UNKNOWN, matching(Some(Field::PostingDate))),
        [Date, Amount]
    );
}

#[test]
fn a_match_for_other_names_is_not_used() {
    let everything = [Date, Description, Amount];
    let mut other = matching(Some(Field::Amount));
    if let ConfirmedColumns::Matched(columns) = &mut other {
        columns[4].name = "Balans".to_owned();
    }
    assert_eq!(missing_after(UNKNOWN, other), everything);

    let names = ["Transaction Date", "Post Date", "Memo", "Amount", "Balance"];
    let named = ConfirmedColumns::Named(names.map(str::to_owned).to_vec());
    assert_eq!(missing_after(UNKNOWN, named), everything);
}

#[test]
fn a_match_does_not_read_a_file_without_a_header() {
    let document = "2026-03-02;2026-03-14;SYNTHETIC GROCER;84.20;84.20\n";

    assert_eq!(
        parse(document, Some(matching(Some(Field::Amount)))),
        Err(StatementProblem::NeedsConfirmation(vec![
            MissingFact::Columns
        ]))
    );
}

#[test]
fn what_the_rows_leave_open_is_asked_after_the_match() {
    let document = "Datum,Tekst,Bedrag\n01/02/2026,SYNTHETIC,1.00\n";
    let columns = matched([
        ("Datum", Some(Field::PostingDate)),
        ("Tekst", Some(Field::Description)),
        ("Bedrag", Some(Field::Amount)),
    ]);

    assert_eq!(
        parse(document, Some(columns)),
        Err(StatementProblem::NeedsConfirmation(vec![
            MissingFact::Currency,
            MissingFact::DateOrder
        ]))
    );
}

#[test]
fn text_and_blank_lines_above_unknown_names_are_skipped() {
    let document = format!("SYNTHETIC EXPORT\n\nKaart;1234\n\n{UNKNOWN}");
    let statement = parse(&document, Some(matching(Some(Field::Amount)))).unwrap();
    assert_eq!(statement.header_line, Some(5));

    let lines_above = |count| format!("{}{UNKNOWN}", "SYNTHETIC\n".repeat(count));
    assert_eq!(unknown(&lines_above(49)).columns.len(), 5);
    assert_eq!(
        CsvStatementReader.detect(lines_above(50).as_bytes()),
        SourceFormat::Unknown
    );
}

#[test]
fn a_line_that_does_not_look_like_names_is_not_reported() {
    let row = "2026-03-14,SYNTHETIC,1.00";
    let long_name = "N".repeat(61);
    for header in [
        "Datum,Tekst",
        "Datum,Tekst,Bedrag,Saldo",
        "Datum,,Bedrag",
        "Datum,Tekst,100",
        "Datum,Tekst,-",
        "Datum,Kaart 1234,Bedrag",
        "Datum,\"Te\u{1}kst\",Bedrag",
        &format!("Datum,{long_name},Bedrag"),
    ] {
        assert_eq!(
            CsvStatementReader.detect(format!("{header}\n{row}\n").as_bytes()),
            SourceFormat::Unknown,
            "{header}"
        );
    }
    for header in [
        "Datum,Tekst,Bedrag 123",
        &format!("Datum,{},Bedrag", &long_name[1..]),
    ] {
        assert_eq!(unknown(&format!("{header}\n{row}\n")).columns.len(), 3);
    }
    for rows in ["", "Datum,Tekst,Bedrag", "2026-03-14,SYNTHETIC,x"] {
        assert_eq!(
            CsvStatementReader.detect(format!("Datum,Tekst,Bedrag\n{rows}\n").as_bytes()),
            SourceFormat::Unknown
        );
    }
}

#[test]
fn an_empty_name_and_an_empty_last_cell_are_allowed() {
    let unknown = unknown("Datum,,Tekst,Bedrag\n2026-03-14,x, SYNTHETIC ,1.00,\n");

    assert_eq!(unknown.names(), ["Datum", "", "Tekst", "Bedrag"]);
    assert_eq!(unknown.columns[2].example, "SYNTHETIC");
}

#[test]
fn a_row_without_a_date_is_never_taken_for_the_names() {
    let pending = ";;In behandeling;TRANSFER SYNTHETIC;;CAD";
    let names = "Datum;Boekdatum;Status;Omschrijving;Bedrag;Valuta";
    let row = "2026-03-02;2026-03-03;Geboekt;SYNTHETIC GROCER;4.25;CAD";
    let document = format!("{names}\n{pending}\n{row}\n");
    let unknown = unknown(&document);
    assert_eq!(unknown.names()[0], "Datum");
    assert_eq!(unknown.columns[3].example, "SYNTHETIC GROCER");

    let columns = matched([
        ("Datum", Some(Field::TransactionDate)),
        ("Boekdatum", Some(Field::PostingDate)),
        ("Status", None),
        ("Omschrijving", Some(Field::Description)),
        ("Bedrag", Some(Field::Amount)),
        ("Valuta", Some(Field::Currency)),
    ]);
    let statement = parse(&document, Some(columns)).unwrap();
    assert_eq!(statement.header_line, Some(1));
    let readable: Vec<bool> = statement
        .rows
        .iter()
        .map(|row| row.outcome.is_ok())
        .collect();
    assert_eq!(readable, [false, true]);

    let without_names = format!("{row}\n{row}\nx;y;In behandeling;TRANSFER;z;CAD\n{row}\n");
    assert_eq!(
        parse(&without_names, None),
        Err(StatementProblem::NeedsConfirmation(vec![
            MissingFact::Columns
        ]))
    );
}

#[test]
fn two_lines_that_could_both_be_the_names_are_refused() {
    let row = "2026-03-02,SYNTHETIC,1.00";
    let both_complete = "Naam,SYNTHETIC OWNER,Kaart\nDatum,Tekst,Bedrag";
    assert_eq!(
        CsvStatementReader.detect(format!("{both_complete}\n{row}\n").as_bytes()),
        SourceFormat::Unknown
    );
    let partly_named = "Naam,SYNTHETIC OWNER,Kaart,\nDatum,Tekst,Bedrag,Saldo";
    let unknown = unknown(&format!("{partly_named}\n{row},2.00\n"));
    assert_eq!(unknown.names(), ["Datum", "Tekst", "Bedrag", "Saldo"]);
}
