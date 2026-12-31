use std::fs::DirBuilder;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

use etcetera::{BaseStrategy, choose_base_strategy, home_dir};
use statementproof_local_workspace::Configuration;

use crate::settings::describe;

const PROGRAM_FOLDER: &str = "statementproof";
const OWNER_FOLDER: &str = "StatementProof";
const OWNER_ONLY: u32 = 0o700;

pub(crate) struct DefaultPlaces {
    pub(crate) config: PathBuf,
    exports: PathBuf,
    state: PathBuf,
}

impl DefaultPlaces {
    pub(crate) fn find() -> Result<Self, String> {
        let for_programs = choose_base_strategy().map_err(describe)?;
        let for_the_owner = home_dir().map_err(describe)?.join(OWNER_FOLDER);
        Ok(Self {
            config: for_programs
                .config_dir()
                .join(PROGRAM_FOLDER)
                .join("config.toml"),
            exports: for_the_owner.join("exports"),
            state: for_programs.data_dir().join(PROGRAM_FOLDER),
        })
    }

    pub(crate) fn create_folders(&self) -> Result<(), String> {
        for folder in [&self.exports, &self.state] {
            DirBuilder::new()
                .recursive(true)
                .mode(OWNER_ONLY)
                .create(folder)
                .map_err(|error| {
                    format!("cannot create the folder {}: {error}", folder.display())
                })?;
        }
        Ok(())
    }

    pub(crate) fn configuration(&self) -> Configuration {
        Configuration::with_folders(self.exports.clone(), self.state.clone())
    }
}
