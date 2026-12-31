use std::io::Cursor;

use calamine::{Data, Reader, Xlsx};
use proptest::prelude::prop_assert_eq;
use proptest::proptest;
use statementproof_application::ExportFormat::{Csv, Ofx, Xlsx as XlsxFormat};
use statementproof_application::ExportScope::{Everything, NewAndCorrected};

use crate::made_up_statement::{Exported, exported_in, same_statements_every_time, statement};
use crate::processor::Processor;

fn in_csv(file: &str) -> Vec<Exported> {
    let rows = file.lines().skip(1).map(|line| {
        let fields: Vec<&str> = line.split(',').collect();
        assert_eq!(fields[6..11], ["CAD", "", "", "", "1234"]);
        Exported {
            id: fields[11].to_owned(),
            posted: fields[0].replace('-', ""),
            amount: fields[5].to_owned(),
            name: fields[3].to_owned(),
        }
    });
    sorted(rows)
}

fn in_xlsx(file: Vec<u8>) -> Vec<Exported> {
    let mut workbook = Xlsx::new(Cursor::new(file)).unwrap();
    let sheet = workbook.worksheet_range("Transactions").unwrap();
    let rows = sheet.rows().skip(1).map(|cells| {
        let (Data::DateTime(posted), Data::Float(amount)) = (&cells[0], &cells[5]) else {
            panic!("{cells:?}");
        };
        let (year, month, day, ..) = posted.to_ymd_hms_milli();
        assert_eq!(
            [&cells[6], &cells[10]].map(ToString::to_string),
            ["CAD", "1234"]
        );
        Exported {
            id: cells[11].to_string(),
            posted: format!("{year}{month:02}{day:02}"),
            amount: format!("{amount:.2}"),
            name: cells[3].to_string(),
        }
    });
    sorted(rows)
}

fn sorted(rows: impl Iterator<Item = Exported>) -> Vec<Exported> {
    let mut rows: Vec<Exported> = rows.collect();
    rows.sort();
    rows
}

proptest! {
    #![proptest_config(same_statements_every_time())]

    #[test]
    fn a_right_pdf_is_exported_to_the_cent_in_every_format(made_up in statement(4)) {
        let exported_as = |format| {
            let root = tempfile::tempdir().unwrap();
            let processor = Processor::in_folder(root.path());
            processor.add("may", &[&made_up.pdf()]);
            processor.process();
            let first = processor.export_as(format, NewAndCorrected);
            assert_eq!(processor.export_as(format, NewAndCorrected), []);
            assert_eq!(processor.export_as(format, Everything), first);
            let [file] = processor.outbox_files().try_into().unwrap();
            file
        };
        let text = |format| String::from_utf8(exported_as(format)).unwrap();

        prop_assert_eq!(exported_in(&[text(Ofx)]), made_up.expected());
        prop_assert_eq!(in_csv(&text(Csv)), made_up.expected());
        prop_assert_eq!(in_xlsx(exported_as(XlsxFormat)), made_up.expected());
    }
}
