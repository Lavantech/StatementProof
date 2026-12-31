use schemars::JsonSchema;
use serde::Serialize;
use statementproof_local_processor::{PageMistake, PageToRead, ReadingProgress};

#[derive(Serialize, JsonSchema)]
pub(crate) struct PageList {
    workspace: String,
    accepted: usize,
    unknown_pages: Vec<String>,
    mistakes: Vec<WrittenMistake>,
    pages: Vec<WrittenPage>,
    pages_left: usize,
}

#[derive(Serialize, JsonSchema)]
struct WrittenMistake {
    page: Option<String>,
    transaction: Option<usize>,
    line: Option<usize>,
    mistake: &'static str,
}

#[derive(Serialize, JsonSchema)]
struct WrittenPage {
    page: String,
    lines: Vec<String>,
}

impl PageList {
    pub(crate) fn new(workspace: String, progress: ReadingProgress) -> Self {
        let mistakes = progress.mistakes.into_iter();
        let pages = progress.pages.into_iter();
        Self {
            workspace,
            accepted: progress.accepted,
            unknown_pages: progress.unknown_pages,
            mistakes: mistakes.map(WrittenMistake::from).collect(),
            pages: pages.map(WrittenPage::from).collect(),
            pages_left: progress.pages_left,
        }
    }
}

impl From<PageMistake> for WrittenMistake {
    fn from(mistake: PageMistake) -> Self {
        Self {
            page: mistake.page,
            transaction: mistake.transaction,
            line: mistake.line,
            mistake: mistake.mistake.code(),
        }
    }
}

impl From<PageToRead> for WrittenPage {
    fn from(page: PageToRead) -> Self {
        Self {
            page: page.page,
            lines: page.lines,
        }
    }
}
