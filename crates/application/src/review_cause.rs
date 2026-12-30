use strum::{EnumIter, EnumString, IntoStaticStr};

use crate::{AiProblem, EvidenceProblem, HistoryConflict};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatementFact {
    Account,
    Period,
    OpeningBalance,
    ClosingBalance,
    BalanceDate,
    Currency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finding {
    NotFound(StatementFact),
    Conflicting(StatementFact),
    RowUnread { row: usize },
    RowNotOnPdf { row: usize },
    EntryNotRead { page: usize, line: usize },
    BalanceDateOutsidePeriod,
    BalanceChangeDiffers,
    PostingDateMissing { row: usize },
    DirectionUnproven { row: usize },
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumIter, EnumString, IntoStaticStr,
)]
#[strum(serialize_all = "snake_case")]
pub enum ReviewCause {
    PdfUnreadable,
    PdfNeedsPassword,
    PdfWithoutText,
    PdfTooLarge,
    PdfNotAStatement,
    PdfChanged,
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
    BalanceChangeDiffers,
    DirectionUnproven,
    PostingDateMissing,
    BankIdsRepeat,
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

impl From<Finding> for ReviewCause {
    fn from(finding: Finding) -> Self {
        match finding {
            Finding::NotFound(fact) => not_found(fact),
            Finding::Conflicting(fact) => conflicting(fact),
            Finding::RowUnread { .. } => Self::AiRowUnread,
            Finding::RowNotOnPdf { .. } => Self::AiRowNotOnPdf,
            Finding::EntryNotRead { .. } => Self::PdfEntryNotReadByAi,
            Finding::BalanceDateOutsidePeriod => Self::BalanceDateOutsidePeriod,
            Finding::BalanceChangeDiffers => Self::BalanceChangeDiffers,
            Finding::PostingDateMissing { .. } => Self::PostingDateMissing,
            Finding::DirectionUnproven { .. } => Self::DirectionUnproven,
        }
    }
}

impl From<EvidenceProblem> for ReviewCause {
    fn from(problem: EvidenceProblem) -> Self {
        match problem {
            EvidenceProblem::Damaged | EvidenceProblem::TextLeftOut => Self::PdfUnreadable,
            EvidenceProblem::PasswordProtected => Self::PdfNeedsPassword,
            EvidenceProblem::NoReadableText => Self::PdfWithoutText,
            EvidenceProblem::NotACreditCardStatement => Self::PdfNotAStatement,
            EvidenceProblem::TooLarge
            | EvidenceProblem::TooManyPages
            | EvidenceProblem::TooMuchText
            | EvidenceProblem::TookTooLong => Self::PdfTooLarge,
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
