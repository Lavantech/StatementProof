use std::collections::BTreeSet;

use statementproof_application::Finding::{
    BalanceChangeDiffers, CurrencyDiffers, EntryNotInRows, NotFound, RowNotOnStatement, UnreadRow,
};
use statementproof_application::{
    Evidence, ParsedRow, ParsedStatement, PrintedDates, PrintedText, Reconciliation, RowProblem,
    StatementEntry, StatementEvidence, StatementFact, reconcile,
};
use statementproof_domain::{
    AmountOwed, Currency, Date, EntryDates, MaskedAccount, Money, SourceSign, StatementPeriod,
    Transaction,
};

fn date(month: i8, day: i8) -> Date {
    Date::new(2026, month, day).unwrap()
}

fn row(line: u64, dates: EntryDates, cents: i64) -> ParsedRow {
    row_in(Currency::Cad, line, dates, cents)
}

fn row_in(currency: Currency, line: u64, dates: EntryDates, cents: i64) -> ParsedRow {
    let transaction = Transaction::new(
        None,
        dates,
        "SYNTHETIC".to_owned(),
        None,
        Money::from_cents(cents, currency),
        SourceSign::PurchasesPositive,
    );
    ParsedRow {
        line,
        outcome: Ok(transaction.unwrap()),
    }
}

fn posted(line: u64, day: Date, cents: i64) -> ParsedRow {
    row(line, EntryDates::Posted(day), cents)
}

fn transacted(line: u64, day: Date, cents: i64) -> ParsedRow {
    row(line, EntryDates::Transacted(day), cents)
}

fn found<T>(value: T) -> Evidence<T> {
    Evidence::Found { value, page: 1 }
}

fn march_pdf(purchases: &[(Date, i64)]) -> StatementEvidence {
    let entries = purchases
        .iter()
        .zip(1..)
        .map(|((day, cents), line)| StatementEntry {
            page: 1,
            line,
            dates: PrintedDates::One(*day),
            printed_cents: *cents,
        });
    StatementEvidence {
        account: found(MaskedAccount::from_printed("1234").unwrap()),
        period: found(StatementPeriod::new(date(3, 1), date(3, 31)).unwrap()),
        opening_balance: found(AmountOwed::from_cents(0)),
        closing_balance: found(AmountOwed::from_cents(
            purchases.iter().map(|(_, cents)| cents).sum(),
        )),
        balance_date: found(date(3, 31)),
        currency: Evidence::NotFound,
        entries: entries.collect(),
        text: PrintedText::default(),
    }
}

fn check(rows: Vec<ParsedRow>, evidence: &StatementEvidence) -> Reconciliation {
    let statement = ParsedStatement {
        header_line: Some(1),
        unused_columns: Vec::new(),
        rows,
    };
    reconcile(&statement, evidence)
}

fn agrees_except(rows_not_covered: &[u64]) -> Reconciliation {
    Reconciliation {
        findings: Vec::new(),
        rows_not_covered: rows_not_covered.to_vec(),
        unproven_posting_dates: BTreeSet::new(),
    }
}

#[test]
fn a_longer_csv_agrees_and_lists_the_rows_this_pdf_does_not_cover() {
    let rows = vec![
        posted(5, date(4, 1), 900),
        posted(4, date(3, 31), 700),
        posted(3, date(3, 1), 500),
        posted(2, date(2, 28), 300),
    ];

    assert_eq!(
        check(rows, &march_pdf(&[(date(3, 1), 500), (date(3, 31), 700)])),
        agrees_except(&[2, 5])
    );
}

#[test]
fn a_shorter_csv_is_flagged_because_the_pdf_has_more() {
    let pdf = march_pdf(&[(date(3, 1), 500), (date(3, 31), 700)]);

    assert_eq!(
        check(vec![posted(2, date(3, 1), 500)], &pdf),
        Reconciliation {
            findings: vec![EntryNotInRows { page: 1, line: 2 }, BalanceChangeDiffers],
            rows_not_covered: Vec::new(),
            unproven_posting_dates: BTreeSet::new(),
        }
    );
}

#[test]
fn a_csv_that_overlaps_part_of_the_period_is_flagged_and_lists_the_rest() {
    let pdf = march_pdf(&[(date(3, 1), 500), (date(3, 31), 700)]);
    let rows = vec![posted(2, date(3, 31), 700), posted(3, date(4, 2), 900)];

    assert_eq!(
        check(rows, &pdf),
        Reconciliation {
            findings: vec![EntryNotInRows { page: 1, line: 1 }, BalanceChangeDiffers],
            rows_not_covered: vec![3],
            unproven_posting_dates: BTreeSet::new(),
        }
    );
}

#[test]
fn a_csv_without_dates_in_the_period_covers_nothing() {
    let pdf = march_pdf(&[(date(3, 1), 500)]);

    assert_eq!(
        check(vec![posted(2, date(5, 1), 500)], &pdf),
        Reconciliation {
            findings: vec![EntryNotInRows { page: 1, line: 1 }, BalanceChangeDiffers],
            rows_not_covered: vec![2],
            unproven_posting_dates: BTreeSet::new(),
        }
    );
}

