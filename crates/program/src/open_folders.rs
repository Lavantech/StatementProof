use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use statementproof_local_workspace::Configuration;

const EVERYONE_ELSE: u32 = 0o077;

pub(crate) fn warnings(configuration: &Configuration) -> io::Result<Vec<String>> {
    let mut warnings = Vec::new();
    let configured = configuration.statements.iter().chain(&configuration.outbox);
    for folder in configured.chain([&configuration.state]) {
        if is_open_to_others(folder)? {
            warnings.push(warning(folder));
        }
    }
    Ok(warnings)
}

fn is_open_to_others(folder: &Path) -> io::Result<bool> {
    let rights = fs::metadata(folder)?.permissions();
    Ok(rights.mode() & EVERYONE_ELSE != 0)
}

fn warning(folder: &Path) -> String {
    let name = folder.to_string_lossy();
    let command = shlex::try_quote(&name)
        .map(|name| format!(" To keep it private, run\nchmod go= {name}"))
        .unwrap_or_default();
    format!("Others on this computer may be able to read {folder:?}. It was not changed.{command}")
}
