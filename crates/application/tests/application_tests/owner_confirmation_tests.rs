use std::collections::BTreeSet;

use statementproof_application::{
    Confirmation, ConfirmedStatement, Evidence, ItemResult, ReviewCause, StatementContents,
    StatementEvidence, StatementPdf, VerifiedStatement, assess_pdf,
};
use statementproof_domain::{Date, StatementPeriod};

use crate::in_memory_store::InMemoryStore;
use crate::pdfs::{answered, pdf_listing, read_by_ai};
use crate::recorded::recorded;
use crate::scripted_ai::WITHOUT_AI;

fn assess(
    pdf: &StatementPdf,
    earlier: Option<&StatementContents>,
    confirmations: BTreeSet<Confirmation>,
) -> ItemResult {
    let confirmed = ConfirmedStatement {
        confirmations,
        ..ConfirmedStatement::default()
    };
    let decisions = [answered(pdf, confirmed)].into_iter().collect();
    let earlier = earlier.map(|contents| {
        let statement = VerifiedStatement::from_record(contents.clone());
        recorded(&statement.unwrap())
    });
    let store = InMemoryStore {
        recorded: earlier.into_iter().collect(),
        ..read_by_ai(&[pdf])
    };
    assess_pdf(pdf, &decisions, &WITHOUT_AI, &store)
        .unwrap()
        .result
}

fn accepted(result: ItemResult) -> StatementContents {
    match result {
        ItemResult::New(statement) => statement.contents().clone(),
        other => panic!("{other:?}"),
    }
}

fn repeats() -> ItemResult {
    ItemResult::NeedsReview(BTreeSet::from([ReviewCause::BankIdsRepeat]))
}

#[test]
fn an_id_the_bank_gave_twice_is_never_exported_without_the_owner() {
    let twice = pdf_listing(1, &[("SHOP #7", -450), ("SHOP #7", -300)], |_| {});

    assert_eq!(assess(&twice, None, BTreeSet::new()), repeats());
    let without_ids = BTreeSet::from([Confirmation::NoBankIds]);
    let contents = accepted(assess(&twice, None, without_ids));

    assert_eq!(contents.transactions.len(), 2);
    assert!(
        contents
            .transactions
            .iter()
            .all(|transaction| transaction.bank_id.is_none())
    );
}

#[test]
fn an_id_of_another_statement_is_a_repeated_id() {
    let of_april = |evidence: &mut StatementEvidence| {
        let april = |day| Date::new(2026, 4, day).unwrap();
        evidence.period = Evidence::Found {
            value: StatementPeriod::new(april(1), april(30)).unwrap(),
            page: 1,
        };
        evidence.balance_date = Evidence::Found {
            value: april(30),
            page: 1,
        };
    };
    let march = pdf_listing(1, &[("SHOP #7", -450)], |_| {});
    let recorded = accepted(assess(&march, None, BTreeSet::new()));
    assert_eq!(recorded.transactions[0].bank_id.as_deref(), Some("7"));
    let april = |shop| pdf_listing(2, &[(shop, -450)], of_april);

    assert_eq!(
        assess(&april("SHOP #7"), Some(&recorded), BTreeSet::new()),
        repeats()
    );
    accepted(assess(&april("SHOP #8"), Some(&recorded), BTreeSet::new()));
    assert_eq!(
        assess(&march, Some(&recorded), BTreeSet::new()),
        ItemResult::Unchanged(recorded.key.clone())
    );
}

#[test]
fn every_confirmation_is_found_by_its_code() {
    for confirmation in Confirmation::ALL {
        assert_eq!(
            Confirmation::from_code(confirmation.code()),
            Some(confirmation)
        );
    }
    assert_eq!(Confirmation::Direction.code(), "direction");
    assert_eq!(Confirmation::from_code("everything"), None);
}
