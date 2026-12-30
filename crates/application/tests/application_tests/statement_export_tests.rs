use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use statementproof_application::ExportFormat::{Csv, Ofx, Xlsx};
use statementproof_application::ExportScope::{Everything, NewAndCorrected};
use statementproof_application::{
    ExportFormat, ExportProblem, ExportReader, ExportScope, ExportWriter, ExportedContents,
    ExportedFile, ExportedRow, ExportedStatement, ExportedTransaction, FormatTools, Outbox,
    OutboxProblem, PostedTransaction, PublishedFile, StatementExport, StatementKey, StoreProblem,
    UnreadableExport, UnwritableExport, VerifiedExport, export_statements,
};
use statementproof_domain::Fingerprint;

use crate::in_memory_store::InMemoryStore;
use crate::recorded::{day, key, purchase, recorded, statement};

struct CountingWriter;

struct RefusingWriter;

struct Reads(Result<ExportedContents, UnreadableExport>);

struct RecordingOutbox {
    published: RefCell<Vec<(String, String, Vec<u8>)>>,
    problem: Option<OutboxProblem>,
}

impl ExportWriter for CountingWriter {
    fn write(&self, export: &VerifiedExport<'_>) -> Result<Vec<u8>, UnwritableExport> {
        Ok(format!("{} transactions", export.transactions().len()).into_bytes())
    }
}

impl ExportWriter for RefusingWriter {
    fn write(&self, _: &VerifiedExport<'_>) -> Result<Vec<u8>, UnwritableExport> {
        Err(UnwritableExport)
    }
}

impl ExportReader for Reads {
    fn read(&self, file: &[u8]) -> Result<ExportedContents, UnreadableExport> {
        assert!(file.ends_with(b" transactions"));
        self.0.clone()
    }
}

impl Outbox for RecordingOutbox {
    fn publish(
        &self,
        name: &str,
        extension: &str,
        content: &[u8],
    ) -> Result<PublishedFile, OutboxProblem> {
        if let Some(problem) = self.problem {
            return Err(problem);
        }
        self.published
            .borrow_mut()
            .push((name.to_owned(), extension.to_owned(), content.to_vec()));
        Ok(published())
    }
}

fn published() -> PublishedFile {
    PublishedFile {
        name: "card-1234.test".to_owned(),
        fingerprint: Fingerprint::from_sha256([7; 32]),
    }
}

fn outbox(problem: Option<OutboxProblem>) -> RecordingOutbox {
    RecordingOutbox {
        published: RefCell::new(Vec::new()),
        problem,
    }
}

fn march() -> StatementKey {
    key(day(3, 1), day(3, 31))
}

fn cafe() -> PostedTransaction {
    PostedTransaction {
        transacted: Some(day(3, 4)),
        ..purchase(Some("bank-1"), day(3, 5), "SYNTHETIC CAFE", 450)
    }
}

fn hotel() -> PostedTransaction {
    purchase(None, day(3, 9), "SYNTHETIC HOTEL", 90_000)
}

fn store(transactions: Vec<PostedTransaction>) -> InMemoryStore {
    InMemoryStore {
        recorded: vec![recorded(&statement(march(), transactions))],
        ..InMemoryStore::default()
    }
}

fn copy_of(transaction: &PostedTransaction) -> ExportedTransaction {
    ExportedTransaction {
        posted: transaction.posted,
        transacted: transaction.transacted,
        cents: transaction.amount.cents(),
        description: transaction.description.clone(),
        bank_id: transaction.bank_id.clone(),
    }
}

fn faithful_rows(transactions: &[PostedTransaction]) -> Vec<ExportedRow> {
    let copies = transactions.iter().map(|transaction| ExportedRow {
        account_digits: "1234".to_owned(),
        currency: "CAD".to_owned(),
        transaction: copy_of(transaction),
    });
    copies.collect()
}

fn faithful_copy(transactions: &[PostedTransaction], balance_cents: i64) -> ExportedStatement {
    ExportedStatement {
        account_digits: "1234".to_owned(),
        currency: "CAD".to_owned(),
        first_day: day(3, 1),
        last_day: day(3, 31),
        balance_cents,
        balance_date: day(3, 31),
        transactions: transactions.iter().map(copy_of).collect(),
    }
}

