use statementproof_local_workspace::LocalWorkspace;

const NOT_CHOSEN: &str = "The first export asks you where to save the files.";

pub(crate) fn describe_export_folder(workspace: &LocalWorkspace) -> Result<String, String> {
    let folder = workspace
        .export_folder()
        .map_err(|_| "the export folder in the database cannot be used")?;
    Ok(folder.map_or_else(
        || NOT_CHOSEN.to_owned(),
        |folder| format!("Exported files appear in {}", folder.display()),
    ))
}
