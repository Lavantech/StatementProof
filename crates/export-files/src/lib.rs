mod amount;
mod columns;
mod csv_reader;
mod csv_writer;
mod foreign_note;
mod formula_guard;
mod memo;
mod ofx_reader;
mod ofx_writer;
mod original_currency;
mod type_names;
mod xlsx_reader;
mod xlsx_writer;

use statementproof_application::{ExportFiles, ExportFormat, ExportedContents, VerifiedExport};

use csv_reader::read_csv;
use csv_writer::write_csv;
use ofx_reader::read_ofx;
use ofx_writer::write_ofx;
use xlsx_reader::read_xlsx;
use xlsx_writer::write_xlsx;

pub struct OfxCsvXlsx;

impl ExportFiles for OfxCsvXlsx {
    fn write(&self, format: ExportFormat, export: &VerifiedExport<'_>) -> Option<Vec<u8>> {
        match format {
            ExportFormat::Ofx => Some(write_ofx(export)),
            ExportFormat::Csv => write_csv(export),
            ExportFormat::Xlsx => write_xlsx(export).ok(),
        }
    }

    fn read(&self, format: ExportFormat, file: &[u8]) -> Option<ExportedContents> {
        match format {
            ExportFormat::Ofx => read_ofx(file).map(ExportedContents::Statement),
            ExportFormat::Csv => read_csv(file).map(ExportedContents::Rows),
            ExportFormat::Xlsx => read_xlsx(file).map(ExportedContents::Rows),
        }
    }
}
