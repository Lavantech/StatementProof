#[path = "support/agreeing_pair.rs"]
mod agreeing_pair;

use std::cell::RefCell;

use agreeing_pair::{Entry, agreeing_pair, march};
use syncengine_application::{
    Evidence, ExportBlocker, ExportProblem, ExportReader, ExportTools, ExportWriter,
    ExportedStatement, ExportedTransaction, Finding, MissingPostingDates, Outbox, OutboxProblem,
    PublishedFile, StatementEvidence, StatementFact, UnreadableExport, VerifiedStatement,
    export_statement,
};
use syncengine_domain::{EntryDates, Fingerprint};

struct FixedFile;

struct Reads(Result<ExportedStatement, UnreadableExport>);

struct RecordingOutbox {
    published: RefCell<Vec<(String, String, Vec<u8>)>>,
    problem: Option<OutboxProblem>,
}

impl ExportWriter for FixedFile {
    fn write(&self, statement: &VerifiedStatement) -> Vec<u8> {
        format!("{} transactions", statement.transactions().len()).into_bytes()
    }

    fn file_extension(&self) -> &'static str {
        "test"
    }
}

impl ExportReader for Reads {
    fn read(&self, file: &[u8]) -> Result<ExportedStatement, UnreadableExport> {
        assert_eq!(file, b"1 transactions");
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
        Ok(PublishedFile {
            name: name.to_owned(),
            fingerprint: Fingerprint::from_sha256([7; 32]),
        })
    }
}

fn outbox(problem: Option<OutboxProblem>) -> RecordingOutbox {
    RecordingOutbox {
        published: RefCell::new(Vec::new()),
        problem,
    }
}

fn faithful_copy() -> ExportedStatement {
    ExportedStatement {
        account_digits: "1234".to_owned(),
        currency: "CAD".to_owned(),
        first_day: march(1),
        last_day: march(31),
        balance_cents: -10_450,
        balance_date: march(31),
        transactions: vec![ExportedTransaction {
            posted: march(5),
            transacted: Some(march(4)),
            cents: -450,
            description: "SYNTHETIC CAFE".to_owned(),
            bank_id: Some("bank-1".to_owned()),
        }],
    }
}

fn export(
    reader: Reads,
    outbox: &RecordingOutbox,
    change: impl Fn(&mut StatementEvidence),
) -> Result<PublishedFile, ExportProblem> {
    let (statement, mut evidence) = agreeing_pair(&[Entry {
        id: Some("bank-1"),
        dates: EntryDates::Both {
            transacted: march(4),
            posted: march(5),
        },
        description: "SYNTHETIC CAFE",
        cents: -450,
    }]);
    change(&mut evidence);
    let tools = ExportTools {
        writer: &FixedFile,
        reader: &reader,
        outbox,
    };
    export_statement(
        &statement,
        &evidence,
        MissingPostingDates::BlockExport,
        &tools,
    )
}

#[test]
fn a_file_that_reads_back_the_same_is_published_once() {
    let outbox = outbox(None);

    let published = export(Reads(Ok(faithful_copy())), &outbox, |_| {}).unwrap();

    assert_eq!(published.fingerprint, Fingerprint::from_sha256([7; 32]));
    assert_eq!(
        outbox.published.into_inner(),
        [(
            "card-1234-2026-03-31".to_owned(),
            "test".to_owned(),
            b"1 transactions".to_vec()
        )]
    );
}

#[test]
fn any_difference_in_the_file_stops_publication() {
    type Change = fn(&mut ExportedStatement);
    let changes: [Change; 14] = [
        |file| file.account_digits = "4321".to_owned(),
        |file| file.currency = "USD".to_owned(),
        |file| file.first_day = march(2),
        |file| file.last_day = march(30),
        |file| file.balance_cents = 10_450,
        |file| file.balance_date = march(30),
        |file| file.transactions.clear(),
        |file| file.transactions.push(file.transactions[0].clone()),
        |file| file.transactions[0].cents = 450,
        |file| file.transactions[0].posted = march(4),
        |file| file.transactions[0].transacted = None,
        |file| file.transactions[0].bank_id = None,
        |file| file.transactions[0].bank_id = Some("made-up".to_owned()),
        |file| file.transactions[0].description = "SYNTHETIC".to_owned(),
    ];

    for change in changes {
        let mut file = faithful_copy();
        change(&mut file);
        let outbox = outbox(None);

        assert_eq!(
            export(Reads(Ok(file)), &outbox, |_| {}).unwrap_err(),
            ExportProblem::FileDiffers
        );
        assert_eq!(outbox.published.into_inner(), []);
    }
}

#[test]
fn a_file_the_reader_cannot_read_is_never_published() {
    let outbox = outbox(None);

    assert_eq!(
        export(Reads(Err(UnreadableExport)), &outbox, |_| {}).unwrap_err(),
        ExportProblem::FileUnreadable
    );
    assert_eq!(outbox.published.into_inner(), []);
}

#[test]
fn an_unverified_statement_is_never_published() {
    let outbox = outbox(None);
    let problem = export(Reads(Ok(faithful_copy())), &outbox, |evidence| {
        evidence.account = Evidence::NotFound;
    });

    assert_eq!(
        problem.unwrap_err(),
        ExportProblem::Blocked(vec![ExportBlocker::Disagreement(Finding::NotFound(
            StatementFact::Account
        ))])
    );
    assert_eq!(outbox.published.into_inner(), []);
}

#[test]
fn a_problem_with_the_outbox_is_reported() {
    let outbox = outbox(Some(OutboxProblem::NameTaken));

    assert_eq!(
        export(Reads(Ok(faithful_copy())), &outbox, |_| {}).unwrap_err(),
        ExportProblem::NotPublished(OutboxProblem::NameTaken)
    );
}

#[test]
fn debug_output_hides_statement_data() {
    let file = faithful_copy();
    let output = format!("{file:?} {:?}", file.transactions);

    assert!(output.contains("ExportedStatement"));
    assert!(output.contains("ExportedTransaction"));
    for hidden in ["1234", "450", "CAFE", "bank-1", "2026"] {
        assert!(!output.contains(hidden), "{hidden}");
    }
}

#[test]
fn debug_output_hides_the_name_of_a_published_file() {
    let published = export(Reads(Ok(faithful_copy())), &outbox(None), |_| {}).unwrap();
    let output = format!("{published:?}");

    assert!(output.contains("PublishedFile"));
    assert!(!output.contains("1234"));
}
