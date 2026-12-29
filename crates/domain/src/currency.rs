use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Currency {
    Cad,
    Usd,
    Aud,
}

impl Currency {
    pub fn from_code(code: &str) -> Result<Self, UnsupportedCurrency> {
        match code {
            "CAD" => Ok(Self::Cad),
            "USD" => Ok(Self::Usd),
            "AUD" => Ok(Self::Aud),
            _ => Err(UnsupportedCurrency),
        }
    }

    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Cad => "CAD",
            Self::Usd => "USD",
            Self::Aud => "AUD",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnsupportedCurrency;

impl fmt::Display for UnsupportedCurrency {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("unsupported currency code")
    }
}

impl Error for UnsupportedCurrency {}
