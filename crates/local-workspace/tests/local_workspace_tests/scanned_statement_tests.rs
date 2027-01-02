use std::fs;
use std::time::Duration;

use statementproof_application::{ItemResult, ReviewCause};
use statementproof_local_workspace::{Configuration, LocalWorkspace};

use crate::made_up_assistant::read_everything;
use crate::mood::Mood;
use crate::scanned_files::ScannedFiles;
use crate::synthetic_statement::text_of;

fn open(scanned: &ScannedFiles) -> LocalWorkspace {
    let configuration = Configuration::parse(&scanned.settings("")).unwrap();
    LocalWorkspace::open(configuration).unwrap()
}

fn causes(workspace: &LocalWorkspace) -> Vec<ReviewCause> {
    let items = workspace.process().unwrap().items.into_iter();
    let results = items.map(|item| item.assessment.result);
    results
        .flat_map(|result| match result {
            ItemResult::NeedsReview(causes) => causes,
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn a_scan_that_waits_for_its_text_counts_as_a_page_to_read() {
    let scanned = ScannedFiles::recognized_as(&text_of(0));
    let workspace = open(&scanned);
    let hurried = workspace.clone().that_reads_scans_for(Duration::ZERO);

    let progress = hurried.read_pages(Vec::new(), Vec::new()).unwrap();
    assert_eq!((progress.pages.len(), progress.pages_left), (0, 1));
    let review = hurried.review().unwrap();
    let waiting = hurried.pages_waiting(&review).unwrap();
    assert_eq!(waiting.into_values().collect::<Vec<_>>(), [1]);
    assert_eq!(causes(&hurried), [ReviewCause::ScanWaiting]);

    let progress = workspace.read_pages(Vec::new(), Vec::new()).unwrap();
    assert_eq!((progress.pages.len(), progress.pages_left), (1, 0));
    read_everything(Mood::Careful, &workspace);
    assert_eq!(causes(&workspace), [ReviewCause::ScanNotConfirmed]);
}

#[test]
fn a_scan_is_turned_into_text_only_once() {
    let scanned = ScannedFiles::recognized_as(&text_of(0));
    let workspace = open(&scanned);
    read_everything(Mood::Careful, &workspace);

    fs::remove_file(&scanned.tesseract).unwrap();

    assert_eq!(causes(&workspace), [ReviewCause::ScanNotConfirmed]);
}

#[test]
fn a_scan_is_read_as_soon_as_tesseract_is_installed() {
    let scanned = ScannedFiles::recognized_as(&text_of(0));
    let elsewhere = scanned.tesseract.with_extension("elsewhere");
    fs::rename(&scanned.tesseract, &elsewhere).unwrap();
    let workspace = open(&scanned);

    assert_eq!(causes(&workspace), [ReviewCause::ScanNeedsTesseract]);
    let review = workspace.review().unwrap();
    assert!(workspace.pages_waiting(&review).unwrap().is_empty());

    fs::rename(&elsewhere, &scanned.tesseract).unwrap();
    assert_eq!(causes(&workspace), [ReviewCause::PagesNotRead]);
}
