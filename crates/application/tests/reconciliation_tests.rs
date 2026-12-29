use syncengine_application::Finding::{
    BalanceChangeDiffers, BalanceDateOutsidePeriod, Conflicting, CurrencyDiffers, EntryNotInRows,
    NotFound, RowNotOnStatement, RowOutsidePeriod, UnreadRow,
};
use syncengine_application::{
    Evidence, ParsedRow, ParsedStatement, PrintedDates, RowProblem, StatementEntry,
    StatementEvidence, StatementFact, reconcile,
};
use syncengine_domain::{
    AmountOwed, Currency, Date, EntryDates, MaskedAccount, Money, SourceSign, StatementPeriod,
    Transaction,
};

fn date(month: i8, day: i8) -> Date {
    Date::new(2026, month, day).unwrap()
}

fn both(transacted: Date, posted: Date) -> EntryDates {
    EntryDates::Both { transacted, posted }
}

fn row(line: u64, dates: EntryDates, customer_cents: i64) -> ParsedRow {
    row_in(Currency::Cad, line, dates, customer_cents)
}

fn row_in(currency: Currency, line: u64, dates: EntryDates, customer_cents: i64) -> ParsedRow {
    ParsedRow {
        line,
        outcome: Ok(Transaction::new(
            None,
            dates,
            "SYNTHETIC".to_owned(),
            None,
            Money::from_cents(customer_cents, currency),
            SourceSign::PurchasesNegative,
        )
        .unwrap()),
    }
}

fn statement(rows: Vec<ParsedRow>) -> ParsedStatement {
    ParsedStatement {
        header_line: Some(1),
        unused_columns: Vec::new(),
        rows,
    }
}

fn entry(line: usize, dates: PrintedDates, printed_cents: i64) -> StatementEntry {
    StatementEntry {
        page: 1,
        line,
        dates,
        printed_cents,
    }
}

fn found<T>(value: T) -> Evidence<T> {
    Evidence::Found { value, page: 1 }
}

fn rows() -> Vec<ParsedRow> {
    vec![
        row(2, both(date(2, 27), date(3, 2)), -8_420),
        row(3, both(date(3, 5), date(3, 6)), -335),
        row(4, both(date(3, 5), date(3, 6)), -335),
        row(5, both(date(3, 20), date(3, 20)), 5_000),
    ]
}

fn entries() -> Vec<StatementEntry> {
    vec![
        entry(10, PrintedDates::Two(date(2, 27), date(3, 2)), 8_420),
        entry(11, PrintedDates::Two(date(3, 5), date(3, 6)), 335),
        entry(12, PrintedDates::Two(date(3, 5), date(3, 6)), 335),
        entry(13, PrintedDates::Two(date(3, 20), date(3, 20)), -5_000),
    ]
}

fn evidence() -> StatementEvidence {
    StatementEvidence {
        account: found(MaskedAccount::from_printed("1234").unwrap()),
        period: found(StatementPeriod::new(date(3, 1), date(3, 31)).unwrap()),
        opening_balance: found(AmountOwed::from_cents(10_000)),
        closing_balance: found(AmountOwed::from_cents(14_090)),
        balance_date: found(date(3, 31)),
        currency: found(Currency::Cad),
        entries: entries(),
    }
}

#[test]
fn a_matching_pair_has_no_findings() {
    assert_eq!(reconcile(&statement(rows()), &evidence()), []);
}

#[test]
fn a_statement_without_transactions_can_match() {
    let evidence = StatementEvidence {
        closing_balance: found(AmountOwed::from_cents(10_000)),
        entries: Vec::new(),
        ..evidence()
    };

    assert_eq!(reconcile(&statement(Vec::new()), &evidence), []);
}

#[test]
fn a_row_the_pdf_lacks_is_flagged_and_breaks_the_balance() {
    let mut rows = rows();
    rows.push(row(6, both(date(3, 21), date(3, 22)), -100));

    assert_eq!(
        reconcile(&statement(rows), &evidence()),
        [RowNotOnStatement { line: 6 }, BalanceChangeDiffers]
    );
}

