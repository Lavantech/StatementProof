use std::collections::BTreeMap;

use crate::layout::{Line, Page, Segment};

const WORDS_IN_COLUMN_HEADINGS: [&str; 4] = ["date", "description", "details", "amount"];
const FEWEST_CHARACTERS: usize = 6;

struct Column<'a> {
    heading: &'a Segment,
    left_neighbour: Option<&'a Segment>,
    right_neighbour: Option<&'a Segment>,
}

pub(crate) fn find_transaction_ids(pages: &[Page]) -> BTreeMap<(usize, usize), String> {
    pages.iter().flat_map(ids_on).collect()
}

fn ids_on(page: &Page) -> Vec<((usize, usize), String)> {
    let blocks: Vec<&[Line]> = page
        .lines
        .chunk_by(|upper, lower| is_a_heading(upper) == is_a_heading(lower))
        .collect();
    let tables = blocks.iter().zip(blocks.iter().skip(1));
    tables
        .filter_map(|(headings, rows)| Some((headings.iter().find_map(Column::of_ids)?, *rows)))
        .flat_map(|(column, rows)| rows.iter().filter_map(move |row| column.id_on(row)))
        .map(|(line, id)| ((page.number, line), id))
        .collect()
}

fn is_a_heading(line: &Line) -> bool {
    let names_a_column = || {
        line.words().into_iter().any(|word| {
            WORDS_IN_COLUMN_HEADINGS
                .iter()
                .any(|known| word.eq_ignore_ascii_case(known))
        })
    };
    has_only_titles(line) && (names_a_column() || Column::of_ids(line).is_some())
}

fn has_only_titles(line: &Line) -> bool {
    let has_a_digit = |segment: &Segment| segment.text.contains(|c: char| c.is_ascii_digit());
    line.segments.len() > 1 && !line.segments.iter().any(has_a_digit)
}

impl<'a> Column<'a> {
    fn of_ids(headings: &'a Line) -> Option<Self> {
        if !has_only_titles(headings) {
            return None;
        }
        let segments = &headings.segments;
        let position = segments
            .iter()
            .position(|segment| names_an_id(&segment.text))?;
        let (before, after) = segments.split_at_checked(position)?;
        Some(Self {
            heading: after.first()?,
            left_neighbour: before.last(),
            right_neighbour: after.get(1),
        })
    }

    fn id_on(&self, row: &Line) -> Option<(usize, String)> {
        let mut below = row
            .segments
            .iter()
            .filter(|segment| segment.overlaps(self.heading));
        let segment = below.next().filter(|_| below.next().is_none())?;
        let reaches_a_neighbour = [self.left_neighbour, self.right_neighbour]
            .into_iter()
            .flatten()
            .any(|neighbour| segment.overlaps(neighbour));
        (!reaches_a_neighbour && is_an_id(&segment.text))
            .then(|| (row.number, segment.text.clone()))
    }
}

fn names_an_id(heading: &str) -> bool {
    let heading = heading
        .to_lowercase()
        .replace(['.', ':', '*'], " ")
        .replace('#', " # ");
    let words: Vec<&str> = heading.split_whitespace().collect();
    matches!(
        words.as_slice(),
        ["reference" | "ref"]
            | [
                "reference" | "ref" | "transaction" | "trans",
                "number" | "no" | "id" | "#"
            ]
            | ["transaction" | "trans", "reference" | "ref"]
            | [
                "transaction" | "trans",
                "reference" | "ref",
                "number" | "no" | "id" | "#"
            ]
    )
}

fn is_an_id(text: &str) -> bool {
    let is_a_number = |word: &str| word.bytes().all(|byte| byte.is_ascii_digit());
    let is_one_word = !text.contains(' ');
    let is_a_code = is_one_word
        && text.contains(|c: char| c.is_ascii_digit())
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let length = text.chars().filter(char::is_ascii_alphanumeric).count();
    length >= FEWEST_CHARACTERS && (is_a_code || text.split(' ').all(is_a_number))
}
