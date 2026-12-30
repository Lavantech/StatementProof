use std::fmt::Display;
use std::path::{Path, PathBuf};

use statementproof_local_processor::{Configuration, LocalProcessor, ServerSettings};

use crate::default_places::DefaultPlaces;

pub(crate) fn find_configuration(named: Option<PathBuf>) -> Result<PathBuf, String> {
    if let Some(named) = named {
        return Ok(named);
    }
    let usual = DefaultPlaces::find()?.config;
    if usual.exists() {
        return Ok(usual);
    }
    Err(format!(
        "there is no configuration at {}. Create one with: statementproof setup",
        usual.display()
    ))
}

pub(crate) fn read_configuration(config: &Path) -> Result<Configuration, String> {
    Configuration::read(config).map_err(describe)
}

pub(crate) fn open_processor(configuration: &Configuration) -> Result<LocalProcessor, String> {
    LocalProcessor::open(configuration).map_err(describe)
}

pub(crate) fn server_settings(configuration: &Configuration) -> Result<&ServerSettings, String> {
    configuration.server.as_ref().ok_or_else(|| {
        "the configuration has no [server] table with an assistant_key_file".to_owned()
    })
}

pub(crate) fn describe(problem: impl Display) -> String {
    problem.to_string()
}