fn export(
    scope: ExportScope,
    store: &mut InMemoryStore,
    copy: Result<ExportedStatement, UnreadableExport>,
    outbox: &RecordingOutbox,
) -> Vec<StatementExport> {
    let reader = Reads(copy.map(ExportedContents::Statement));
    let tools = FormatTools {
        format: Ofx,
        writer: &CountingWriter,
        reader: &reader,
    };
    export_statements(scope, store, &[tools], outbox).unwrap()
}

fn export_rows(
    format: ExportFormat,
    store: &mut InMemoryStore,
    rows: Vec<ExportedRow>,
    outbox: &RecordingOutbox,
) -> Vec<Result<ExportedFile, ExportProblem>> {
    let reader = Reads(Ok(ExportedContents::Rows(rows)));
    let tools = FormatTools {
        format,
        writer: &CountingWriter,
        reader: &reader,
    };
    let exports = export_statements(NewAndCorrected, store, &[tools], outbox).unwrap();
    exports.into_iter().map(|export| export.result).collect()
}

fn exported(transactions: usize) -> Result<ExportedFile, ExportProblem> {
    Ok(ExportedFile {
        file: published(),
        transactions,
    })
}

fn result(result: Result<ExportedFile, ExportProblem>) -> [StatementExport; 1] {
    [StatementExport {
        key: march(),
        format: Ofx,
        result,
    }]
}

#[test]
fn a_file_that_reads_back_the_same_is_published_and_remembered() {
    let mut store = store(vec![cafe()]);
    let outbox = outbox(None);

    let exports = export(
        NewAndCorrected,
        &mut store,
        Ok(faithful_copy(&[cafe()], -10_450)),
        &outbox,
    );

    assert_eq!(exports, result(exported(1)));
    assert_eq!(
        outbox.published.into_inner(),
        [(
            "card-1234-2026-03-31".to_owned(),
            "ofx".to_owned(),
            b"1 transactions".to_vec()
        )]
    );
    assert_eq!(
        store.exports,
        [(store.recorded[0].revision.clone(), Ofx, BTreeSet::from([0]))]
    );
}

#[test]
fn an_incremental_export_contains_only_what_was_not_exported() {
    let mut store = store(vec![cafe(), hotel()]);
    store.recorded[0].exported = BTreeMap::from([(Ofx, BTreeSet::from([0]))]);
    let copy = || Ok(faithful_copy(&[hotel()], -100_450));
    let outbox = outbox(None);

    let first = export(NewAndCorrected, &mut store, copy(), &outbox);
    let second = export(NewAndCorrected, &mut store, copy(), &outbox);

    assert_eq!(first, result(exported(1)));
    assert_eq!(second, []);
    assert_eq!(store.exports.len(), 1);
    assert_eq!(store.exports[0].2, BTreeSet::from([1]));
}

#[test]
fn a_full_export_repeats_what_was_exported_before() {
    let mut store = store(vec![cafe(), hotel()]);
    store.recorded[0].exported = BTreeMap::from([(Ofx, BTreeSet::from([0, 1]))]);
    let copy = Ok(faithful_copy(&[cafe(), hotel()], -100_450));

    let exports = export(Everything, &mut store, copy, &outbox(None));

    assert_eq!(exports, result(exported(2)));
    assert_eq!(store.exports[0].2, BTreeSet::from([0, 1]));
}

#[test]
fn any_difference_in_the_file_stops_publication() {
    type Change = fn(&mut ExportedStatement);
    let changes: [Change; 14] = [
        |file| file.account_digits = "4321".to_owned(),
        |file| file.currency = "USD".to_owned(),
        |file| file.first_day = day(3, 2),
        |file| file.last_day = day(3, 30),
        |file| file.balance_cents = 10_450,
        |file| file.balance_date = day(3, 30),
        |file| file.transactions.clear(),
        |file| file.transactions.push(file.transactions[0].clone()),
        |file| file.transactions[0].cents = 450,
        |file| file.transactions[0].posted = day(3, 4),
        |file| file.transactions[0].transacted = None,
        |file| file.transactions[0].bank_id = None,
        |file| file.transactions[0].bank_id = Some("made-up".to_owned()),
        |file| file.transactions[0].description = "SYNTHETIC".to_owned(),
    ];

    for change in changes {
        let mut copy = faithful_copy(&[cafe()], -10_450);
        change(&mut copy);
        let mut store = store(vec![cafe()]);
        let outbox = outbox(None);

        let exports = export(NewAndCorrected, &mut store, Ok(copy), &outbox);

        assert_eq!(exports, result(Err(ExportProblem::FileDiffers)));
        assert_eq!(outbox.published.into_inner(), []);
        assert_eq!(store.exports, []);
    }
}

