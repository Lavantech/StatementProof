use std::fs::DirBuilder;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

use etcetera::{BaseStrategy, choose_base_strategy};
use statementproof_local_workspace::Configuration;

use crate::settings::describe;

const PROGRAM_FOLDER: &str = "statementproof";
const OWNER_ONLY: u32 = 0o700;

pub(crate) struct DefaultPlaces {
    pub(crate) config: PathBuf,
    state: PathBuf,
}

impl DefaultPlaces {
    pub(crate) fn find() -> Result<Self, String> {
        let for_programs = choose_base_strategy().map_err(describe)?;
        Ok(Self {
            config: for_programs
                .config_dir()
                .join(PROGRAM_FOLDER)
                .join("config.toml"),
            state: for_programs.data_dir().join(PROGRAM_FOLDER),
        })
    }

    pub(crate) fn create_state_folder(&self) -> Result<(), String> {
        let folder = &self.state;
        DirBuilder::new()
            .recursive(true)
            .mode(OWNER_ONLY)
            .create(folder)
            .map_err(|error| format!("cannot create the folder {}: {error}", folder.display()))
    }

    pub(crate) fn configuration(self) -> Configuration {
        Configuration::with_state(self.state)
    }
}
