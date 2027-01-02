use std::collections::BTreeSet;
use std::path::Path;

use schemars::JsonSchema;
use serde::Serialize;
use statementproof_application::{
    EarlierExports, ExportProblem, OutboxProblem, RecordedStatement, ReviewCause, ReviewItem,
    StatementExport, StatementReview,
};
use statementproof_local_workspace::shorten_home;

use super::days::days;
use super::statement_gaps::{Gap, gaps_in};
use super::written_form::WrittenForm;
use crate::questions::Form;

#[derive(Serialize, JsonSchema)]
pub(crate) struct ExportList {
    exports: Vec<ExportSummary>,
    saved_in: Option<String>,
    already_exported: Vec<AlreadyExported>,
    waiting: Vec<Waiting>,
    pages_to_read: usize,
    files_not_opened: usize,
    files_not_pdf: usize,
    statement_gaps: Vec<Gap>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    questions: Vec<WrittenForm>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Waiting {
    causes: Vec<&'static str>,
    first_day: Option<String>,
    last_day: Option<String>,
    question: Asked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Asked {
    None,
    Later,
    NotAnswered,
    NotPossible,
    Open,
}

#[derive(Debug, Serialize, JsonSchema)]
struct ExportSummary {
    first_day: String,
    last_day: String,
    format: &'static str,
    transactions: usize,
    replaces_missing_file: bool,
    problem: Option<Problem>,
}

#[derive(Debug, Serialize, JsonSchema)]
struct AlreadyExported {
    format: &'static str,
    folder: Option<String>,
    statements: usize,
    first_day: String,
    last_day: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Problem {
    DetailsForgotten,
    DetailsUnreadable,
    DoesNotFitTheFormat,
    FileFailedItsCheck,
    FileNameTaken,
    OutboxUnavailable,
    NotRecorded,
}

impl ExportList {
    pub(crate) fn new(
        exports: &[StatementExport],
        earlier: Vec<EarlierExports<'_>>,
        waiting: Vec<Waiting>,
        pages_to_read: usize,
        review: &StatementReview,
        recorded: &[RecordedStatement],
        questions: Vec<Form>,
    ) -> Self {
        let mut saved = exports
            .iter()
            .filter_map(|export| export.result.as_ref().ok());
        Self {
            saved_in: saved.next().map(|exported| shown(&exported.file.folder)),
            exports: exports.iter().map(ExportSummary::new).collect(),
            already_exported: earlier.into_iter().map(AlreadyExported::from).collect(),
            waiting,
            pages_to_read,
            files_not_opened: review.refused.len(),
            files_not_pdf: review.other_files,
            statement_gaps: gaps_in(recorded),
            questions: questions.into_iter().map(WrittenForm::from).collect(),
        }
    }
}

impl Waiting {
    pub(crate) fn new(item: &ReviewItem, causes: &BTreeSet<ReviewCause>, question: Asked) -> Self {
        let (first_day, last_day) = printed_days(item).unzip();
        Self {
            causes: causes.iter().map(|cause| cause.code()).collect(),
            first_day,
            last_day,
            question,
        }
    }
}

impl ExportSummary {
    fn new(export: &StatementExport) -> Self {
        let (first_day, last_day) = days(&export.key);
        let exported = export.result.as_ref();
        let problem = exported.err().map(|problem| (*problem).into());
        Self {
            first_day,
            last_day,
            format: export.format.code(),
            transactions: exported.map_or(0, |exported| exported.transactions),
            replaces_missing_file: exported.is_ok_and(|exported| exported.replaces_missing_file),
            problem,
        }
    }
}

impl From<EarlierExports<'_>> for AlreadyExported {
    fn from(earlier: EarlierExports<'_>) -> Self {
        Self {
            format: earlier.format.code(),
            folder: earlier.folder.map(shown),
            statements: earlier.statements,
            first_day: earlier.first_day.to_string(),
            last_day: earlier.last_day.to_string(),
        }
    }
}

impl From<ExportProblem> for Problem {
    fn from(problem: ExportProblem) -> Self {
        match problem {
            ExportProblem::DetailsForgotten => Self::DetailsForgotten,
            ExportProblem::DetailsUnreadable => Self::DetailsUnreadable,
            ExportProblem::DoesNotFitTheFormat => Self::DoesNotFitTheFormat,
            ExportProblem::FileUnreadable | ExportProblem::FileDiffers => Self::FileFailedItsCheck,
            ExportProblem::NotPublished(OutboxProblem::NameTaken) => Self::FileNameTaken,
            ExportProblem::NotPublished(OutboxProblem::Unwritable) => Self::OutboxUnavailable,
            ExportProblem::NotRecorded => Self::NotRecorded,
        }
    }
}

fn shown(folder: &Path) -> String {
    shorten_home(folder).display().to_string()
}

fn printed_days(item: &ReviewItem) -> Option<(String, String)> {
    let printed = item.pdf.evidence.as_ref().ok();
    let printed = printed.and_then(|evidence| evidence.period.found());
    let period = printed.or(item.next_decision.statement.period.as_ref())?;
    Some((period.first().to_string(), period.last().to_string()))
}
