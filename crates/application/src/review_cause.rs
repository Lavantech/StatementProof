use statementproof_domain::ReviewReason;
use strum::{EnumIter, EnumString, IntoStaticStr};

use crate::{AiProblem, ExportBlocker, Finding, HistoryConflict, StatementFact};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumIter, EnumString, IntoStaticStr,
)]
#[strum(serialize_all = "snake_case")]
pub enum ReviewCause {
    SourceMissing,
    SourceFormatUnsupported,
    SourcesAmbiguous,
    SourceUnreadable,
    ColumnsUnknown,
    CsvPossiblyNotRead,
    SourcesChanged,
    PdfMissing,
    AiNeeded,
    AiReadingUnfinished,
    AiUnavailable,
    AiRefused,
    AiDeclined,
    AiAnswerUnusable,
    AiRowUnread,
    AiRowNotOnPdf,
    PdfEntryNotReadByAi,
    AccountNotFound,
    AccountConflicting,
    PeriodNotFound,
    PeriodConflicting,
    OpeningBalanceNotFound,
    OpeningBalanceConflicting,
    ClosingBalanceNotFound,
    ClosingBalanceConflicting,
    BalanceDateNotFound,
    BalanceDateConflicting,
    BalanceDateOutsidePeriod,
    CurrencyNotFound,
    CurrencyConflicting,
    CurrencyDiffers,
    CsvRowUnread,
    CsvRowNotOnPdf,
    NoRowInPeriod,
    PdfEntryNotInCsv,
    BalanceChangeDiffers,
    DirectionUnproven,
    PostingDateMissing,
    BankIdsRepeat,
    RecordedForAnotherAccount,
    OverlapsAnotherStatement,
    DiffersFromRecorded,
    DetailsForgotten,
}

impl ReviewCause {
    #[must_use]
    pub fn code(self) -> &'static str {
        self.into()
    }

    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        code.parse().ok()
    }

    #[must_use]
    pub fn waits_for_ai(self) -> bool {
        matches!(
            self,
            Self::AiReadingUnfinished
                | Self::AiUnavailable
                | Self::AiRefused
                | Self::AiDeclined
                | Self::AiAnswerUnusable
        )
    }
}

impl From<ReviewReason> for ReviewCause {
    fn from(reason: ReviewReason) -> Self {
        match reason {
            ReviewReason::MissingSource => Self::SourceMissing,
            ReviewReason::UnsupportedFormat => Self::SourceFormatUnsupported,
            ReviewReason::AmbiguousSources => Self::SourcesAmbiguous,
            ReviewReason::UnreadableSource => Self::SourceUnreadable,
            ReviewReason::PossibleCsvNotRead => Self::CsvPossiblyNotRead,
        }
    }
}

impl From<ExportBlocker> for ReviewCause {
    fn from(blocker: ExportBlocker) -> Self {
        match blocker {
            ExportBlocker::Disagreement(finding) => finding.into(),
            ExportBlocker::CurrencyNotStated => Self::CurrencyNotFound,
            ExportBlocker::PostingDateMissing { .. } => Self::PostingDateMissing,
        }
    }
}

impl From<Finding> for ReviewCause {
    fn from(finding: Finding) -> Self {
        match finding {
            Finding::NotFound(fact) => not_found(fact),
            Finding::Conflicting(fact) => conflicting(fact),
            Finding::UnreadRow { .. } => Self::CsvRowUnread,
            Finding::RowNotOnStatement { .. } => Self::CsvRowNotOnPdf,
            Finding::EntryNotInRows { .. } => Self::PdfEntryNotInCsv,
            Finding::CurrencyDiffers { .. } => Self::CurrencyDiffers,
            Finding::BalanceDateOutsidePeriod => Self::BalanceDateOutsidePeriod,
            Finding::BalanceChangeDiffers => Self::BalanceChangeDiffers,
            Finding::NoRowInPeriod => Self::NoRowInPeriod,
        }
    }
}

impl From<AiProblem> for ReviewCause {
    fn from(problem: AiProblem) -> Self {
        match problem {
            AiProblem::Unavailable => Self::AiUnavailable,
            AiProblem::Refused => Self::AiRefused,
            AiProblem::Declined => Self::AiDeclined,
            AiProblem::AnswerUnusable => Self::AiAnswerUnusable,
        }
    }
}

impl From<HistoryConflict> for ReviewCause {
    fn from(conflict: HistoryConflict) -> Self {
        match conflict {
            HistoryConflict::OverlapsAnotherStatement => Self::OverlapsAnotherStatement,
            HistoryConflict::DiffersFromRecorded => Self::DiffersFromRecorded,
            HistoryConflict::DetailsForgotten => Self::DetailsForgotten,
        }
    }
}

fn not_found(fact: StatementFact) -> ReviewCause {
    match fact {
        StatementFact::Account => ReviewCause::AccountNotFound,
        StatementFact::Period => ReviewCause::PeriodNotFound,
        StatementFact::OpeningBalance => ReviewCause::OpeningBalanceNotFound,
        StatementFact::ClosingBalance => ReviewCause::ClosingBalanceNotFound,
        StatementFact::BalanceDate => ReviewCause::BalanceDateNotFound,
        StatementFact::Currency => ReviewCause::CurrencyNotFound,
    }
}

fn conflicting(fact: StatementFact) -> ReviewCause {
    match fact {
        StatementFact::Account => ReviewCause::AccountConflicting,
        StatementFact::Period => ReviewCause::PeriodConflicting,
        StatementFact::OpeningBalance => ReviewCause::OpeningBalanceConflicting,
        StatementFact::ClosingBalance => ReviewCause::ClosingBalanceConflicting,
        StatementFact::BalanceDate => ReviewCause::BalanceDateConflicting,
        StatementFact::Currency => ReviewCause::CurrencyConflicting,
    }
}
