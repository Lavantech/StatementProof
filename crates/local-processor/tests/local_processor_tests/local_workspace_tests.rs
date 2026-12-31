use std::collections::BTreeSet;

use statementproof_application::ExportScope::{Everything, NewAndCorrected};
use statementproof_application::{
    ConfirmedStatement, DecisionProblem, Finding, ItemResult, ReviewCause, StoreProblem,
};
use statementproof_domain::{AmountOwed, MaskedAccount};
use statementproof_local_processor::{
    Configuration, LocalProcessor, LocalWorkspace, ProcessingProblem,
};
use statementproof_pdf_drawing::draw_pages;

use crate::bank_files::BankFiles;
use crate::file_names::file_names;
use crate::full_disk::{accept_results, refuse_results};
use crate::made_up_assistant::read_everything;
use crate::mood::Mood;
use crate::synthetic_statement::text_of;

const MORE_FILES_THAN_ALLOWED: usize = 10_001;

struct Home {
    files: BankFiles,
    processor: LocalProcessor,
}

impl Home {
    fn new(files: BankFiles, settings: &str) -> Self {
        let home = Self::open(files, settings);
        read_everything(Mood::Careful, home.workspace());
        home
    }

    fn open(files: BankFiles, settings: &str) -> Self {
        let configuration = Configuration::parse(&files.settings("home", settings)).unwrap();
        Self {
            files,
            processor: LocalProcessor::open(&configuration).unwrap(),
        }
    }

    fn workspace(&self) -> &LocalWorkspace {
        &self.processor.workspaces()["home"]
    }

    fn process(&self) -> Vec<ItemResult> {
        let items = self.workspace().process().unwrap().items.into_iter();
        items.map(|item| item.assessment.result).collect()
    }
}

fn with_months(months: usize) -> BankFiles {
    let files = BankFiles::new(&["home"]);
    for month in 0..months {
        files.add_month("home", month);
    }
    files
}

fn with_january(text: &str) -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.write("home", "january.pdf", draw_pages(&[text]));
    files
}

fn without_posting_dates() -> BankFiles {
    with_january(
        &text_of(0)
            .replace("Post date|", "")
            .replace("Jan 4|", "")
            .replace("Jan 16|", ""),
    )
}

#[test]
fn proven_statements_are_recorded_and_can_be_exported() {
    let home = Home::new(with_months(2), "");

    let results = home.process();

    assert!(matches!(
        results[..],
        [ItemResult::New(_), ItemResult::New(_)]
    ));
    assert_eq!(home.workspace().statements().unwrap().len(), 2);
    assert_eq!(
        home.workspace()
            .export(NewAndCorrected, &BTreeSet::new())
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        home.workspace().export(NewAndCorrected, &BTreeSet::new()),
        Ok(vec![])
    );
    assert_eq!(
        home.workspace()
            .export(Everything, &BTreeSet::new())
            .unwrap()
            .len(),
        2
    );
    assert_eq!(file_names(&home.files.folder("home", "outbox")).len(), 2);
}

#[test]
fn the_same_files_again_change_nothing() {
    let home = Home::new(with_months(1), "");
    home.process();

    assert!(matches!(home.process()[..], [ItemResult::Unchanged(_)]));
}

#[test]
fn processing_forgets_the_details_of_an_old_export() {
    let settings = "retention = { hybrid = { days_after_export = 0 } }";
    let home = Home::new(with_months(1), settings);
    home.process();
    let everything = BTreeSet::new();
    home.workspace()
        .export(NewAndCorrected, &everything)
        .unwrap();
    let has_details = || home.workspace().statements().unwrap()[0].details.is_some();
    assert!(has_details());

    home.process();

    assert!(!has_details());
}

#[test]
fn statements_that_could_not_be_saved_are_recorded_the_next_time() {
    let home = Home::new(with_months(2), "");
    refuse_results(&home.files, "home");

    let stopped = home.workspace().process().unwrap_err();

    assert_eq!(stopped, ProcessingProblem::Store(StoreProblem::Unavailable));
    accept_results(&home.files, "home");
    assert!(matches!(
        home.process()[..],
        [ItemResult::New(_), ItemResult::New(_)]
    ));
}

#[test]
fn a_pdf_that_cannot_be_read_stops_nothing_else() {
    let files = with_months(1);
    files.write("home", "damaged.pdf", "no PDF");
    let home = Home::new(files, "");

    let results = home.process();

    let unreadable = ItemResult::NeedsReview(BTreeSet::from([ReviewCause::PdfUnreadable]));
    assert_eq!(results.len(), 2);
    assert!(results.contains(&unreadable));
    let exports = home.workspace().export(NewAndCorrected, &BTreeSet::new());
    assert_eq!(exports.unwrap().len(), 1);
}

#[test]
fn a_decision_is_checked_remembered_and_used_the_next_time() {
    let text = text_of(0)
        .replace("Account number: **** **** **** 1234\n", "")
        .replace("Previous balance|New balance|", "")
        .replace("$80.00|$699.75|", "");
    let home = Home::new(with_january(&text), "");
    home.process();
    let [item] = &home.workspace().review().unwrap().items[..] else {
        panic!("one statement waits");
    };
    let mut decision = item.next_decision.clone();
    let mut confirm = |closing_cents| {
        decision.statement = ConfirmedStatement {
            account: MaskedAccount::from_printed("1234"),
            opening_balance: Some(AmountOwed::from_cents(80_00)),
            closing_balance: Some(AmountOwed::from_cents(closing_cents)),
            ..ConfirmedStatement::default()
        };
        home.workspace().decide(&decision)
    };

    let Err(DecisionProblem::StillBlocked(blocked)) = confirm(699_76) else {
        panic!("a balance that is one cent off was accepted");
    };
    assert_eq!(
        blocked.assessment.result,
        ItemResult::NeedsReview(BTreeSet::from([ReviewCause::BalanceChangeDiffers]))
    );
    assert_eq!(blocked.assessment.findings, [Finding::BalanceChangeDiffers]);
    assert_eq!(confirm(699_75), Ok(()));
    assert_eq!(confirm(699_75), Err(DecisionProblem::Outdated));

    let restarted = Home::open(home.files, "");
    assert!(matches!(restarted.process()[..], [ItemResult::New(_)]));
}

#[test]
fn a_missing_posting_date_blocks_the_statement_unless_the_owner_decided_otherwise() {
    let blocked = Home::new(without_posting_dates(), "").process();
    let allowed = Home::new(
        without_posting_dates(),
        "missing_posting_dates = \"use_transaction_dates\"",
    )
    .process();

    assert_eq!(
        blocked,
        [ItemResult::NeedsReview(BTreeSet::from([
            ReviewCause::PostingDateMissing
        ]))]
    );
    assert!(matches!(allowed[..], [ItemResult::New(_)]));
}

#[test]
fn a_stateless_workspace_exports_while_it_runs() {
    let home = Home::new(with_months(1), "retention = \"stateless\"");

    home.process();

    assert_eq!(
        home.workspace()
            .export(NewAndCorrected, &BTreeSet::new())
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn too_many_files_are_refused() {
    let files = BankFiles::new(&["home"]);
    for file in 0..MORE_FILES_THAN_ALLOWED {
        files.write("home", &file.to_string(), "");
    }
    let home = Home::open(files, "");

    assert_eq!(
        home.workspace().process().unwrap_err(),
        ProcessingProblem::TooManyFiles
    );
}