#[test]
fn a_repeated_purchase_missing_from_the_csv_is_flagged() {
    let mut rows = rows();
    rows.remove(2);

    assert_eq!(
        reconcile(&statement(rows), &evidence()),
        [EntryNotInRows { page: 1, line: 12 }, BalanceChangeDiffers]
    );
}

#[test]
fn a_different_amount_date_or_sign_is_flagged_on_both_sides() {
    let changed_amount = row(3, both(date(3, 5), date(3, 6)), -336);
    let changed_date = row(3, both(date(3, 5), date(3, 7)), -335);
    let changed_sign = row(3, both(date(3, 5), date(3, 6)), 335);

    for (changed, balance_still_agrees) in [
        (changed_amount, false),
        (changed_date, true),
        (changed_sign, false),
    ] {
        let mut rows = rows();
        rows[1] = changed;
        let mut expected = vec![
            RowNotOnStatement { line: 3 },
            EntryNotInRows { page: 1, line: 12 },
        ];
        if !balance_still_agrees {
            expected.push(BalanceChangeDiffers);
        }
        assert_eq!(reconcile(&statement(rows), &evidence()), expected);
    }
}

#[test]
fn a_reversed_csv_sign_is_caught_by_the_balance() {
    let reversed = [8_420, 335, 335, -5_000];
    let rows = rows()
        .iter()
        .zip(reversed)
        .map(|(original, cents)| {
            let original_entry = original.outcome.as_ref().unwrap();
            let dates = both(
                original_entry.transaction_date().unwrap(),
                original_entry.posting_date().unwrap(),
            );
            row(original.line, dates, cents)
        })
        .collect();

    assert_eq!(
        reconcile(&statement(rows), &evidence()),
        [BalanceChangeDiffers]
    );
}

#[test]
fn a_pdf_may_print_purchases_as_negative() {
    let mut evidence = evidence();
    for entry in &mut evidence.entries {
        entry.printed_cents = -entry.printed_cents;
    }

    assert_eq!(reconcile(&statement(rows()), &evidence), []);
}

#[test]
fn a_pdf_that_never_prints_a_sign_is_checked_by_the_balance() {
    let mut evidence = evidence();
    for entry in &mut evidence.entries {
        entry.printed_cents = entry.printed_cents.abs();
    }
    assert_eq!(reconcile(&statement(rows()), &evidence), []);

    let mut rows = rows();
    rows[3] = row(5, both(date(3, 20), date(3, 20)), -5_000);
    assert_eq!(
        reconcile(&statement(rows), &evidence),
        [BalanceChangeDiffers]
    );
}

#[test]
fn a_pdf_with_one_date_column_may_mean_either_date() {
    let transacted = [date(2, 27), date(3, 5), date(3, 5), date(3, 20)];
    let posted = [date(3, 2), date(3, 6), date(3, 6), date(3, 20)];
    let mixed = [date(2, 27), date(3, 6), date(3, 6), date(3, 20)];
    let with = |dates: [Date; 4]| {
        let mut evidence = evidence();
        for (entry, date) in evidence.entries.iter_mut().zip(dates) {
            entry.dates = PrintedDates::One(date);
        }
        reconcile(&statement(rows()), &evidence)
    };

    assert_eq!(with(transacted), []);
    assert_eq!(with(posted), []);
    assert_eq!(
        with(mixed),
        [
            RowNotOnStatement { line: 2 },
            EntryNotInRows { page: 1, line: 10 }
        ]
    );
}

#[test]
fn a_csv_with_one_date_matches_the_same_date_in_the_pdf() {
    let rows = vec![
        row(2, EntryDates::Transacted(date(2, 27)), -8_420),
        row(3, EntryDates::Posted(date(3, 6)), -335),
        row(4, EntryDates::Posted(date(3, 6)), -335),
        row(5, EntryDates::Posted(date(3, 20)), 5_000),
    ];

    assert_eq!(reconcile(&statement(rows), &evidence()), []);
}