#[test]
fn a_file_the_reader_cannot_read_is_never_published() {
    let mut store = store(vec![cafe()]);
    let outbox = outbox(None);

    let exports = export(NewAndCorrected, &mut store, Err(UnreadableExport), &outbox);

    assert_eq!(exports, result(Err(ExportProblem::FileUnreadable)));
    assert_eq!(outbox.published.into_inner(), []);
    assert_eq!(store.exports, []);
}

#[test]
fn a_file_that_was_not_published_is_exported_again_next_time() {
    let mut store = store(vec![cafe()]);
    let copy = || Ok(faithful_copy(&[cafe()], -10_450));

    let refused = export(
        NewAndCorrected,
        &mut store,
        copy(),
        &outbox(Some(OutboxProblem::NameTaken)),
    );
    let again = export(NewAndCorrected, &mut store, copy(), &outbox(None));

    assert_eq!(
        refused,
        result(Err(ExportProblem::NotPublished(OutboxProblem::NameTaken)))
    );
    assert_eq!(again, result(exported(1)));
}

#[test]
fn a_published_file_that_cannot_be_recorded_is_named_and_exported_again() {
    let mut store = store(vec![cafe()]);
    let april = key(day(4, 1), day(4, 30));
    store
        .recorded
        .push(recorded(&statement(april, vec![cafe()])));
    store.next_export_problem = Some(StoreProblem::Unavailable);
    let outbox = outbox(None);
    let mut export = || export_rows(Csv, &mut store, faithful_rows(&[cafe()]), &outbox);

    assert_eq!(export(), [Err(ExportProblem::NotRecorded), exported(1)]);
    assert_eq!(export(), [exported(1)]);
    assert_eq!(outbox.published.into_inner().len(), 3);
}

#[test]
fn one_blocked_statement_does_not_stop_the_others() {
    let mut store = store(vec![cafe()]);
    let april = key(day(4, 1), day(4, 30));
    store.recorded.insert(
        0,
        recorded(&statement(
            april.clone(),
            vec![purchase(None, day(4, 2), "LATER", 1)],
        )),
    );

    let exports = export(
        NewAndCorrected,
        &mut store,
        Ok(faithful_copy(&[cafe()], -10_450)),
        &outbox(None),
    );

    let results: Vec<_> = exports
        .into_iter()
        .map(|export| (export.key, export.result))
        .collect();
    assert_eq!(
        results,
        [
            (april, Err(ExportProblem::FileDiffers)),
            (march(), exported(1))
        ]
    );
}

#[test]
fn a_statement_without_its_details_is_only_missed_by_a_full_export() {
    let mut store = store(vec![cafe()]);
    store.recorded[0].details = None;
    store.recorded[0].exported = BTreeMap::from([(Ofx, BTreeSet::from([0]))]);
    let copy = || Ok(faithful_copy(&[], 0));

    let incremental = export(NewAndCorrected, &mut store, copy(), &outbox(None));
    let full = export(Everything, &mut store, copy(), &outbox(None));

    assert_eq!(incremental, []);
    assert_eq!(full, result(Err(ExportProblem::DetailsForgotten)));
}

#[test]
fn a_forgotten_statement_is_missed_by_a_format_that_never_had_all_of_it() {
    let mut store = store(vec![cafe(), hotel()]);
    store.recorded[0].details = None;
    store.recorded[0].exported = BTreeMap::from([
        (Ofx, BTreeSet::from([0, 1])),
        (Csv, BTreeSet::from([0])),
        (Xlsx, BTreeSet::from([0, 1])),
    ]);
    let mut missed = |format| export_rows(format, &mut store, Vec::new(), &outbox(None));

    assert_eq!(missed(Csv), [Err(ExportProblem::DetailsForgotten)]);
    assert_eq!(missed(Ofx), []);
    assert_eq!(missed(Xlsx), []);
}

