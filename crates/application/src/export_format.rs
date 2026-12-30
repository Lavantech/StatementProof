use strum::{EnumString, IntoStaticStr};

use crate::{ExportedContents, VerifiedExport};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, EnumString, IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum ExportFormat {
    Ofx,
    Csv,
    Xlsx,
}

pub trait ExportWriter {
    fn write(&self, export: &VerifiedExport<'_>) -> Result<Vec<u8>, UnwritableExport>;
}

pub trait ExportReader {
    fn read(&self, file: &[u8]) -> Result<ExportedContents, UnreadableExport>;
}

#[derive(Clone, Copy)]
pub struct FormatTools<'a> {
    pub format: ExportFormat,
    pub writer: &'a dyn ExportWriter,
    pub reader: &'a dyn ExportReader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnwritableExport;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnreadableExport;

impl ExportFormat {
    #[must_use]
    pub fn code(self) -> &'static str {
        self.into()
    }
}