#[test]
fn entries_with_unclear_dates_are_compared_by_amount() {
    let mut evidence = evidence();
    evidence.period = Evidence::NotFound;
    for entry in &mut evidence.entries {
        entry.dates = PrintedDates::Unclear;
    }

    assert_eq!(
        reconcile(&statement(rows()), &evidence),
        [NotFound(StatementFact::Period)]
    );
}

#[test]
fn every_missing_or_conflicting_fact_is_flagged() {
    let missing = StatementEvidence {
        account: Evidence::NotFound,
        period: Evidence::NotFound,
        opening_balance: Evidence::NotFound,
        closing_balance: Evidence::NotFound,
        balance_date: Evidence::NotFound,
        currency: Evidence::NotFound,
        entries: entries(),
    };
    assert_eq!(
        reconcile(&statement(rows()), &missing),
        [
            NotFound(StatementFact::Account),
            NotFound(StatementFact::Period),
            NotFound(StatementFact::OpeningBalance),
            NotFound(StatementFact::ClosingBalance),
            NotFound(StatementFact::BalanceDate),
        ]
    );

    let conflicting = StatementEvidence {
        closing_balance: Evidence::Conflicting { pages: vec![1, 3] },
        currency: Evidence::Conflicting { pages: vec![1, 2] },
        ..evidence()
    };
    assert_eq!(
        reconcile(&statement(rows()), &conflicting),
        [
            Conflicting(StatementFact::ClosingBalance),
            Conflicting(StatementFact::Currency),
        ]
    );
}

#[test]
fn dates_outside_the_period_are_flagged() {
    let period = StatementPeriod::new(date(3, 3), date(3, 19)).unwrap();
    let evidence = StatementEvidence {
        period: found(period),
        ..evidence()
    };

    assert_eq!(
        reconcile(&statement(rows()), &evidence),
        [
            RowOutsidePeriod { line: 2 },
            RowOutsidePeriod { line: 5 },
            BalanceDateOutsidePeriod,
        ]
    );
}

#[test]
fn a_transaction_date_before_the_period_is_allowed_but_not_after_it() {
    let transacted = |day| {
        let rows = vec![row(2, EntryDates::Transacted(day), -8_420)];
        let evidence = StatementEvidence {
            closing_balance: found(AmountOwed::from_cents(18_420)),
            entries: vec![entry(10, PrintedDates::One(day), 8_420)],
            ..evidence()
        };
        reconcile(&statement(rows), &evidence)
    };

    assert_eq!(transacted(date(2, 27)), []);
    assert_eq!(transacted(date(4, 1)), [RowOutsidePeriod { line: 2 }]);
}

#[test]
fn a_row_in_another_currency_is_flagged() {
    let mut rows = rows();
    rows[1] = row_in(Currency::Usd, 3, both(date(3, 5), date(3, 6)), -335);
    let unstated = StatementEvidence {
        currency: Evidence::NotFound,
        ..evidence()
    };

    for evidence in [evidence(), unstated] {
        assert_eq!(
            reconcile(&statement(rows.clone()), &evidence),
            [CurrencyDiffers { line: 3 }]
        );
    }
}

#[test]
fn a_row_that_could_not_be_read_is_flagged() {
    let mut rows = rows();
    rows[0].outcome = Err(RowProblem::InvalidAmount);

    assert_eq!(
        reconcile(&statement(rows), &evidence()),
        [
            UnreadRow { line: 2 },
            EntryNotInRows { page: 1, line: 10 },
            BalanceChangeDiffers,
        ]
    );
}

#[test]
fn a_balance_too_large_to_add_up_is_flagged() {
    let evidence = StatementEvidence {
        opening_balance: found(AmountOwed::from_cents(i64::MAX)),
        closing_balance: found(AmountOwed::from_cents(i64::MAX)),
        ..evidence()
    };

    assert_eq!(
        reconcile(&statement(rows()), &evidence),
        [BalanceChangeDiffers]
    );
}

#[test]
fn debug_output_hides_statement_data() {
    let output = format!(
        "{:?} {:?} {:?}",
        evidence(),
        evidence().entries,
        evidence().closing_balance
    );

    for hidden in ["2026", "8420", "14090", "1234"] {
        assert!(!output.contains(hidden));
    }
}
