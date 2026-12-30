use std::collections::BTreeMap;

use statementproof_application::{RecordedStatement, StatementKey, find_gaps};
use statementproof_domain::{AmountOwed, Currency, Date, MaskedAccount, StatementPeriod};

use crate::recorded::{day, key, recorded, statement};

type Days = (Date, Date);

fn month(number: i8, opening: i64, closing: i64) -> RecordedStatement {
    let key = key(day(number, 1), day(number, 28));
    RecordedStatement {
        opening_balance: AmountOwed::from_cents(opening),
        closing_balance: AmountOwed::from_cents(closing),
        ..recorded(&statement(key, Vec::new()))
    }
}

fn with_key(
    mut recorded: RecordedStatement,
    change: impl Fn(&mut StatementKey),
) -> RecordedStatement {
    change(&mut recorded.revision.key);
    recorded
}

fn gaps(recorded: &[RecordedStatement]) -> Vec<(Days, Option<Days>)> {
    let days = |period: StatementPeriod| (period.first(), period.last());
    find_gaps(recorded)
        .into_iter()
        .map(|gap| {
            let between = (
                gap.earlier.revision.key.period.last(),
                gap.later.revision.key.period.first(),
            );
            (between, gap.missing_days.map(days))
        })
        .collect()
}

#[test]
fn a_missing_month_is_noticed_until_it_is_recorded() {
    let march = month(3, 100, 250);
    let april = month(4, 250, 700);
    let may = month(5, 700, 900);

    assert_eq!(
        gaps(&[march.clone(), may.clone()]),
        [((day(3, 28), day(5, 1)), Some((day(3, 29), day(4, 30))))]
    );
    assert_eq!(gaps(&[march, may, april]), []);
}

#[test]
fn balances_that_meet_give_no_warning_even_with_days_between() {
    assert_eq!(gaps(&[month(3, 100, 250), month(5, 250, 900)]), []);
}

#[test]
fn balances_that_differ_without_a_day_between_contradict_each_other() {
    let next_day = |statement| {
        with_key(statement, |key| {
            key.period = StatementPeriod::new(day(3, 29), day(4, 28)).unwrap();
        })
    };
    let same_day = |statement| {
        with_key(statement, |key| {
            key.period = StatementPeriod::new(day(3, 28), day(4, 28)).unwrap();
        })
    };
    let march = month(3, 100, 250);

    assert_eq!(
        gaps(&[march.clone(), next_day(month(4, 251, 300))]),
        [((day(3, 28), day(3, 29)), None)]
    );
    assert_eq!(
        gaps(&[march.clone(), same_day(month(4, 251, 300))]),
        [((day(3, 28), day(3, 28)), None)]
    );
    assert_eq!(gaps(&[march, next_day(month(4, 250, 300))]), []);
}

#[test]
fn accounts_and_currencies_are_compared_on_their_own() {
    let other_account = with_key(month(4, 1, 2), |key| {
        key.account = MaskedAccount::from_printed("9876").unwrap();
    });
    let other_currency = with_key(month(4, 3, 4), |key| key.currency = Currency::Usd);
    let march = month(3, 100, 250);
    let april = month(4, 250, 700);

    assert_eq!(gaps(&[march, other_account, other_currency, april]), []);
}

#[test]
fn a_corrected_balance_changes_the_answer() {
    let march = month(3, 100, 250);
    let april = month(4, 260, 700);
    let corrected = month(4, 250, 700);

    assert_eq!(gaps(&[march.clone(), april]).len(), 1);
    assert_eq!(gaps(&[march, corrected]), []);
}

#[test]
fn a_statement_whose_transactions_were_forgotten_still_counts() {
    let forgotten = |statement| RecordedStatement {
        details: None,
        exported: BTreeMap::new(),
        ..statement
    };

    let march = forgotten(month(3, 100, 250));

    assert_eq!(gaps(&[march.clone(), month(5, 700, 900)]).len(), 1);
    assert_eq!(gaps(&[march, forgotten(month(5, 250, 900))]), []);
}

#[test]
fn the_first_statement_of_an_account_gives_no_warning() {
    assert_eq!(gaps(&[]), []);
    assert_eq!(gaps(&[month(3, 100, 250)]), []);
}
