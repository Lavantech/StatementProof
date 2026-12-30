use std::path::PathBuf;

use statementproof_application::{
    ConfirmedStatement, Evidence, OwnerDecision, OwnerDecisions, ProposalStore, StatementEvidence,
    StatementFile, StatementIntake, StatementKey, StatementPdf, TransactionProposer,
};
use statementproof_domain::{
    AmountOwed, Currency, EntryDates, Fingerprint, MaskedAccount, StatementPeriod,
};

use crate::agreeing_statement::{Entry, agreeing_statement, march};
use crate::in_memory_store::InMemoryStore;
use crate::scripted_ai::{CarefulAi, PAID, printed_pages};

pub(crate) const OPENING_CENTS: i64 = 10_000;
pub(crate) const CLOSING_CENTS: i64 = 10_450;

pub(crate) type Printed = (&'static str, i64);

pub(crate) fn pdf(
    fingerprint: u8,
    description: &'static str,
    change: impl Fn(&mut StatementEvidence),
) -> StatementPdf {
    pdf_listing(fingerprint, &[(description, -450)], change)
}

pub(crate) fn pdf_listing(
    fingerprint: u8,
    printed: &[Printed],
    change: impl Fn(&mut StatementEvidence),
) -> StatementPdf {
    let entries = printed.iter().map(|(description, cents)| Entry {
        id: None,
        dates: EntryDates::Both {
            transacted: march(4),
            posted: march(5),
        },
        description,
        cents: *cents,
    });
    let lines = printed.iter().map(|(description, cents)| {
        let mark = if *cents > 0 { PAID } else { "" };
        format!("4 5 {description} {} {mark}", cents.abs())
    });
    let (_, mut evidence) = agreeing_statement(&entries.collect::<Vec<_>>());
    evidence.text = printed_pages(&[&lines.collect::<Vec<_>>().join("\n")]);
    change(&mut evidence);
    StatementPdf {
        file: StatementFile::new(PathBuf::from("inbox"), PathBuf::from("file")),
        fingerprint: Fingerprint::from_sha256([fingerprint; 32]),
        evidence: Ok(evidence),
    }
}

pub(crate) fn read_by_ai(pdfs: &[&StatementPdf]) -> InMemoryStore {
    let mut store = InMemoryStore::default();
    for pdf in pdfs {
        for page in &pdf.evidence.as_ref().unwrap().text.pages {
            let proposals = CarefulAi.propose(page).unwrap();
            store
                .record_proposals(&pdf.fingerprint, page.number, &proposals)
                .unwrap();
        }
    }
    store
}

pub(crate) fn of_account(digits: &'static str) -> impl Fn(&mut StatementEvidence) {
    move |evidence| {
        evidence.account = Evidence::Found {
            value: MaskedAccount::from_printed(digits).unwrap(),
            page: 1,
        };
    }
}

pub(crate) fn without_closing_balance(evidence: &mut StatementEvidence) {
    evidence.closing_balance = Evidence::NotFound;
}

pub(crate) fn without_signs(evidence: &mut StatementEvidence) {
    for entry in &mut evidence.entries {
        entry.printed_cents = entry.printed_cents.abs();
    }
}

pub(crate) fn owing(closing_cents: i64) -> ConfirmedStatement {
    ConfirmedStatement {
        closing_balance: Some(AmountOwed::from_cents(closing_cents)),
        ..ConfirmedStatement::default()
    }
}

pub(crate) fn key(digits: &str) -> StatementKey {
    StatementKey {
        account: MaskedAccount::from_printed(digits).unwrap(),
        currency: Currency::Cad,
        period: StatementPeriod::new(march(1), march(31)).unwrap(),
    }
}

pub(crate) fn intake(statements: Vec<StatementPdf>) -> StatementIntake {
    StatementIntake {
        statements,
        duplicates: Vec::new(),
        refused: Vec::new(),
        other_files: 0,
    }
}

pub(crate) fn answered(pdf: &StatementPdf, statement: ConfirmedStatement) -> OwnerDecision {
    OwnerDecision {
        statement,
        ..OwnerDecisions::default().next(&pdf.fingerprint)
    }
}
