use std::collections::BTreeSet;
use std::path::PathBuf;

use statementproof_application::{
    ConfirmedStatement, Evidence, OwnerDecision, OwnerDecisions, SourceContent, SourceFile,
    StatementEvidence, StatementFile, StatementGroup, StatementIntake, StatementKey,
};
use statementproof_domain::{
    AmountOwed, Currency, EntryDates, ExtractionPlan, Fingerprint, MaskedAccount, StatementPeriod,
};

use crate::agreeing_pair::{Entry, agreeing_pair, march};

pub(crate) const OPENING_CENTS: i64 = 10_000;
pub(crate) const CLOSING_CENTS: i64 = 10_450;
pub(crate) const PAIR: ExtractionPlan = ExtractionPlan::Csv {
    has_pdf_evidence: true,
};
pub(crate) const CSV_ALONE: ExtractionPlan = ExtractionPlan::Csv {
    has_pdf_evidence: false,
};

pub(crate) fn source(fingerprint: u8, content: SourceContent) -> SourceFile {
    SourceFile {
        file: StatementFile::new(PathBuf::from("inbox"), PathBuf::from("file")),
        fingerprint: Fingerprint::from_sha256([fingerprint; 32]),
        content,
    }
}

pub(crate) fn pair(
    fingerprints: [u8; 2],
    description: &'static str,
    change: impl Fn(&mut StatementEvidence),
) -> StatementGroup {
    let (statement, mut evidence) = agreeing_pair(&[purchase(description)]);
    change(&mut evidence);
    StatementGroup {
        plan: PAIR,
        sources: vec![
            source(fingerprints[0], SourceContent::Csv(Ok(statement))),
            source(fingerprints[1], SourceContent::Pdf(Ok(evidence))),
        ],
    }
}

pub(crate) fn of_account(digits: &'static str) -> impl Fn(&mut StatementEvidence) {
    move |evidence| {
        evidence.account = Evidence::Found {
            value: MaskedAccount::from_printed(digits).unwrap(),
            page: 1,
        };
    }
}

pub(crate) fn key(digits: &str) -> StatementKey {
    StatementKey {
        account: MaskedAccount::from_printed(digits).unwrap(),
        currency: Currency::Cad,
        period: StatementPeriod::new(march(1), march(31)).unwrap(),
    }
}

pub(crate) fn intake(groups: Vec<StatementGroup>) -> StatementIntake {
    StatementIntake {
        groups,
        duplicates: Vec::new(),
        refused: Vec::new(),
        other_files: 0,
    }
}

pub(crate) fn csv_alone(fingerprint: u8) -> StatementGroup {
    let (statement, _) = agreeing_pair(&[purchase("CAFE")]);
    StatementGroup {
        plan: CSV_ALONE,
        sources: vec![source(fingerprint, SourceContent::Csv(Ok(statement)))],
    }
}

pub(crate) fn confirmed() -> ConfirmedStatement {
    ConfirmedStatement {
        account: MaskedAccount::from_printed("1234"),
        period: StatementPeriod::new(march(1), march(31)),
        opening_balance: Some(AmountOwed::from_cents(OPENING_CENTS)),
        closing_balance: Some(AmountOwed::from_cents(CLOSING_CENTS)),
        balance_date: Some(march(31)),
        currency: None,
        confirmations: BTreeSet::new(),
    }
}

pub(crate) fn answered_with(
    earlier: &[OwnerDecision],
    group: &StatementGroup,
    confirmed: &ConfirmedStatement,
) -> OwnerDecisions {
    let before: OwnerDecisions = earlier.iter().cloned().collect();
    let decision = OwnerDecision {
        statement: confirmed.clone(),
        ..before.next(&group.source_set())
    };
    earlier.iter().cloned().chain([decision]).collect()
}

fn purchase(description: &'static str) -> Entry {
    Entry {
        id: None,
        dates: EntryDates::Posted(march(5)),
        description,
        cents: -450,
    }
}
