use statementproof_application::MissingPostingDates::{BlockExport, UseTransactionDates};
use statementproof_application::{
    DoesNotAddUp, Evidence, Finding, MissingPostingDates, PostedTransaction, PrintedDates,
    ProposedRow, StatementEvidence, StatementFact, VerifiedStatement,
};
use statementproof_domain::EntryDates::{Both, Posted, Transacted};
use statementproof_domain::{
    AmountOwed, Currency, ForeignDetails, Money, StatementPeriod, TransactionKind,
};

use crate::agreeing_statement::{Entry, agreeing_statement, march};

fn entry(id: Option<&'static str>, cents: i64) -> Entry {
    Entry {
        id,
        dates: Both {
            transacted: march(4),
            posted: march(5),
        },
        description: "SYNTHETIC CAFE",
        cents,
    }
}

fn verify(read: &(Vec<ProposedRow>, StatementEvidence)) -> VerifiedStatement {
    VerifiedStatement::verify(&read.0, &read.1, BlockExport).unwrap()
}

#[test]
fn a_statement_that_agrees_with_its_pdf_is_verified() {
    let verified = verify(&agreeing_statement(&[
        entry(Some("bank-1"), -450),
        entry(None, 2_000),
    ]));

    assert_eq!(verified.contents().key.account.last_digits(), "1234");
    assert_eq!(verified.contents().key.currency, Currency::Cad);
    assert!(verified.contents().key.period == StatementPeriod::new(march(1), march(31)).unwrap());
    assert_eq!(
        verified.contents().closing_balance.cents(),
        10_000 + 450 - 2_000
    );
    assert_eq!(verified.contents().balance_date, march(31));
    let transaction = |bank_id: Option<&str>, kind, cents| PostedTransaction {
        kind: Some(kind),
        category: None,
        posted: march(5),
        transacted: Some(march(4)),
        amount: Money::from_cents(cents, Currency::Cad),
        description: "SYNTHETIC CAFE".to_owned(),
        bank_id: bank_id.map(str::to_owned),
        foreign: ForeignDetails::default(),
    };
    assert_eq!(
        verified.contents().transactions,
        [
            transaction(Some("bank-1"), TransactionKind::Purchase, -450),
            transaction(None, TransactionKind::Payment, 2_000)
        ]
    );
}

#[test]
fn a_type_and_a_printable_category_are_kept() {
    let mut read = agreeing_statement(&[entry(None, -450)]);
    let fee = read.0[0].outcome.as_mut().unwrap();
    fee.kind = TransactionKind::Fee;
    fee.category = Some("MONTHLY\tCOSTS ".to_owned());

    let verified = verify(&read);

    let transaction = &verified.contents().transactions[0];
    assert_eq!(transaction.kind, Some(TransactionKind::Fee));
    assert_eq!(transaction.category.as_deref(), Some("MONTHLY COSTS"));
}

#[test]
fn identical_purchases_stay_separate_with_and_without_ids() {
    for id in [None, Some("same")] {
        let verified = verify(&agreeing_statement(&[entry(id, -450), entry(id, -450)]));

        assert_eq!(verified.contents().transactions.len(), 2);
    }
}

#[test]
fn every_missing_fact_blocks_the_export() {
    let (rows, evidence) = agreeing_statement(&[entry(None, -450)]);
    let without = [
        (
            StatementEvidence {
                account: Evidence::NotFound,
                ..evidence.clone()
            },
            StatementFact::Account,
        ),
        (
            StatementEvidence {
                closing_balance: Evidence::NotFound,
                ..evidence.clone()
            },
            StatementFact::ClosingBalance,
        ),
        (
            StatementEvidence {
                balance_date: Evidence::NotFound,
                ..evidence.clone()
            },
            StatementFact::BalanceDate,
        ),
        (
            StatementEvidence {
                opening_balance: Evidence::NotFound,
                ..evidence.clone()
            },
            StatementFact::OpeningBalance,
        ),
        (
            StatementEvidence {
                period: Evidence::NotFound,
                ..evidence.clone()
            },
            StatementFact::Period,
        ),
        (
            StatementEvidence {
                currency: Evidence::NotFound,
                ..evidence
            },
            StatementFact::Currency,
        ),
    ];

    for (evidence, fact) in without {
        assert_eq!(
            VerifiedStatement::verify(&rows, &evidence, BlockExport).unwrap_err(),
            [Finding::NotFound(fact)]
        );
    }
}

