use ofx_kit::types::TransactionType;
use statementproof_application::ExportFormat::{Csv, Ofx, Xlsx};
use statementproof_application::{ExportFiles, ExportedContents, PostedTransaction};
use statementproof_domain::TransactionKind::{
    self, CashAdvance, Fee, Interest, OtherCharge, OtherCredit, Payment, Purchase, Refund,
};
use statementproof_domain::{Currency, Money};
use statementproof_export_files::OfxCsvXlsx;

use crate::made_up::{named, rows_of, write, write_text};

const KINDS: [(Option<TransactionKind>, &str, TransactionType); 10] = [
    (Some(Purchase), "Purchase", TransactionType::Debit),
    (Some(CashAdvance), "Cash advance", TransactionType::Cash),
    (Some(Interest), "Interest", TransactionType::Interest),
    (Some(Fee), "Fee", TransactionType::Fee),
    (Some(OtherCharge), "Other charge", TransactionType::Debit),
    (None, "", TransactionType::Debit),
    (Some(Payment), "Payment", TransactionType::Payment),
    (Some(Refund), "Refund", TransactionType::Credit),
    (Some(OtherCredit), "Other credit", TransactionType::Credit),
    (None, "", TransactionType::Credit),
];
const CREDITS: usize = 6;

fn one_of_each() -> Vec<PostedTransaction> {
    let transactions = KINDS.iter().enumerate();
    transactions
        .map(|(position, (kind, _, _))| PostedTransaction {
            kind: *kind,
            amount: Money::from_cents(if position < CREDITS { -7 } else { 7 }, Currency::Cad),
            bank_id: Some(format!("bank-{position}")),
            ..named("SYNTHETIC")
        })
        .collect()
}

#[test]
fn a_csv_and_an_xlsx_file_name_every_type() {
    let csv = write_text(Csv, &one_of_each());
    let names: Vec<&str> = csv
        .lines()
        .skip(1)
        .map(|line| line.split(',').nth(2).unwrap())
        .collect();

    assert_eq!(names, KINDS.map(|(_, name, _)| name));
    for format in [Csv, Xlsx] {
        let file = write(format, &one_of_each()).unwrap();
        assert_eq!(
            OfxCsvXlsx.read(format, &file),
            Some(ExportedContents::Rows(rows_of(&one_of_each())))
        );
    }
}

#[test]
fn an_ofx_library_by_someone_else_reads_the_types() {
    let file = write_text(Ofx, &one_of_each());

    let document = ofx_kit::parse(&file).unwrap();

    let statement = document.credit_card().unwrap().statement_responses()[0]
        .response()
        .unwrap();
    let transactions = statement.transaction_list().unwrap().transactions();
    let types: Vec<TransactionType> = transactions
        .iter()
        .map(|transaction| transaction.transaction_type())
        .collect();
    assert_eq!(types, KINDS.map(|(_, _, ofx_type)| ofx_type));
}

#[test]
fn an_ofx_file_reads_back_the_types_that_its_format_has() {
    let file = write_text(Ofx, &one_of_each());

    let Some(ExportedContents::Statement(statement)) = OfxCsvXlsx.read(Ofx, file.as_bytes()) else {
        panic!("an OFX file holds a statement");
    };

    let kinds: Vec<Option<TransactionKind>> = statement
        .transactions
        .iter()
        .map(|transaction| transaction.kind)
        .collect();
    let without_a_type_in_ofx = [Purchase, OtherCharge, Refund, OtherCredit];
    let expected =
        KINDS.map(|(kind, _, _)| kind.filter(|kind| !without_a_type_in_ofx.contains(kind)));
    assert_eq!(kinds, expected);
}