#[test]
fn every_format_has_its_own_history() {
    let mut store = store(vec![cafe(), hotel()]);
    let outbox = outbox(None);
    let rows = || faithful_rows(&[cafe(), hotel()]);
    store.recorded[0].exported = BTreeMap::from([(Ofx, BTreeSet::from([0]))]);
    assert_eq!(store.recorded[0].never_exported(), BTreeSet::from([1]));
    export_rows(Csv, &mut store, rows(), &outbox);

    assert_eq!(export_rows(Csv, &mut store, rows(), &outbox), []);
    assert_eq!(store.recorded[0].never_exported(), BTreeSet::new());
    assert_eq!(
        export_rows(Xlsx, &mut store, rows(), &outbox),
        [exported(2)]
    );
    assert_eq!(export_rows(Xlsx, &mut store, rows(), &outbox), []);
}

#[test]
fn one_format_that_cannot_hold_a_statement_does_not_stop_the_others() {
    let mut store = store(vec![cafe()]);
    let outbox = outbox(None);
    let reader = Reads(Ok(ExportedContents::Rows(faithful_rows(&[cafe()]))));
    let formats = [
        FormatTools {
            format: Xlsx,
            writer: &RefusingWriter,
            reader: &reader,
        },
        FormatTools {
            format: Csv,
            writer: &CountingWriter,
            reader: &reader,
        },
    ];

    let exports = export_statements(NewAndCorrected, &mut store, &formats, &outbox).unwrap();

    let results: Vec<_> = exports
        .into_iter()
        .map(|export| (export.format, export.result))
        .collect();
    assert_eq!(
        results,
        [
            (Xlsx, Err(ExportProblem::DoesNotFitTheFormat)),
            (Csv, exported(1))
        ]
    );
    assert_eq!(
        store.recorded[0].exported,
        BTreeMap::from([(Csv, BTreeSet::from([0]))])
    );
    assert_eq!(outbox.published.into_inner()[0].1, "csv");
}

#[test]
fn any_difference_in_the_rows_stops_publication() {
    type Change = fn(&mut Vec<ExportedRow>);
    let changes: [Change; 9] = [
        |rows| rows.clear(),
        |rows| rows.push(rows[0].clone()),
        |rows| rows[0].account_digits = "4321".to_owned(),
        |rows| rows[0].currency = "USD".to_owned(),
        |rows| rows[0].transaction.cents = 450,
        |rows| rows[0].transaction.posted = day(3, 4),
        |rows| rows[0].transaction.transacted = None,
        |rows| rows[0].transaction.description = "SYNTHETIC".to_owned(),
        |rows| rows[0].transaction.bank_id = None,
    ];

    for change in changes {
        let mut rows = faithful_rows(&[cafe()]);
        change(&mut rows);
        let mut store = store(vec![cafe()]);
        let outbox = outbox(None);

        let results = export_rows(Csv, &mut store, rows, &outbox);

        assert_eq!(results, [Err(ExportProblem::FileDiffers)]);
        assert_eq!(outbox.published.into_inner(), []);
        assert_eq!(store.exports, []);
    }
}

#[test]
fn debug_output_hides_statement_data() {
    let verified = statement(march(), vec![cafe()]);
    let copy = faithful_copy(&[cafe()], -10_450);
    let output = format!(
        "{:?} {copy:?} {:?} {:?} {:?} {:?}",
        verified.export_only(&BTreeSet::from([0])),
        copy.transactions,
        ExportedContents::Rows(faithful_rows(&[cafe()])),
        published(),
        march()
    );

    for shown in [
        "VerifiedExport",
        "StatementContents",
        "ExportedStatement",
        "ExportedRow",
        "ExportedTransaction",
        "PublishedFile",
        "StatementKey",
    ] {
        assert!(output.contains(shown), "{shown}");
    }
    for hidden in ["1234", "450", "CAFE", "bank-1", "2026"] {
        assert!(!output.contains(hidden), "{hidden}");
    }
}
