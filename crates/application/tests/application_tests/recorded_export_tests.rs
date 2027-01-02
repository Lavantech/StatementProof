use std::collections::BTreeSet;
use std::path::Path;

use statementproof_application::ExportFormat::{Csv, Ofx};
use statementproof_application::FileState::{Exists, Gone, NotChecked};
use statementproof_application::{
    FileState, RecordedExport, RecordedStatement, StatementKey, check_exported_files,
};

use crate::recorded::{day, exported_as, key, purchase, recorded, statement};

fn month(month: i8, exports: Vec<RecordedExport>) -> RecordedStatement {
    let key = key(day(month, 1), day(month, 28));
    let transactions = [1, 2].map(|cents| purchase(None, day(month, 5), "SYNTHETIC CAFE", cents));
    RecordedStatement {
        exports,
        ..recorded(&statement(key, transactions.to_vec()))
    }
}

fn check(
    statements: &mut [RecordedStatement],
    wanted: &[&StatementKey],
    is_gone: impl FnMut(&Path, &str) -> bool,
) -> Vec<FileState> {
    check_exported_files(statements, &wanted.iter().copied().collect(), is_gone);
    let exports = statements.iter().flat_map(|statement| &statement.exports);
    exports.map(|export| export.state).collect()
}

#[test]
fn a_file_is_looked_for_by_its_folder_and_name() {
    let somewhere = RecordedExport {
        folder: None,
        ..exported_as(Ofx, [0])
    };
    let mut statements = [month(
        3,
        vec![exported_as(Ofx, [0]), exported_as(Csv, [0]), somewhere],
    )];
    let march = statements[0].revision.key.clone();

    let states = check(&mut statements, &[&march], |folder, name| {
        assert_eq!(folder, Path::new("/exports"));
        name == "card-1234.ofx"
    });

    assert_eq!(states, [Gone, Exists, Exists]);
}

#[test]
fn only_statements_that_can_be_written_again_are_checked() {
    let exports = || vec![exported_as(Ofx, [0, 1])];
    let forgotten = RecordedStatement {
        transactions: None,
        ..month(4, exports())
    };
    let mut statements = [month(3, exports()), forgotten, month(5, exports())];
    let [_, april, may] = statements
        .each_ref()
        .map(|statement| statement.revision.key.clone());

    let states = check(&mut statements, &[&april, &may], |_, _| true);

    assert_eq!(states, [NotChecked, NotChecked, Gone]);
}

#[test]
fn a_transaction_counts_as_exported_while_one_of_its_files_exists() {
    let mut statements = [month(
        3,
        vec![exported_as(Ofx, [0, 1]), exported_as(Csv, [1])],
    )];
    let march = statements[0].revision.key.clone();
    let left =
        |statement: &RecordedStatement| [statement.not_exported(), statement.never_exported()];
    assert_eq!(left(&statements[0]), [[].into(), BTreeSet::new()]);

    check(&mut statements, &[&march], |_, name| {
        name == "card-1234.ofx"
    });
    assert_eq!(left(&statements[0]), [[0].into(), BTreeSet::new()]);

    check(&mut statements, &[&march], |_, _| true);
    assert_eq!(left(&statements[0]), [[0, 1].into(), BTreeSet::new()]);
}

#[test]
fn debug_output_hides_the_folder_and_the_name_of_the_file() {
    let output = format!("{:?}", exported_as(Ofx, [0]));

    assert!(output.contains("RecordedExport") && output.contains("NotChecked"));
    assert!(
        !output.contains("1234") && !output.contains("exports"),
        "{output}"
    );
}
