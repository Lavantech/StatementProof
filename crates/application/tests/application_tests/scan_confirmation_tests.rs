use std::collections::BTreeSet;

use statementproof_application::{
    Candidate, Confirmation, ConfirmedStatement, DecisionStore, Evidence, EvidenceProblem, Finding,
    ItemResult, NoEvidence, ProposalStore, ReviewCause, StatementEvidence, StatementPdf,
    VerifiedStatement, assess_pdf, discard_wrong_reading,
};
use statementproof_domain::{AmountOwed, MaskedAccount};

use crate::made_up_reading::RULES;
use crate::pdfs::{CLOSING_CENTS, answered, intake, owing, pdf, store_of_read};

fn scanned(evidence: &mut StatementEvidence) {
    evidence.is_scanned = true;
}

fn misread(evidence: &mut StatementEvidence) {
    scanned(evidence);
    let account = |digits| MaskedAccount::from_printed(digits).unwrap();
    evidence.account = Evidence::Conflicting {
        candidates: vec![
            Candidate {
                value: account("1111"),
                page: 1,
            },
            Candidate {
                value: account("7777"),
                page: 2,
            },
        ],
    };
    evidence.closing_balance = Evidence::Found {
        value: AmountOwed::from_cents(99_999),
        page: 1,
    };
}

fn compared(statement: ConfirmedStatement) -> ConfirmedStatement {
    ConfirmedStatement {
        confirmations: BTreeSet::from([Confirmation::Scan]),
        ..statement
    }
}

fn assess(pdf: &StatementPdf, confirmed: ConfirmedStatement) -> ItemResult {
    let decisions = [answered(pdf, confirmed)].into_iter().collect();
    let assessment = assess_pdf(pdf, &decisions, &RULES, &store_of_read(&[pdf])).unwrap();
    assessment.result
}

fn waits_for(cause: ReviewCause) -> ItemResult {
    ItemResult::NeedsReview(BTreeSet::from([cause]))
}

fn recorded(result: ItemResult) -> VerifiedStatement {
    match result {
        ItemResult::New(statement) => statement,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_scan_that_adds_up_still_waits_for_the_owner() {
    let pdf = pdf(1, "SHOP", scanned);
    let nothing = ConfirmedStatement::default;

    let decisions = [answered(&pdf, nothing())].into_iter().collect();
    let assessment = assess_pdf(&pdf, &decisions, &RULES, &store_of_read(&[&pdf])).unwrap();
    assert_eq!(assessment.result, waits_for(ReviewCause::ScanNotConfirmed));
    assert_eq!(assessment.findings, [Finding::ScanNotConfirmed]);
    assert_eq!(assessment.proposed.len(), 1);

    recorded(assess(&pdf, compared(nothing())));
}

#[test]
fn what_the_owner_reads_on_the_paper_counts_more_than_the_scan() {
    let pdf = pdf(1, "SHOP", misread);
    let paper = ConfirmedStatement {
        account: MaskedAccount::from_printed("1234"),
        ..owing(CLOSING_CENTS)
    };

    let wrong = compared(ConfirmedStatement {
        account: paper.account.clone(),
        ..ConfirmedStatement::default()
    });
    assert_eq!(
        assess(&pdf, wrong),
        waits_for(ReviewCause::BalanceChangeDiffers)
    );
    let statement = recorded(assess(&pdf, compared(paper)));

    let contents = statement.contents();
    assert_eq!(contents.key.account.last_digits(), "1234");
    assert_eq!(contents.closing_balance.cents(), CLOSING_CENTS);
}

#[test]
fn a_confirmation_never_makes_a_scan_right_that_does_not_add_up() {
    let pdf = pdf(1, "SHOP", |evidence| {
        scanned(evidence);
        evidence.closing_balance = Evidence::Found {
            value: AmountOwed::from_cents(CLOSING_CENTS + 1),
            page: 1,
        };
    });

    assert_eq!(
        assess(&pdf, compared(ConfirmedStatement::default())),
        waits_for(ReviewCause::BalanceChangeDiffers)
    );
}

#[test]
fn a_scan_of_a_recorded_statement_needs_no_answer() {
    let original = pdf(1, "SHOP", |_| {});
    let statement = recorded(assess(&original, ConfirmedStatement::default()));
    let scan = pdf(2, "SH0P", scanned);
    let mut store = store_of_read(&[&scan]);
    store.hold(&statement);

    let assessment = assess_pdf(&scan, &[].into_iter().collect(), &RULES, &store).unwrap();

    let key = statement.contents().key.clone();
    assert_eq!(assessment.result, ItemResult::Unchanged(key));
}

#[test]
fn another_reading_has_to_be_compared_again() {
    let pdf = pdf(1, "SHOP", |evidence| {
        scanned(evidence);
        evidence.closing_balance = Evidence::NotFound;
    });
    let mut store = store_of_read(&[&pdf]);
    let decision = answered(&pdf, compared(ConfirmedStatement::default()));
    store.record_decision(&decision).unwrap();

    let intake = intake(vec![pdf.clone()]);
    assert!(discard_wrong_reading(&pdf.fingerprint, &intake, &RULES, &mut store).unwrap());

    let decisions = store.decisions().unwrap();
    assert_eq!(
        decisions.confirmed(&pdf.fingerprint),
        ConfirmedStatement::default()
    );
    assert!(store.proposals(&pdf.fingerprint).unwrap().is_empty());
}

#[test]
fn only_a_scan_without_its_text_waits_for_it() {
    let read = pdf(1, "SHOP", scanned);
    let with = |problem| StatementPdf {
        evidence: Err(NoEvidence::Problem(problem)),
        ..read.clone()
    };

    assert!(with(EvidenceProblem::ScanWaiting).waits_for_its_scan());
    assert!(!with(EvidenceProblem::ScanUnclear).waits_for_its_scan());
    assert!(!read.waits_for_its_scan());
}
