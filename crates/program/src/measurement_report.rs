use std::collections::BTreeMap;

use statementproof_application::ReviewCause;
use statementproof_made_up_statements::{Measurement, Score, Verdict};

pub(crate) fn heading(time: u8, times: u8) -> String {
    let title = format!("Reading {time} of {times}");
    format!(
        "{title:<26}{:>6}{:>7}{:>6}{:>12}{:>9}{:>7}{:>7}{:>9}  Result",
        "Found", "Missed", "Added", "Wrong dates", "amounts", "types", "texts", "foreign"
    )
}

pub(crate) fn row(name: &str, measurement: &Measurement) -> String {
    columns(name, &measurement.score, &describe(&measurement.verdict))
}

pub(crate) fn row_of_many(measurements: &[Measurement]) -> String {
    let mut score = Score::default();
    let mut results: BTreeMap<String, usize> = BTreeMap::new();
    for measurement in measurements {
        score.add(&measurement.score);
        let count = results.entry(describe(&measurement.verdict)).or_default();
        *count = count.saturating_add(1);
    }
    let results: Vec<String> = results
        .into_iter()
        .map(|(result, count)| format!("{count} {result}"))
        .collect();
    let name = format!("{} varied statements", measurements.len());
    columns(&name, &score, &results.join("; "))
}

fn columns(name: &str, score: &Score, result: &str) -> String {
    let Score {
        found,
        missed,
        added,
        wrong_dates,
        wrong_amounts,
        wrong_types,
        wrong_descriptions,
        wrong_foreign_details,
    } = score;
    format!(
        "{name:<26}{found:>6}{missed:>7}{added:>6}{wrong_dates:>12}{wrong_amounts:>9}\
        {wrong_types:>7}{wrong_descriptions:>7}{wrong_foreign_details:>9}  {result}"
    )
}

pub(crate) fn conclusion(right: usize, all: usize) -> String {
    if right == all {
        "Good enough: the model read every statement right each time.".to_owned()
    } else {
        format!("Not good enough: the model read {right} of {all} statements right.")
    }
}

fn describe(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Right => "right".to_owned(),
        Verdict::WrongButPasses => "WRONG, but passes every check".to_owned(),
        Verdict::Waits(causes) => {
            let codes: Vec<&str> = causes.iter().copied().map(ReviewCause::code).collect();
            format!("waits: {}", codes.join(", "))
        }
    }
}
