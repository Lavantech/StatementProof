use std::io::{self, Write};
use std::path::Path;

use statementproof_local_processor::{AiChoice, ModelReaders};
use statementproof_model_measurement::{MADE_UP_STATEMENTS, MeasuringProblem, Verdict, measure};

use crate::measurement_report::{conclusion, heading, row};
use crate::settings::{describe, read_configuration};

pub(crate) fn measure_model(config: &Path, choice: AiChoice, times: u8) -> Result<(), String> {
    let configuration = read_configuration(config)?;
    let settings = configuration
        .models
        .chosen(choice)
        .ok_or_else(|| format!("the configuration has no {} table", choice.table()))?;
    let readers = ModelReaders::open(&settings).map_err(describe)?;
    let mut output = io::stdout();
    let mut verdicts = Vec::new();
    for time in 1..=times {
        writeln!(output, "{}", heading(time, times)).map_err(describe)?;
        for statement in MADE_UP_STATEMENTS {
            let measurement = measure(statement, readers.as_readers()).map_err(explain)?;
            writeln!(output, "{}", row(statement.name, &measurement)).map_err(describe)?;
            verdicts.push(measurement.verdict);
        }
        writeln!(output).map_err(describe)?;
    }
    let right = verdicts
        .iter()
        .filter(|verdict| **verdict == Verdict::Right)
        .count();
    writeln!(output, "{}", conclusion(right, verdicts.len())).map_err(describe)
}

fn explain(problem: MeasuringProblem) -> String {
    match problem {
        MeasuringProblem::ModelUnavailable => {
            "the model could not be reached or was too busy. Start it and try again"
        }
        MeasuringProblem::ModelRefused => {
            "the model refused to answer. Check its name, address and key in the configuration"
        }
        MeasuringProblem::NotMeasured => "the made-up statements could not be processed",
    }
    .to_owned()
}
