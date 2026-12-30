use statementproof_application::{ExportFormat, FormatTools};
use statementproof_csv_xlsx_export::{CsvReader, CsvWriter, XlsxReader, XlsxWriter};
use statementproof_ofx_export::{OfxReader, OfxWriter};

pub(crate) fn tools_for(format: ExportFormat) -> FormatTools<'static> {
    match format {
        ExportFormat::Ofx => FormatTools {
            format,
            writer: &OfxWriter,
            reader: &OfxReader,
        },
        ExportFormat::Csv => FormatTools {
            format,
            writer: &CsvWriter,
            reader: &CsvReader,
        },
        ExportFormat::Xlsx => FormatTools {
            format,
            writer: &XlsxWriter,
            reader: &XlsxReader,
        },
    }
}
