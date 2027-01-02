use strum::{EnumIter, IntoStaticStr};

use crate::{EvidenceProblem, HistoryConflict};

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
    ScanNotConfirmed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumIter, IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum ReviewCause {
    PdfUnreadable,
    PdfNeedsPassword,
    PdfWithoutText,
    ScanNeedsTesseract,
    ScanWaiting,
    ScanUnclear,
    PdfTooLarge,
    PdfNotAStatement,
    PagesNotRead,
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
    ScanNotConfirmed,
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
            Finding::ScanNotConfirmed => Self::ScanNotConfirmed,
        }
    }
}

impl From<EvidenceProblem> for ReviewCause {
    fn from(problem: EvidenceProblem) -> Self {
        match problem {
            EvidenceProblem::Damaged | EvidenceProblem::TextLeftOut => Self::PdfUnreadable,
            EvidenceProblem::PasswordProtected => Self::PdfNeedsPassword,
            EvidenceProblem::NoReadableText => Self::PdfWithoutText,
            EvidenceProblem::TextRecognitionMissing => Self::ScanNeedsTesseract,
            EvidenceProblem::ScanWaiting => Self::ScanWaiting,
            EvidenceProblem::ScanUnclear => Self::ScanUnclear,
            EvidenceProblem::NotACreditCardStatement => Self::PdfNotAStatement,
            EvidenceProblem::TooLarge
            | EvidenceProblem::TooManyPages
            | EvidenceProblem::TooMuchText
            | EvidenceProblem::TookTooLong => Self::PdfTooLarge,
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
