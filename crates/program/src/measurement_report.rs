use statementproof_application::ReviewCause;
use statementproof_model_measurement::{Measurement, Score, Verdict};

pub(crate) fn heading(time: u8, times: u8) -> String {
    let title = format!("Reading {time} of {times}");
    format!(
        "{title:<26}{:>6}{:>7}{:>6}{:>12}{:>9}{:>12}{:>7}{:>10}  Result",
        "Found", "Missed", "Added", "Wrong dates", "amounts", "directions", "texts", "Seconds"
    )
}

pub(crate) fn row(name: &str, measurement: &Measurement) -> String {
    let Score {
        found,
        missed,
        added,
        wrong_dates,
        wrong_amounts,
        wrong_directions,
        wrong_descriptions,
    } = measurement.score;
    let seconds = measurement.time.as_secs_f32();
    let result = describe(&measurement.verdict);
    format!(
        "{name:<26}{found:>6}{missed:>7}{added:>6}{wrong_dates:>12}{wrong_amounts:>9}\
        {wrong_directions:>12}{wrong_descriptions:>7}{seconds:>10.1}  {result}"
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
