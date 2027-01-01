use std::collections::BTreeSet;
use std::path::Path;

use statementproof_application::ExportFormat::{Csv, Ofx, Xlsx};
use statementproof_application::ExportScope::{Everything, NewAndCorrected};
use statementproof_application::FileState::{Exists, Gone, NotChecked};
use statementproof_application::{
    EarlierExports, ExportFormat, FileState, RecordedExport, RecordedStatement,
    find_earlier_exports,
};

use crate::recorded::{day, exported_as, key, purchase, recorded, statement};

const FOLDER: &str = "/exports";

fn month(month: i8, exports: Vec<RecordedExport>) -> RecordedStatement {
    let key = key(day(month, 1), day(month, 28));
    let transactions = [1, 2].map(|cents| purchase(None, day(month, 5), "SYNTHETIC CAFE", cents));
    RecordedStatement {
        exports,
        ..recorded(&statement(key, transactions.to_vec()))
    }
}

fn file<const N: usize>(
    format: ExportFormat,
    folder: &str,
    positions: [usize; N],
    state: FileState,
) -> RecordedExport {
    RecordedExport {
        folder: Some(folder.into()),
        state,
        ..exported_as(format, positions)
    }
}

fn months(format: ExportFormat, folder: &str, first: i8, last: i8) -> EarlierExports<'_> {
    EarlierExports {
        format,
        folder: Some(Path::new(folder)),
        statements: 1,
        first_day: day(first, 1),
        last_day: day(last, 28),
    }
}

#[test]
fn statements_are_counted_by_format_and_folder() {
    let both = |month_number, folder| {
        month(
            month_number,
            vec![
                file(Ofx, folder, [0, 1], Exists),
                file(Csv, folder, [0, 1], Exists),
            ],
        )
    };
    let recorded = [both(4, FOLDER), both(3, FOLDER), both(5, "/old")];

    let found = find_earlier_exports(NewAndCorrected, &recorded, &[Ofx, Xlsx].into());

    let two = EarlierExports {
        statements: 2,
        ..months(Ofx, FOLDER, 3, 4)
    };
    assert_eq!(found, [two, months(Ofx, "/old", 5, 5)]);
}

#[test]
fn a_statement_in_two_files_names_each_folder_once() {
    let recorded = [month(
        3,
        vec![
            file(Ofx, FOLDER, [0, 1], Exists),
            file(Ofx, FOLDER, [1], Exists),
            file(Ofx, "/old", [0], Exists),
            file(Ofx, "/older", [0, 1], Gone),
        ],
    )];

    let found = find_earlier_exports(NewAndCorrected, &recorded, &[Ofx].into());

    assert_eq!(
        found,
        [months(Ofx, FOLDER, 3, 3), months(Ofx, "/old", 3, 3)]
    );
}

#[test]
fn a_statement_that_is_written_or_was_not_asked_for_is_left_out() {
    let formats = BTreeSet::from([Ofx]);
    let complete = [month(3, vec![file(Ofx, FOLDER, [0, 1], Exists)])];
    let incomplete = [
        month(3, vec![file(Ofx, FOLDER, [0], Exists)]),
        month(4, vec![file(Ofx, FOLDER, [0, 1], Gone)]),
        month(5, vec![file(Ofx, FOLDER, [0, 1], NotChecked)]),
        month(6, Vec::new()),
    ];

    assert_eq!(
        find_earlier_exports(NewAndCorrected, &complete, &formats).len(),
        1
    );
    assert_eq!(find_earlier_exports(Everything, &complete, &formats), []);
    assert_eq!(
        find_earlier_exports(NewAndCorrected, &incomplete, &formats),
        []
    );
}
