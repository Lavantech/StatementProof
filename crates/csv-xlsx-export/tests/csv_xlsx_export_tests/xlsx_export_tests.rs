use std::io::Cursor;
use std::thread;
use std::time::Duration;

use calamine::{Data, Reader, Xlsx};
use rust_xlsxwriter::{Format, Workbook, Worksheet, XlsxError};
use statementproof_application::{
    ExportReader, ExportWriter, ExportedContents, PostedTransaction, UnreadableExport,
    UnwritableExport,
};
use statementproof_csv_xlsx_export::{XlsxReader, XlsxWriter};
use statementproof_domain::{Currency, Money};

use crate::made_up::{march, named, purchase, refund, rows_of, statement};

const NAMES: [&str; 7] = [
    "Posting date",
    "Transaction date",
    "Description",
    "Amount",
    "Currency",
    "Account ending",
    "Transaction ID",
];

fn write(transactions: &[PostedTransaction]) -> Result<Vec<u8>, UnwritableExport> {
    let everything = (0..transactions.len()).collect();
    XlsxWriter.write(&statement(transactions).export_only(&everything))
}

type Written<'a> = Result<&'a mut Worksheet, XlsxError>;

fn file_with(change: fn(&mut Worksheet) -> Written<'_>) -> Vec<u8> {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    let day = Format::new().set_num_format("yyyy-mm-dd");
    sheet.write_row(0, 0, NAMES).unwrap();
    sheet
        .write_with_format(1, 0, &march(9), &day)
        .unwrap()
        .write_string(1, 2, "SYNTHETIC REFUND")
        .unwrap()
        .write_number(1, 3, 0.07)
        .unwrap()
        .write_string(1, 4, "CAD")
        .unwrap()
        .write_string(1, 5, "0234")
        .unwrap();
    change(sheet).unwrap();
    workbook.save_to_buffer().unwrap()
}

#[test]
fn dates_and_amounts_are_values_and_everything_else_is_text() {
    let file = write(&[purchase(), refund()]).unwrap();

    let mut workbook = Xlsx::new(Cursor::new(file)).unwrap();

    assert_eq!(workbook.sheet_names(), ["Transactions"]);
    let sheet = workbook.worksheet_range("Transactions").unwrap();
    let mut rows = sheet.rows();
    assert_eq!(
        rows.next().unwrap(),
        NAMES.map(|name| Data::String(name.to_owned()))
    );
    let [
        posted,
        transacted,
        description,
        amount,
        currency,
        account,
        bank_id,
    ] = rows.next().unwrap()
    else {
        panic!("a row has seven cells");
    };
    let days = [posted, transacted].map(|cell| match cell {
        Data::DateTime(moment) => moment.to_ymd_hms_milli(),
        other => panic!("{other:?} is no date"),
    });
    assert_eq!(days, [(2026, 3, 5, 0, 0, 0, 0), (2026, 3, 4, 0, 0, 0, 0)]);
    assert_eq!(*amount, Data::Float(-1234.05));
    let text = [description, currency, account, bank_id].map(ToString::to_string);
    assert_eq!(
        text,
        [
            "CAFÉ SYNTHÉTIQUE, \"NORTH\"",
            "CAD",
            "0234",
            "0012345678901234567890"
        ]
    );
    let refund = rows.next().unwrap();
    assert_eq!([&refund[1], &refund[6]], [&Data::Empty, &Data::Empty]);
    assert_eq!(rows.next(), None);
}

#[test]
fn a_written_xlsx_file_reads_back_the_same() {
    for transactions in [vec![purchase(), refund()], vec![refund()], vec![]] {
        assert_eq!(
            XlsxReader.read(&write(&transactions).unwrap()),
            Ok(ExportedContents::Rows(rows_of(&transactions)))
        );
    }
}

#[test]
fn the_time_of_the_export_is_not_in_the_file() {
    let first = write(&[purchase()]).unwrap();
    thread::sleep(Duration::from_millis(1_100));

    assert!(write(&[purchase()]).unwrap() == first);
}

#[test]
fn an_amount_a_spreadsheet_would_round_does_not_read_back_the_same() {
    let huge = PostedTransaction {
        amount: Money::from_cents(-9_007_199_254_740_993, Currency::Cad),
        ..refund()
    };

    let read = XlsxReader.read(&write(std::slice::from_ref(&huge)).unwrap());

    assert!(read != Ok(ExportedContents::Rows(rows_of(&[huge]))));
}

#[test]
fn a_description_longer_than_a_cell_does_not_fit() {
    assert!(write(&[named(&"A".repeat(32_767))]).is_ok());
    assert_eq!(write(&[named(&"A".repeat(32_768))]), Err(UnwritableExport));
}

#[test]
fn an_xlsx_file_with_a_wrong_cell_is_refused() {
    let expected = Ok(ExportedContents::Rows(rows_of(&[refund()])));
    assert_eq!(XlsxReader.read(&file_with(|sheet| Ok(sheet))), expected);
    let changes: [fn(&mut Worksheet) -> Written<'_>; 9] = [
        |sheet| sheet.write_string(0, 0, "Posted"),
        |sheet| sheet.write_string(1, 0, "2026-03-09"),
        |sheet| {
            let time = Format::new().set_num_format("yyyy-mm-dd hh:mm");
            sheet.write_number_with_format(1, 0, 46_090.5, &time)
        },
        |sheet| sheet.write_number(1, 1, 7),
        |sheet| sheet.write_number(1, 2, 7),
        |sheet| sheet.write_string(1, 3, "0.07"),
        |sheet| sheet.write_number(1, 3, 0.075),
        |sheet| sheet.write_number(1, 5, 234),
        |sheet| sheet.write_string(1, 7, "more"),
    ];
    for (position, change) in changes.into_iter().enumerate() {
        assert_eq!(
            XlsxReader.read(&file_with(change)),
            Err(UnreadableExport),
            "{position}"
        );
    }
    assert_eq!(XlsxReader.read(b"not a workbook"), Err(UnreadableExport));
}
