use serde::Deserialize;
use strum::{EnumString, IntoStaticStr};

use crate::{ExportedContents, VerifiedExport};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, EnumString, IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum ExportFormat {
    Ofx,
    Csv,
    Xlsx,
}

pub trait ExportFiles: Sync {
    fn write(&self, format: ExportFormat, export: &VerifiedExport<'_>) -> Option<Vec<u8>>;

    fn read(&self, format: ExportFormat, file: &[u8]) -> Option<ExportedContents>;
}

impl ExportFormat {
    #[must_use]
    pub fn code(self) -> &'static str {
        self.into()
    }
}
