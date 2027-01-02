use std::collections::BTreeSet;

use statementproof_application::{
    Assessment, Candidate, ConfirmedStatement, Evidence, EvidenceProblem, Finding, ItemResult,
    NoEvidence, OwnerDecisions, ReviewCause, StatementContents, StatementFact, StatementKey,
    StatementPdf, StoreProblem, assess_pdf, unread_pages,
};
use statementproof_domain::{AmountOwed, Currency, StatementPeriod};

use crate::agreeing_statement::march;
use crate::in_memory_store::InMemoryStore;
use crate::made_up_reading::RULES;
use crate::pdfs::{
    CLOSING_CENTS, OPENING_CENTS, answered, key, owing, pdf, store_of_read, without_closing_balance,
};
use crate::recorded::{day, statement};

fn assess(pdf: &StatementPdf, confirmed: &ConfirmedStatement) -> Assessment {
    let decisions = [answered(pdf, confirmed.clone())].into_iter().collect();
    assess_pdf(pdf, &decisions, &RULES, &store_of_read(&[pdf])).unwrap()
}

fn accepted(pdf: &StatementPdf, confirmed: &ConfirmedStatement) -> StatementContents {
    let ItemResult::New(statement) = assess(pdf, confirmed).result else {
        panic!("the statement was not accepted");
    };
    statement.contents().clone()
}

fn review(causes: impl IntoIterator<Item = ReviewCause>) -> ItemResult {
    ItemResult::NeedsReview(causes.into_iter().collect())
}

fn everything() -> ConfirmedStatement {
    ConfirmedStatement {
        account: Some(key("1234").account),
        period: Some(key("1234").period),
        opening_balance: Some(AmountOwed::from_cents(OPENING_CENTS)),
        closing_balance: Some(AmountOwed::from_cents(CLOSING_CENTS)),
        balance_date: Some(march(31)),
        currency: Some(Currency::Cad),
        confirmations: BTreeSet::new(),
    }
}

#[test]
fn a_pdf_that_states_everything_needs_no_answer() {
    let contents = accepted(&pdf(1, "CAFE", |_| {}), &ConfirmedStatement::default());

    assert_eq!(contents.key, key("1234"));
    assert_eq!(contents.opening_balance.cents(), OPENING_CENTS);
    assert_eq!(contents.closing_balance.cents(), CLOSING_CENTS);
    assert_eq!(contents.balance_date, march(31));
    assert_eq!(contents.transactions.len(), 1);
}

#[test]
fn a_gap_in_the_pdf_is_filled_and_checked() {
    let candidate = |cents| Candidate {
        value: AmountOwed::from_cents(cents),
        page: 1,
    };
    for gap in [
        Evidence::NotFound,
        Evidence::Conflicting {
            candidates: vec![candidate(CLOSING_CENTS), candidate(1)],
        },
    ] {
        let pdf = pdf(1, "CAFE", |evidence| evidence.closing_balance = gap.clone());

        let contents = accepted(&pdf, &owing(CLOSING_CENTS));
        assert_eq!(contents.closing_balance.cents(), CLOSING_CENTS);
        let wrong = assess(&pdf, &owing(1));
        assert_eq!(wrong.result, review([ReviewCause::BalanceChangeDiffers]));
        assert_eq!(wrong.findings, [Finding::BalanceChangeDiffers]);
        assert_eq!(wrong.proposed.len(), 1);
    }
}

#[test]
fn an_account_the_pdf_does_not_show_is_refused_when_it_shows_several() {
    let shown = |digits| Candidate {
        value: key(digits).account,
        page: 1,
    };
    let pdf = pdf(1, "CAFE", |evidence| {
        evidence.account = Evidence::Conflicting {
            candidates: vec![shown("1234"), shown("9876")],
        };
    });
    let choosing = |digits| ConfirmedStatement {
        account: Some(key(digits).account),
        ..ConfirmedStatement::default()
    };

    assert_eq!(accepted(&pdf, &choosing("9876")).key, key("9876"));
    assert_eq!(
        assess(&pdf, &choosing("1243")).result,
        review([ReviewCause::AccountConflicting])
    );
}

#[test]
fn a_value_the_pdf_states_cannot_be_replaced() {
    let other = ConfirmedStatement {
        account: Some(key("9876").account),
        period: StatementPeriod::new(march(2), march(30)),
        opening_balance: Some(AmountOwed::from_cents(1)),
        closing_balance: Some(AmountOwed::from_cents(2)),
        balance_date: Some(march(30)),
        currency: Some(Currency::Usd),
        confirmations: BTreeSet::new(),
    };

    let contents = accepted(&pdf(1, "CAFE", |_| {}), &other);

    assert_eq!(contents.key, key("1234"));
    assert_eq!(contents.opening_balance.cents(), OPENING_CENTS);
    assert_eq!(contents.closing_balance.cents(), CLOSING_CENTS);
    assert_eq!(contents.balance_date, march(31));
}

