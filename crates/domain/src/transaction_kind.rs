use strum::{EnumIter, EnumString, IntoStaticStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, EnumString, IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum TransactionKind {
    Purchase,
    CashAdvance,
    Interest,
    Fee,
    OtherCharge,
    Payment,
    Refund,
    OtherCredit,
}

impl TransactionKind {
    #[must_use]
    pub fn code(self) -> &'static str {
        self.into()
    }

    #[must_use]
    pub fn increases_debt(self) -> bool {
        match self {
            Self::Purchase | Self::CashAdvance | Self::Interest | Self::Fee | Self::OtherCharge => {
                true
            }
            Self::Payment | Self::Refund | Self::OtherCredit => false,
        }
    }
}
