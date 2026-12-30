use std::path::PathBuf;

use etcetera::{BaseStrategy, choose_base_strategy, home_dir};

use crate::settings::describe;

pub(crate) const FIRST_WORKSPACE: &str = "personal";
const PROGRAM_FOLDER: &str = "statementproof";
const OWNER_FOLDER: &str = "StatementProof";

pub(crate) struct DefaultPlaces {
    pub(crate) config: PathBuf,
    pub(crate) statements: PathBuf,
    pub(crate) exports: PathBuf,
    pub(crate) state: PathBuf,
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
            statements: for_the_owner.join("statements"),
            exports: for_the_owner.join("exports"),
            state: for_programs
                .data_dir()
                .join(PROGRAM_FOLDER)
                .join(FIRST_WORKSPACE),
        })
    }
}
