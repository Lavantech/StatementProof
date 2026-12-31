use statementproof_local_workspace::{LocalWorkspace, PageReading, PageToRead, ReadingProgress};

use crate::mood::Mood;

const MOST_PAGES: usize = 1_000;

pub(crate) fn answer(mood: Mood, pages: &[PageToRead]) -> Vec<PageReading> {
    let answers = pages.iter().map(|page| PageReading {
        page: page.page.clone(),
        transactions: mood.read(&page.lines),
    });
    answers.collect()
}

pub(crate) fn read_on(
    mood: Mood,
    workspace: &LocalWorkspace,
    progress: &ReadingProgress,
) -> ReadingProgress {
    let answers = answer(mood, &progress.pages);
    workspace.read_pages(answers, Vec::new()).unwrap()
}

pub(crate) fn read_everything(mood: Mood, workspace: &LocalWorkspace) -> usize {
    let mut progress = workspace.read_pages(Vec::new(), Vec::new()).unwrap();
    let mut answers = 0;
    while !progress.pages.is_empty() {
        assert!(answers < MOST_PAGES, "the pages never end");
        answers += progress.pages.len();
        progress = read_on(mood, workspace, &progress);
    }
    answers
}
