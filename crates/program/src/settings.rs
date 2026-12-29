use std::fmt::Display;
use std::path::Path;

use statementproof_local_processor::{
    Configuration, LocalProcessor, ReviewSettings, ServerSettings,
};

pub(crate) fn read_configuration(config: &Path) -> Result<Configuration, String> {
    Configuration::read(config).map_err(describe)
}

pub(crate) fn open_processor(configuration: &Configuration) -> Result<LocalProcessor, String> {
    LocalProcessor::open(configuration).map_err(describe)
}

pub(crate) fn review_settings(configuration: &Configuration) -> Result<&ReviewSettings, String> {
    configuration
        .review
        .as_ref()
        .ok_or_else(|| "the configuration has no [review] table with a password_file".to_owned())
}

pub(crate) fn server_settings(configuration: &Configuration) -> Result<&ServerSettings, String> {
    configuration.server.as_ref().ok_or_else(|| {
        "the configuration has no [server] table with an assistant_key_file".to_owned()
    })
}

pub(crate) fn describe(problem: impl Display) -> String {
    problem.to_string()
}