#[test]
fn no_row_is_set_aside_without_one_clear_period() {
    let rows = vec![posted(2, date(3, 5), 500), posted(3, date(6, 5), 900)];
    for period in [
        Evidence::NotFound,
        Evidence::Conflicting {
            candidates: Vec::new(),
        },
    ] {
        let pdf = StatementEvidence {
            period,
            ..march_pdf(&[(date(3, 5), 500)])
        };
        let result = check(rows.clone(), &pdf);

        assert!(result.findings.contains(&RowNotOnStatement { line: 3 }));
        assert!(result.findings.contains(&BalanceChangeDiffers));
        assert_eq!(result.rows_not_covered, []);
    }
}

#[test]
fn a_posting_date_decides_even_when_the_purchase_was_in_another_period() {
    let bought_before = EntryDates::Both {
        transacted: date(2, 27),
        posted: date(3, 2),
    };
    let posted_after = EntryDates::Both {
        transacted: date(3, 30),
        posted: date(4, 1),
    };
    let rows = vec![row(2, bought_before, 500), row(3, posted_after, 700)];

    assert_eq!(
        check(rows, &march_pdf(&[(date(3, 2), 500)])),
        agrees_except(&[3])
    );
}

#[test]
fn a_transaction_date_near_the_edge_is_covered_only_when_the_pdf_has_the_entry() {
    for near_the_edge in [date(2, 20), date(2, 28), date(3, 25), date(3, 31)] {
        let rows = vec![
            transacted(2, date(3, 10), 500),
            transacted(3, near_the_edge, 700),
        ];
        let with_the_entry = march_pdf(&[(date(3, 10), 500), (near_the_edge, 700)]);
        let without_the_entry = march_pdf(&[(date(3, 10), 500)]);

        assert_eq!(check(rows.clone(), &with_the_entry), agrees_except(&[]));
        assert_eq!(check(rows, &without_the_entry), agrees_except(&[3]));
    }
}

#[test]
fn a_transaction_date_with_time_left_to_post_must_be_in_the_pdf() {
    for early_enough in [date(3, 1), date(3, 24)] {
        let rows = vec![
            transacted(2, date(3, 10), 500),
            transacted(3, early_enough, 700),
        ];

        assert_eq!(
            check(rows, &march_pdf(&[(date(3, 10), 500)])),
            Reconciliation {
                findings: vec![RowNotOnStatement { line: 3 }, BalanceChangeDiffers],
                rows_not_covered: Vec::new(),
                unproven_posting_dates: BTreeSet::new(),
            }
        );
    }
}

#[test]
fn a_transaction_date_after_the_period_is_never_covered() {
    let rows = vec![
        transacted(2, date(3, 10), 500),
        transacted(3, date(4, 1), 700),
    ];
    let march = march_pdf(&[(date(3, 10), 500)]);
    let with_an_april_entry = march_pdf(&[(date(3, 10), 500), (date(4, 1), 700)]);

    assert_eq!(check(rows.clone(), &march), agrees_except(&[3]));
    assert_eq!(
        check(rows, &with_an_april_entry),
        Reconciliation {
            findings: vec![EntryNotInRows { page: 1, line: 2 }, BalanceChangeDiffers],
            rows_not_covered: vec![3],
            unproven_posting_dates: BTreeSet::new(),
        }
    );
}

#[test]
fn a_row_inside_the_period_is_matched_before_one_near_the_edge() {
    let mut pdf = march_pdf(&[(date(3, 10), 500)]);
    pdf.entries[0].dates = PrintedDates::Unclear;
    let rows = vec![
        transacted(2, date(2, 28), 500),
        transacted(3, date(3, 10), 500),
    ];

    assert_eq!(check(rows, &pdf), agrees_except(&[2]));
}

#[test]
fn a_row_that_could_not_be_read_is_flagged_because_its_date_is_unknown() {
    let mut rows = vec![posted(2, date(3, 10), 500), posted(3, date(6, 1), 700)];
    rows[1].outcome = Err(RowProblem::InvalidPostingDate);

    assert_eq!(
        check(rows, &march_pdf(&[(date(3, 10), 500)])),
        Reconciliation {
            findings: vec![UnreadRow { line: 3 }],
            rows_not_covered: Vec::new(),
            unproven_posting_dates: BTreeSet::new(),
        }
    );
}

#[test]
fn the_currency_is_only_compared_on_covered_rows() {
    let pdf = march_pdf(&[(date(3, 10), 500), (date(3, 11), 600)]);
    let in_dollars = |line, day, cents| row_in(Currency::Usd, line, EntryDates::Posted(day), cents);
    let covered = posted(3, date(3, 10), 500);

    assert_eq!(
        check(
            vec![
                in_dollars(2, date(2, 1), 900),
                covered.clone(),
                posted(4, date(3, 11), 600)
            ],
            &pdf
        ),
        agrees_except(&[2])
    );
    assert_eq!(
        check(vec![covered, in_dollars(4, date(3, 11), 600)], &pdf),
        Reconciliation {
            findings: vec![CurrencyDiffers { line: 4 }],
            rows_not_covered: Vec::new(),
            unproven_posting_dates: BTreeSet::new(),
        }
    );
}

#[test]
fn a_missing_fact_is_still_flagged_when_rows_are_not_covered() {
    let pdf = StatementEvidence {
        account: Evidence::NotFound,
        ..march_pdf(&[(date(3, 10), 500)])
    };
    let rows = vec![posted(2, date(3, 10), 500), posted(3, date(4, 10), 700)];

    assert_eq!(
        check(rows, &pdf),
        Reconciliation {
            findings: vec![NotFound(StatementFact::Account)],
            rows_not_covered: vec![3],
            unproven_posting_dates: BTreeSet::new(),
        }
    );
}
