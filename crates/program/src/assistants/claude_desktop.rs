use std::path::PathBuf;

use etcetera::{BaseStrategy, choose_base_strategy, home_dir};
use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{CstInputValue, CstObject, CstRootNode};

use super::Connection;
use super::settings_file::{UNEXPECTED_FORM, change};
use crate::server_command::{SERVER_NAME, ServerCommand};
use crate::settings::describe;

const FILE: &str = "claude_desktop_config.json";

pub(super) fn connect(server: &ServerCommand) -> Result<Connection, String> {
    let folder = folder()?;
    if !folder.is_dir() {
        return Ok(Connection::NotInstalled);
    }
    change(&folder.join(FILE), |settings| add(server, settings))?;
    Ok(Connection::Connected)
}

fn folder() -> Result<PathBuf, String> {
    let settings_of_apps = if cfg!(target_os = "macos") {
        let home = home_dir().map_err(describe)?;
        home.join("Library/Application Support")
    } else {
        choose_base_strategy().map_err(describe)?.config_dir()
    };
    Ok(settings_of_apps.join("Claude"))
}

fn add(server: &ServerCommand, settings: &str) -> Result<String, String> {
    let settings = CstRootNode::parse(settings, &ParseOptions::default()).map_err(describe)?;
    let entry = settings
        .object_value_or_create()
        .and_then(|settings| settings.object_value_or_create("mcpServers"))
        .and_then(|servers| servers.object_value_or_create(SERVER_NAME))
        .ok_or(UNEXPECTED_FORM)?;
    set(&entry, "command", server.program.as_str().into());
    set(&entry, "args", server.arguments.clone().into());
    Ok(settings.to_string())
}

fn set(entry: &CstObject, name: &str, value: CstInputValue) {
    match entry.get(name) {
        Some(property) => property.set_value(value),
        None => {
            entry.append(name, value);
        }
    }
}
