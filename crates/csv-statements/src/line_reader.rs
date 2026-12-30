use std::str::from_utf8;

use csv::StringRecord;
use csv_core::{ReadRecordResult, Reader, ReaderBuilder};
use statementproof_application::RowProblem;

const DELIMITERS: [u8; 3] = *b",;\t";
const MAX_COLUMNS: usize = 200;

pub(crate) struct LineReader {
    pub(crate) delimiter: u8,
    parser: Reader,
    text: Vec<u8>,
    ends: [usize; MAX_COLUMNS],
}

impl LineReader {
    pub(crate) fn for_every_delimiter() -> [Self; DELIMITERS.len()] {
        DELIMITERS.map(Self::new)
    }

    pub(crate) fn new(delimiter: u8) -> Self {
        Self {
            delimiter,
            parser: ReaderBuilder::new().delimiter(delimiter).build(),
            text: Vec::new(),
            ends: [0; MAX_COLUMNS],
        }
    }

    pub(crate) fn only_record(&mut self, line: &[u8]) -> Option<StringRecord> {
        self.parser.reset();
        self.text.resize(line.len(), 0);
        let (result, read, _, ended) =
            self.parser
                .read_record(line, &mut self.text, &mut self.ends);
        let (result, last) = match result {
            ReadRecordResult::InputEmpty => {
                let open = self.ends.get_mut(ended..)?;
                let (result, _, _, last) = self.parser.read_record(&[], &mut [], open);
                (result, last)
            }
            finished => (finished, 0),
        };
        let nothing_follows = line.get(read..)?.iter().all(|byte| *byte == b'\r');
        if !matches!(result, ReadRecordResult::Record) || !nothing_follows {
            return None;
        }
        self.record(ended.checked_add(last)?)
    }

    pub(crate) fn row(&mut self, line: &[u8], columns: usize) -> Result<StringRecord, RowProblem> {
        let row = self.only_record(line).ok_or(RowProblem::UnreadableText)?;
        if row.len() < columns || row.iter().skip(columns).any(|cell| !cell.is_empty()) {
            return Err(RowProblem::WrongColumnCount);
        }
        Ok(row)
    }

    fn record(&self, columns: usize) -> Option<StringRecord> {
        let ends = self.ends.get(..columns)?;
        let mut record = StringRecord::with_capacity(self.text.len(), columns);
        let mut start = 0;
        for end in ends {
            record.push_field(from_utf8(self.text.get(start..*end)?).ok()?);
            start = *end;
        }
        Some(record)
    }
}
