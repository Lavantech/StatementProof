use etcetera::home_dir;
use toml_edit::{Array, DocumentMut, Entry, Item, Table, TableLike, value};

use super::Connection;
use super::settings_file::{UNEXPECTED_FORM, change};
use crate::server_command::{SERVER_NAME, ServerCommand};
use crate::settings::describe;

const FILE: &str = "config.toml";
const SECONDS_TO_ANSWER_A_FORM: i64 = 600;

pub(super) fn connect(server: &ServerCommand) -> Result<Connection, String> {
    let folder = home_dir().map_err(describe)?.join(".codex");
    if !folder.is_dir() {
        return Ok(Connection::NotInstalled);
    }
    change(&folder.join(FILE), |settings| add(server, settings))?;
    Ok(Connection::Connected)
}

fn add(server: &ServerCommand, settings: &str) -> Result<String, String> {
    let mut settings: DocumentMut = settings.parse().map_err(describe)?;
    let servers = table(settings.entry("mcp_servers"))?;
    let entry = table(servers.entry(SERVER_NAME))?;
    entry.insert("command", value(&server.program));
    entry.insert("args", value(Array::from_iter(&server.arguments)));
    entry
        .entry("tool_timeout_sec")
        .or_insert(value(SECONDS_TO_ANSWER_A_FORM));
    Ok(settings.to_string())
}

fn table(entry: Entry<'_>) -> Result<&mut dyn TableLike, String> {
    let mut missing = Table::new();
    missing.set_implicit(true);
    let table = entry.or_insert(Item::Table(missing)).as_table_like_mut();
    table.ok_or_else(|| UNEXPECTED_FORM.to_owned())
}
