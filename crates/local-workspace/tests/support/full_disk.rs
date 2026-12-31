use rusqlite::Connection;

use crate::bank_files::BankFiles;

pub(crate) fn refuse_results(files: &BankFiles) {
    change_database(
        files,
        "CREATE TRIGGER full_disk BEFORE INSERT ON statements
         BEGIN UPDATE missing_table SET missing_column = 1; END",
    );
}

pub(crate) fn accept_results(files: &BankFiles) {
    change_database(files, "DROP TRIGGER full_disk");
}

fn change_database(files: &BankFiles, change: &str) {
    let database = files.folder("state").join("statementproof.sqlite");
    let connection = Connection::open(database).unwrap();
    connection.execute_batch(change).unwrap();
}
