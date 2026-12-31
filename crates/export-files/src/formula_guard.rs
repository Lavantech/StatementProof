const GUARD: char = '\'';
const MAY_START_A_CELL: [char; 4] = [';', '\t', '\n', '\r'];
const STARTS_A_FORMULA: [char; 8] = ['=', '+', '-', '@', '＝', '＋', '－', '＠'];

pub(crate) fn guard(text: &str) -> String {
    let mut guarded = String::with_capacity(text.len());
    for part in text.split_inclusive(MAY_START_A_CELL) {
        if could_run(part) {
            guarded.push(GUARD);
        }
        guarded.push_str(part);
    }
    guarded
}

pub(crate) fn without_guard(text: &str) -> String {
    text.split_inclusive(MAY_START_A_CELL)
        .map(|part| match part.strip_prefix(GUARD) {
            Some(original) if could_run(original) => original,
            _ => part,
        })
        .collect()
}

fn could_run(part: &str) -> bool {
    part.trim_start_matches(|character: char| character == GUARD || character.is_whitespace())
        .starts_with(STARTS_A_FORMULA)
}
