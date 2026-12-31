use rusqlite::Connection;

use crate::bank_files::BankFiles;

pub(crate) fn refuse_results(files: &BankFiles, workspace: &str) {
    change_database(
        files,
        workspace,
        "CREATE TRIGGER full_disk BEFORE INSERT ON statements
         BEGIN UPDATE missing_table SET missing_column = 1; END",
    );
}

pub(crate) fn accept_results(files: &BankFiles, workspace: &str) {
    change_database(files, workspace, "DROP TRIGGER full_disk");
}

fn change_database(files: &BankFiles, workspace: &str, change: &str) {
    let database = files
        .folder(workspace, "state")
        .join("statementproof.sqlite");
    let connection = Connection::open(database).unwrap();
    connection.execute_batch(change).unwrap();
}