#[test]
fn a_balance_that_does_not_add_up_blocks_the_export() {
    let (rows, mut evidence) = agreeing_statement(&[entry(None, -450)]);
    evidence.closing_balance = Evidence::Found {
        value: AmountOwed::from_cents(1),
        page: 1,
    };

    assert_eq!(
        VerifiedStatement::verify(&rows, &evidence, BlockExport).unwrap_err(),
        [Finding::BalanceChangeDiffers]
    );
}

#[test]
fn a_statement_without_transactions_can_be_verified() {
    assert_eq!(verify(&agreeing_statement(&[])).contents().transactions, []);
}

#[test]
fn a_transaction_date_only_becomes_a_posting_date_when_the_owner_agrees() {
    let with_dates = |dates| Entry {
        dates,
        ..entry(None, -450)
    };
    let mut read = agreeing_statement(&[
        with_dates(Transacted(march(7))),
        with_dates(Posted(march(8))),
        with_dates(Transacted(march(9))),
    ]);
    read.1.entries[1].dates = PrintedDates::One(march(8));
    let verify = |choice| VerifiedStatement::verify(&read.0, &read.1, choice);

    assert_eq!(MissingPostingDates::default(), BlockExport);
    assert_eq!(
        verify(BlockExport).unwrap_err(),
        [
            Finding::PostingDateMissing { row: 1 },
            Finding::PostingDateMissing { row: 2 },
            Finding::PostingDateMissing { row: 3 }
        ]
    );
    let confirmed = verify(UseTransactionDates).unwrap();
    let dates: Vec<_> = confirmed
        .contents()
        .transactions
        .iter()
        .map(|transaction| (transaction.posted, transaction.transacted))
        .collect();
    assert_eq!(
        dates,
        [
            (march(7), Some(march(7))),
            (march(8), Some(march(8))),
            (march(9), Some(march(9)))
        ]
    );
}

#[test]
fn a_description_is_kept_without_characters_a_file_cannot_hold() {
    let describe = |description| {
        let described = Entry {
            description,
            ..entry(None, -450)
        };
        let verified = verify(&agreeing_statement(&[described]));
        verified.contents().transactions[0].description.clone()
    };
    let too_long: &'static str = "é".repeat(300).leak();

    assert_eq!(describe("CAFÉ <A&B> \"1\""), "CAFÉ <A&B> \"1\"");
    assert_eq!(describe("\u{1}CAFE\u{0}NORTH\u{7f}"), "CAFE NORTH");
    assert_eq!(describe(too_long), "é".repeat(255));
}

#[test]
fn a_record_has_to_add_up_in_one_currency() {
    let recorded = verify(&agreeing_statement(&[entry(None, -450)]))
        .contents()
        .clone();
    let mut other_balance = recorded.clone();
    other_balance.closing_balance = AmountOwed::from_cents(1);
    let mut other_currency = recorded.clone();
    other_currency.key.currency = Currency::Usd;
    let mut too_large = recorded.clone();
    too_large.transactions[0].amount = Money::from_cents(i64::MIN, Currency::Cad);

    assert!(VerifiedStatement::from_record(recorded).is_ok());
    for changed in [other_balance, other_currency, too_large] {
        assert_eq!(
            VerifiedStatement::from_record(changed).unwrap_err(),
            DoesNotAddUp
        );
    }
}

#[test]
fn debug_output_hides_statement_data() {
    let verified = verify(&agreeing_statement(&[entry(Some("bank-1"), -450)]));
    let output = format!("{verified:?} {:?}", verified.contents().transactions);

    assert!(output.contains("VerifiedStatement"));
    assert!(output.contains("PostedTransaction"));
    for hidden in ["1234", "450", "CAFE", "bank-1", "2026"] {
        assert!(!output.contains(hidden), "{hidden}");
    }
}
