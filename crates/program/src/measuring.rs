use std::io::{self, Write};
use std::time::Instant;

use statementproof_model_measurement::{MADE_UP_STATEMENTS, Verdict};

use crate::claude_code;
use crate::measurement_report::{conclusion, heading, row};
use crate::practice_workspace::PracticeWorkspace;
use crate::server_command::ServerCommand;
use crate::settings::describe;

pub(crate) fn measure_model(model: &str, times: u8) -> Result<(), String> {
    let mut output = io::stdout();
    let mut verdicts = Vec::new();
    for time in 1..=times {
        let workspace = PracticeWorkspace::create()?;
        let server = ServerCommand::new(Some(&workspace.config()))?;
        let started = Instant::now();
        claude_code::let_it_read(model, &server, workspace.folder())?;
        let seconds = started.elapsed().as_secs();
        writeln!(output, "{}", heading(time, times)).map_err(describe)?;
        for (statement, measurement) in MADE_UP_STATEMENTS.iter().zip(workspace.measure()?) {
            writeln!(output, "{}", row(statement.name, &measurement)).map_err(describe)?;
            verdicts.push(measurement.verdict);
        }
        writeln!(output, "Read in {seconds} seconds.\n").map_err(describe)?;
    }
    let right = verdicts
        .iter()
        .filter(|verdict| **verdict == Verdict::Right)
        .count();
    writeln!(output, "{}", conclusion(right, verdicts.len())).map_err(describe)
}
