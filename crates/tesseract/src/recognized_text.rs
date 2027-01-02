use csv::ReaderBuilder;
use serde::Deserialize;
use statementproof_pdf_statements::{RecognizedLine, RecognizedWord};

const LINE: u8 = 4;
const WORD: u8 = 5;

#[derive(Deserialize)]
struct Row {
    level: u8,
    left: u16,
    top: u16,
    width: u16,
    height: u16,
    text: String,
}

pub(crate) fn read_lines(output: &str) -> Result<Vec<RecognizedLine>, csv::Error> {
    let mut rows = ReaderBuilder::new()
        .delimiter(b'\t')
        .quoting(false)
        .from_reader(output.as_bytes());
    let mut lines: Vec<RecognizedLine> = Vec::new();
    for row in rows.deserialize() {
        let row: Row = row?;
        match row.level {
            LINE => lines.push(RecognizedLine {
                bottom: row.top.saturating_add(row.height),
                height: row.height,
                words: Vec::new(),
            }),
            WORD if !row.text.trim().is_empty() => {
                if let Some(line) = lines.last_mut() {
                    line.words.push(RecognizedWord {
                        text: row.text,
                        left: row.left,
                        right: row.left.saturating_add(row.width),
                    });
                }
            }
            _ => {}
        }
    }
    Ok(lines)
}
