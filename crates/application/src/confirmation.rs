use crate::ReviewCause;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confirmation {
    Direction,
    NoBankIds,
    AnotherAccount,
}

impl Confirmation {
    pub const ALL: [Self; 3] = [Self::Direction, Self::NoBankIds, Self::AnotherAccount];

    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Direction => "direction",
            Self::NoBankIds => "no_bank_ids",
            Self::AnotherAccount => "another_account",
        }
    }

    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|confirmation| confirmation.code() == code)
    }

    #[must_use]
    pub fn resolves(self) -> ReviewCause {
        match self {
            Self::Direction => ReviewCause::DirectionUnproven,
            Self::NoBankIds => ReviewCause::BankIdsRepeat,
            Self::AnotherAccount => ReviewCause::RecordedForAnotherAccount,
        }
    }
}