#[test]
fn every_gap_in_a_pdf_is_named_and_can_be_filled() {
    let pdf = pdf(1, "CAFE", |evidence| {
        evidence.account = Evidence::NotFound;
        evidence.period = Evidence::NotFound;
        evidence.opening_balance = Evidence::NotFound;
        evidence.closing_balance = Evidence::NotFound;
        evidence.balance_date = Evidence::NotFound;
        evidence.currency = Evidence::NotFound;
    });
    let names_it =
        |assessment: &Assessment, fact| assessment.findings.contains(&Finding::NotFound(fact));
    let nothing = assess(&pdf, &ConfirmedStatement::default());
    let only_currency = ConfirmedStatement {
        currency: Some(Currency::Cad),
        ..ConfirmedStatement::default()
    };

    for fact in [
        StatementFact::Account,
        StatementFact::Period,
        StatementFact::OpeningBalance,
        StatementFact::ClosingBalance,
        StatementFact::BalanceDate,
    ] {
        assert!(names_it(&nothing, fact), "{fact:?}");
        assert!(names_it(&assess(&pdf, &only_currency), fact), "{fact:?}");
    }
    assert_eq!(nothing.proposed, []);
    assert!(names_it(&nothing, StatementFact::Currency));
    assert_eq!(accepted(&pdf, &everything()).key, key("1234"));
}

#[test]
fn a_currency_that_is_not_printed_is_the_one_of_the_earlier_statements() {
    let in_april = |digits, currency| StatementKey {
        currency,
        period: StatementPeriod::new(day(4, 1), day(4, 30)).unwrap(),
        ..key(digits)
    };
    let unnamed = pdf(1, "CAFE", |evidence| evidence.currency = Evidence::NotFound);
    let several = pdf(1, "CAFE", |evidence| {
        let candidates = [Currency::Cad, Currency::Usd].map(|value| Candidate { value, page: 1 });
        evidence.currency = Evidence::Conflicting {
            candidates: candidates.into(),
        };
    });
    let assess_after = |pdf: &StatementPdf, earlier: &[StatementKey]| {
        let mut store = store_of_read(&[pdf]);
        for key in earlier {
            store.hold(&statement(key.clone(), Vec::new()));
        }
        let assessment = assess_pdf(pdf, &OwnerDecisions::default(), &RULES, &store);
        assessment.unwrap().result
    };

    let [canadian, american] = [Currency::Cad, Currency::Usd].map(|it| in_april("1234", it));
    for earlier in [&canadian, &american] {
        let result = assess_after(&unnamed, std::slice::from_ref(earlier));
        let ItemResult::New(statement) = result else {
            panic!("{result:?}");
        };
        assert_eq!(statement.contents().key.currency, earlier.currency);
    }
    let asks = review([ReviewCause::CurrencyNotFound]);
    assert_eq!(assess_after(&unnamed, &[]), asks);
    assert_eq!(assess_after(&unnamed, &[canadian.clone(), american]), asks);
    assert_eq!(
        assess_after(&unnamed, &[in_april("9876", Currency::Cad)]),
        asks
    );
    assert_eq!(
        assess_after(&several, &[canadian]),
        review([ReviewCause::CurrencyConflicting])
    );
}

#[test]
fn a_pdf_waits_for_its_reading_whatever_the_owner_confirmed() {
    let pdf = pdf(1, "CAFE", without_closing_balance);
    let decisions = [answered(&pdf, everything())].into_iter().collect();

    let assessment = assess_pdf(&pdf, &decisions, &RULES, &InMemoryStore::default()).unwrap();

    assert_eq!(assessment.result, review([ReviewCause::PagesNotRead]));
    assert_eq!(assessment.findings, []);
}

#[test]
fn a_pdf_that_cannot_be_opened_is_never_read_by_the_assistant() {
    let mut pdf = pdf(1, "CAFE", |_| {});
    let store = store_of_read(&[&pdf]);
    pdf.evidence = Err(NoEvidence::Problem(EvidenceProblem::Damaged));

    let assessment = assess_pdf(&pdf, &OwnerDecisions::default(), &RULES, &store).unwrap();

    assert_eq!(assessment.result, review([ReviewCause::PdfUnreadable]));
    let unread = unread_pages([&pdf], &RULES, &InMemoryStore::default());
    assert_eq!(unread, Ok(Vec::new()));
}

#[test]
fn a_history_that_cannot_be_read_stops_the_assessment() {
    let pdf = pdf(1, "CAFE", |_| {});
    let store = InMemoryStore {
        history_problem: Some(StoreProblem::Unavailable),
        ..InMemoryStore::default()
    };

    assert_eq!(
        assess_pdf(&pdf, &OwnerDecisions::default(), &RULES, &store),
        Err(StoreProblem::Unavailable)
    );
}

#[test]
fn confirmed_values_stay_out_of_debug_output() {
    assert_eq!(format!("{:?}", everything()), "ConfirmedStatement { .. }");
}
