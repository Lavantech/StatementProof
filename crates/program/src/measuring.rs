use std::io::{self, Write};
use std::time::Instant;

use clap::{Args, value_parser};
use statementproof_made_up_statements::{COMMON_CASES, Verdict, made_up_statements};

use crate::assistants::{Assistant, ModelToMeasure};
use crate::measurement_report::{conclusion, heading, row, row_of_many};
use crate::practice_workspace::PracticeWorkspace;
use crate::server_command::ServerCommand;
use crate::settings::describe;

#[derive(Args)]
pub(crate) struct WantedMeasurement {
    #[arg(help = "The model as your assistant calls it, such as opus or sonnet")]
    model: String,
    #[arg(
        long,
        value_enum,
        default_value_t = Assistant::ClaudeCode,
        help = "The assistant that runs the model"
    )]
    assistant: Assistant,
    #[arg(long, help = "How much the model thinks, such as low or high")]
    effort: Option<String>,
    #[arg(
        long,
        default_value_t = 3,
        value_parser = value_parser!(u8).range(1..),
        help = "How many times the model reads every statement"
    )]
    times: u8,
    #[arg(
        long,
        default_value_t = COMMON_CASES,
        help = "How many statements the model reads in one conversation"
    )]
    statements: usize,
}

pub(crate) fn measure_model(wanted: &WantedMeasurement) -> Result<(), String> {
    let model = ModelToMeasure {
        name: &wanted.model,
        effort: wanted.effort.as_deref(),
    };
    let made_up = made_up_statements(wanted.statements);
    let mut output = io::stdout();
    let mut verdicts = Vec::new();
    for time in 1..=wanted.times {
        let workspace = PracticeWorkspace::create(&made_up)?;
        let server = ServerCommand::new(Some(&workspace.config()))?;
        let started = Instant::now();
        wanted
            .assistant
            .let_it_read(&model, &server, workspace.folder())?;
        let seconds = started.elapsed().as_secs();
        let measurements = workspace.measure(&made_up)?;
        writeln!(output, "{}", heading(time, wanted.times)).map_err(describe)?;
        for (statement, measurement) in made_up.iter().zip(&measurements).take(COMMON_CASES) {
            writeln!(output, "{}", row(&statement.name, measurement)).map_err(describe)?;
        }
        if let Some(varied) = measurements
            .get(COMMON_CASES..)
            .filter(|rest| !rest.is_empty())
        {
            writeln!(output, "{}", row_of_many(varied)).map_err(describe)?;
        }
        writeln!(output, "Read in {seconds} seconds.\n").map_err(describe)?;
        verdicts.extend(measurements.into_iter().map(|measured| measured.verdict));
    }
    let right = verdicts
        .iter()
        .filter(|verdict| **verdict == Verdict::Right)
        .count();
    writeln!(output, "{}", conclusion(right, verdicts.len())).map_err(describe)
}
