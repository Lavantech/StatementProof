use std::fmt::Display;
use std::path::Path;

use statementproof_local_workspace::{Configuration, LocalWorkspace, ServerSettings};

use crate::default_places::DefaultPlaces;

pub(crate) fn read_configuration(named: Option<&Path>) -> Result<Configuration, String> {
    if let Some(named) = named {
        return Configuration::read(named).map_err(describe);
    }
    let places = DefaultPlaces::find()?;
    if places.config.exists() {
        return Configuration::read(&places.config).map_err(describe);
    }
    places.create_state_folder()?;
    Ok(places.configuration())
}

pub(crate) fn open_workspace(config: Option<&Path>) -> Result<LocalWorkspace, String> {
    LocalWorkspace::open(read_configuration(config)?).map_err(describe)
}

pub(crate) fn server_settings(configuration: &Configuration) -> Result<&ServerSettings, String> {
    configuration.server.as_ref().ok_or_else(|| {
        "the configuration has no [server] table with an assistant_key_file".to_owned()
    })
}

pub(crate) fn describe(problem: impl Display) -> String {
    problem.to_string()
}
