use crate::bank_files::BankFiles;

pub(crate) fn without_statements(files: &BankFiles, workspace: &str) -> String {
    let settings = files.settings(workspace, "");
    let lines = settings.lines();
    let kept = lines.filter(|line| !line.starts_with("statements"));
    kept.map(|line| format!("{line}\n")).collect()
}
