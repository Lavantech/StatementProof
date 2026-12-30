use std::fmt;
use std::sync::Arc;

use statementproof_ai_reading::PageReader;
use statementproof_application::{AssessmentRules, MissingPostingDates, TransactionProposer};
use statementproof_pdf_statements::PdfStatementReader;

use crate::{AiSetupProblem, ModelSettings, open_page_reader};

#[derive(Clone, Default)]
pub(crate) struct WorkspaceAi {
    pages: Option<Arc<PageReader>>,
}

impl WorkspaceAi {
    pub(crate) fn open(settings: &ModelSettings) -> Result<Self, AiSetupProblem> {
        Ok(Self {
            pages: Some(Arc::new(open_page_reader(settings)?)),
        })
    }

    pub(crate) fn is_chosen(&self) -> bool {
        self.pages.is_some()
    }

    pub(crate) fn rules(&self, missing_posting_dates: MissingPostingDates) -> AssessmentRules<'_> {
        AssessmentRules {
            missing_posting_dates,
            proposals: &PdfStatementReader,
            ai: self
                .pages
                .as_deref()
                .map(|pages| -> &dyn TransactionProposer { pages }),
        }
    }
}

impl fmt::Debug for WorkspaceAi {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WorkspaceAi")
            .field("is_chosen", &self.is_chosen())
            .finish()
    }
}
