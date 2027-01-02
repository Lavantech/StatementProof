use std::fmt::Write;
use std::iter::successors;

const HEADER: &str = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\t\
    left\ttop\twidth\theight\tconf\ttext\n";
const BETWEEN_COLUMNS: char = '|';
const LINE_HEIGHT: u16 = 36;
const LETTER_WIDTH: u16 = 18;
const COLUMN_WIDTH: u16 = 420;

#[must_use]
pub fn as_recognized_by_tesseract(text: &str) -> String {
    let tops = successors(Some(100_u16), |top| top.checked_add(60));
    let mut rows = HEADER.to_owned();
    for (line, top) in text.lines().zip(tops) {
        write_row(&mut rows, 4, (100, top, 1_500), "");
        let starts = successors(Some(100_u16), |left| left.checked_add(COLUMN_WIDTH));
        for (column, start) in line.split(BETWEEN_COLUMNS).zip(starts) {
            let mut left = start;
            for word in column.split_whitespace() {
                let letters = u16::try_from(word.chars().count()).unwrap_or(u16::MAX);
                let width = letters.saturating_mul(LETTER_WIDTH);
                write_row(&mut rows, 5, (left, top, width), word);
                left = left.saturating_add(width).saturating_add(LETTER_WIDTH);
            }
        }
    }
    rows
}

fn write_row(rows: &mut String, level: u8, (left, top, width): (u16, u16, u16), text: &str) {
    writeln!(
        rows,
        "{level}\t1\t1\t1\t1\t1\t{left}\t{top}\t{width}\t{LINE_HEIGHT}\t96.5\t{text}"
    )
    .ok();
}
