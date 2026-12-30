use std::fmt;
use std::sync::Arc;

use statementproof_application::{AssessmentRules, MissingPostingDates};
use statementproof_pdf_statements::PdfStatementReader;

use crate::{AiSettings, AiSetupProblem, ModelReaders};

#[derive(Clone, Default)]
pub(crate) struct WorkspaceAi {
    readers: Option<Arc<ModelReaders>>,
}

impl WorkspaceAi {
    pub(crate) fn open(settings: &AiSettings) -> Result<Self, AiSetupProblem> {
        let readers = ModelReaders::open(settings)?;
        Ok(Self {
            readers: Some(Arc::new(readers)),
        })
    }

    pub(crate) fn is_chosen(&self) -> bool {
        self.readers.is_some()
    }

    pub(crate) fn rules(&self, missing_posting_dates: MissingPostingDates) -> AssessmentRules<'_> {
        AssessmentRules {
            missing_posting_dates,
            proposals: &PdfStatementReader,
            ai: self.readers.as_deref().map(ModelReaders::as_readers),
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
