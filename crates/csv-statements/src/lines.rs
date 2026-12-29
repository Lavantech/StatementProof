use csv::{ReaderBuilder, StringRecord};
use statementproof_application::RowProblem;

pub(crate) const DELIMITERS: [u8; 3] = *b",;\t";
const MAX_COLUMNS: usize = 200;

pub(crate) fn numbered_lines(document: &[u8]) -> impl Iterator<Item = (u64, &[u8])> {
    (1..).zip(document.split(|byte| *byte == b'\n'))
}

pub(crate) fn filled_lines(document: &[u8]) -> impl Iterator<Item = (u64, &[u8])> {
    numbered_lines(document).filter(|(_, text)| !matches!(*text, b"" | b"\r"))
}

pub(crate) fn only_record(line: &[u8], delimiter: u8) -> Option<StringRecord> {
    if line
        .split(|byte| *byte == delimiter)
        .nth(MAX_COLUMNS)
        .is_some()
    {
        return None;
    }
    let mut records = ReaderBuilder::new()
        .has_headers(false)
        .delimiter(delimiter)
        .from_reader(line)
        .into_records();
    let record = records.next()?.ok()?;
    records.next().is_none().then_some(record)
}

pub(crate) fn read_row(
    line: &[u8],
    delimiter: u8,
    columns: usize,
) -> Result<StringRecord, RowProblem> {
    let row = only_record(line, delimiter).ok_or(RowProblem::UnreadableText)?;
    if row.len() < columns || row.iter().skip(columns).any(|cell| !cell.is_empty()) {
        return Err(RowProblem::WrongColumnCount);
    }
    Ok(row)
}
