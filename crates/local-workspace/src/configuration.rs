use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::Error;
use serde::{Deserialize, Deserializer};
use statementproof_application::{AssessmentRules, ExportFormat, MissingPostingDates};
use statementproof_pdf_statements::PdfStatementReader;
use statementproof_workspace_store::Retention;

use crate::ServerSettings;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Configuration {
    #[serde(default, deserialize_with = "full_paths")]
    pub statements: Vec<PathBuf>,
    #[serde(default, deserialize_with = "some_full_path")]
    pub outbox: Option<PathBuf>,
    #[serde(deserialize_with = "full_path")]
    pub state: PathBuf,
    #[serde(default)]
    pub retention: Retention,
    #[serde(default)]
    pub missing_posting_dates: MissingPostingDates,
    #[serde(default = "only_ofx", deserialize_with = "at_least_one")]
    pub export_formats: BTreeSet<ExportFormat>,
    #[serde(default, deserialize_with = "some_full_path")]
    pub tesseract: Option<PathBuf>,
    pub server: Option<ServerSettings>,
    #[serde(default)]
    pub assistant: AssistantSettings,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssistantSettings {
    pub may_pass_answers: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigurationProblem {
    Unreadable,
    Invalid(String),
}

impl Configuration {
    pub fn read(path: &Path) -> Result<Self, ConfigurationProblem> {
        let text = fs::read_to_string(path).map_err(|_| ConfigurationProblem::Unreadable)?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, ConfigurationProblem> {
        toml::from_str(text).map_err(|error| ConfigurationProblem::Invalid(error.to_string()))
    }

    #[must_use]
    pub fn with_state(state: PathBuf) -> Self {
        Self {
            statements: Vec::new(),
            outbox: None,
            state,
            retention: Retention::default(),
            missing_posting_dates: MissingPostingDates::default(),
            export_formats: only_ofx(),
            tesseract: None,
            server: None,
            assistant: AssistantSettings::default(),
        }
    }

    pub(crate) fn rules(&self) -> AssessmentRules<'static> {
        AssessmentRules {
            missing_posting_dates: self.missing_posting_dates,
            proposals: &PdfStatementReader,
        }
    }
}

pub(crate) fn full_path<'de, D: Deserializer<'de>>(from: D) -> Result<PathBuf, D::Error> {
    let path = PathBuf::deserialize(from)?;
    if path.is_relative() {
        let problem = format_args!("write the full path of {}", path.display());
        return Err(D::Error::custom(problem));
    }
    Ok(path)
}

fn some_full_path<'de, D: Deserializer<'de>>(from: D) -> Result<Option<PathBuf>, D::Error> {
    full_path(from).map(Some)
}

fn full_paths<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<PathBuf>, D::Error> {
    #[derive(Deserialize)]
    struct FullPath(#[serde(deserialize_with = "full_path")] PathBuf);

    let paths = Vec::<FullPath>::deserialize(from)?;
    Ok(paths.into_iter().map(|FullPath(path)| path).collect())
}

fn at_least_one<'de, D: Deserializer<'de>>(from: D) -> Result<BTreeSet<ExportFormat>, D::Error> {
    let formats = BTreeSet::deserialize(from)?;
    if formats.is_empty() {
        return Err(D::Error::custom("name at least one of ofx, csv and xlsx"));
    }
    Ok(formats)
}

fn only_ofx() -> BTreeSet<ExportFormat> {
    BTreeSet::from([ExportFormat::Ofx])
}

impl fmt::Display for ConfigurationProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable => formatter.write_str("the configuration file cannot be read"),
            Self::Invalid(reason) => write!(formatter, "the configuration is not valid: {reason}"),
        }
    }
}
