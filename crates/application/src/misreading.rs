use statementproof_domain::Fingerprint;
use strum::{EnumIter, IntoStaticStr};

use crate::{
    AssessmentRules, Finding, ProposedPages, ProposedRow, RowProblem, StatementIntake,
    StatementRecords, StoreProblem, assess_pdf,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Misreading {
    pub misread: Misread,
    pub mistake: Mistake,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Misread {
    Transaction { page: usize, position: usize },
    Line { page: usize, line: usize },
    Statement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum Mistake {
    LinesNotOnPage,
    LinesUsedTwice,
    DateNotPrinted,
    DescriptionNotPrinted,
    DescriptionCutShort,
    AmountNotPrinted,
    CategoryNotPrinted,
    ForeignDetailsNotPrinted,
    ForeignDetailsLeftOut,
    SignLeftOut,
    TransactionLeftOut,
    DateUnclear,
    AmountUnclear,
    ForeignDetailsUnclear,
    SignContradictsType,
    PostedBeforeMade,
    NotATransaction,
    DoesNotAddUp,
}

impl Mistake {
    #[must_use]
    pub fn code(self) -> &'static str {
        self.into()
    }

    #[must_use]
    pub fn may_remain(self) -> bool {
        matches!(
            self,
            Self::ForeignDetailsLeftOut | Self::DescriptionCutShort
        )
    }
}

pub fn find_misreadings(
    pdf: &Fingerprint,
    intake: &StatementIntake,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<Vec<Misreading>, StoreProblem> {
    let Some(statement) = intake.statement(pdf) else {
        return Ok(Vec::new());
    };
    let assessment = assess_pdf(statement, &records.decisions()?, rules, records)?;
    let proposals = records.proposals(pdf)?;
    Ok(assessment
        .findings
        .into_iter()
        .filter_map(|finding| misreading_behind(finding, &proposals, &assessment.proposed))
        .collect())
}

impl From<RowProblem> for Mistake {
    fn from(problem: RowProblem) -> Self {
        match problem {
            RowProblem::InvalidTransactionDate | RowProblem::InvalidPostingDate => {
                Self::DateUnclear
            }
            RowProblem::InvalidAmount => Self::AmountUnclear,
            RowProblem::InvalidForeignDetails => Self::ForeignDetailsUnclear,
            RowProblem::SignContradictsDirection => Self::SignContradictsType,
            RowProblem::PostedBeforeTransacted => Self::PostedBeforeMade,
        }
    }
}

fn misreading_behind(
    finding: Finding,
    proposals: &ProposedPages,
    rows: &[ProposedRow],
) -> Option<Misreading> {
    let (misread, mistake) = match finding {
        Finding::RowUnread { row } => {
            let problem = rows.get(row.checked_sub(1)?)?.outcome.as_ref().err()?;
            (place_of_row(row, proposals)?, Mistake::from(*problem))
        }
        Finding::RowNotOnPdf { row } => (place_of_row(row, proposals)?, Mistake::NotATransaction),
        Finding::EntryNotRead { page, line } => {
            (Misread::Line { page, line }, Mistake::TransactionLeftOut)
        }
        Finding::BalanceChangeDiffers => (Misread::Statement, Mistake::DoesNotAddUp),
        Finding::NotFound(_)
        | Finding::Conflicting(_)
        | Finding::BalanceDateOutsidePeriod
        | Finding::PostingDateMissing { .. }
        | Finding::DirectionUnproven { .. }
        | Finding::ScanNotConfirmed => return None,
    };
    Some(Misreading { misread, mistake })
}

fn place_of_row(row: usize, proposals: &ProposedPages) -> Option<Misread> {
    let mut transactions = proposals.iter().flat_map(|(page, proposals)| {
        (1..=proposals.len()).map(|position| Misread::Transaction {
            page: *page,
            position,
        })
    });
    transactions.nth(row.checked_sub(1)?)
}
