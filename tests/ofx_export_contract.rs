#[path = "../crates/pdf-statements/tests/support/mod.rs"]
mod support;

use std::collections::BTreeMap;
use std::fs;

use support::statement_pdf;
use syncengine_application::{
    ExportBlocker, ExportProblem, ExportTools, Finding, MissingPostingDates, PublishedFile,
    StatementReaders, export_statement, take_in_statements,
};
use syncengine_csv_statements::CsvStatementReader;
use syncengine_ofx_export::{OfxReader, OfxWriter};
use syncengine_pdf_statements::PdfStatementReader;
use syncengine_statement_files::{DeclaredFolders, Workspaces};
use tempfile::TempDir;

const PDF: &str = "\
Statement period: Nov 15, 2026 – Dec 14, 2026
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
$100.00|$1,009.50|$10.00
Trans date|Post date|Description|Amount (CAD)
Nov 16|Nov 17|SYNTHETIC CAFE|$4.75
Nov 16|Nov 17|SYNTHETIC CAFE|$4.75
Dec 1|Dec 2|SYNTHETIC HOTEL|$1,000.05
Dec 3|Dec 3|Payment – thank you|–$100.05";
const WITHOUT_IDS: &str = "\
Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)
2026-11-16,2026-11-17,SYNTHETIC CAFE,4.75,
2026-11-16,2026-11-17,SYNTHETIC CAFE,4.75,
2026-12-01,2026-12-02,SYNTHETIC HOTEL,1000.05,
2026-12-03,2026-12-03,Payment - thank you,,100.05
";
const WITH_IDS: &str = "\
Transaction ID,Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)
A-1,2026-11-16,2026-11-17,SYNTHETIC CAFE,4.75,
A-2,2026-11-16,2026-11-17,SYNTHETIC CAFE,4.75,
A-3,2026-12-01,2026-12-02,SYNTHETIC HOTEL,1000.05,
A-4,2026-12-03,2026-12-03,Payment - thank you,,100.05
";

struct Owner {
    root: TempDir,
}

impl Owner {
    fn with_statement(csv: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        for folder in ["statements", "outbox"] {
            fs::create_dir(root.path().join(folder)).unwrap();
        }
        fs::write(root.path().join("statements/december.csv"), csv).unwrap();
        fs::write(
            root.path().join("statements/december.pdf"),
            statement_pdf(&[PDF]),
        )
        .unwrap();
        Self { root }
    }

    fn export(&self) -> Result<PublishedFile, ExportProblem> {
        let folders = DeclaredFolders {
            statements: vec![self.root.path().join("statements")],
            outbox: self.root.path().join("outbox"),
        };
        let workspaces = Workspaces::open(&BTreeMap::from([("home".to_owned(), folders)])).unwrap();
        let workspace = workspaces.get("home").unwrap();
        let readers = StatementReaders {
            detectors: &[&CsvStatementReader, &PdfStatementReader],
            csv: &CsvStatementReader,
            pdf: &PdfStatementReader,
        };
        let intake =
            take_in_statements(workspace.statements(), &readers, &BTreeMap::new()).unwrap();
        let sources = &intake.groups[0].sources;
        let statement = sources.iter().find_map(|source| source.content.statement());
        let evidence = sources.iter().find_map(|source| source.content.evidence());
        let tools = ExportTools {
            writer: &OfxWriter,
            reader: &OfxReader,
            outbox: workspace.outbox(),
        };
        export_statement(
            statement.unwrap(),
            evidence.unwrap(),
            MissingPostingDates::BlockExport,
            &tools,
        )
    }

    fn outbox(&self) -> Vec<String> {
        fs::read_dir(self.root.path().join("outbox"))
            .unwrap()
            .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
            .collect()
    }
}

#[test]
fn a_csv_that_agrees_with_its_pdf_becomes_one_ofx_file() {
    let owner = Owner::with_statement(WITHOUT_IDS);

    let first = owner.export().unwrap();
    let again = owner.export().unwrap();

    assert!(first == again);
    assert!(first.name.starts_with("card-1234-2026-12-14-"));
    assert!(first.name.ends_with(".ofx"));
    let files = owner.outbox();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].matches("<TRNAMT>-4.75</TRNAMT>").count(), 2);
    assert_eq!(files[0].matches("<TRNAMT>-1000.05</TRNAMT>").count(), 1);
    assert_eq!(files[0].matches("<TRNAMT>100.05</TRNAMT>").count(), 1);
    assert!(files[0].contains("<BALAMT>-1009.50</BALAMT>"));
    assert!(!files[0].contains("FITID"));
}

#[test]
fn the_banks_own_ids_reach_the_ofx_file() {
    let owner = Owner::with_statement(WITH_IDS);

    owner.export().unwrap();

    let file = &owner.outbox()[0];
    for id in ["A-1", "A-2", "A-3", "A-4"] {
        assert_eq!(file.matches(&format!("<FITID>{id}</FITID>")).count(), 1);
    }
}

#[test]
fn a_csv_that_disagrees_with_its_pdf_leaves_the_outbox_empty() {
    let owner = Owner::with_statement(&WITHOUT_IDS.replace("1000.05", "1000.06"));

    let ExportProblem::Blocked(blockers) = owner.export().unwrap_err() else {
        panic!("the statement should be blocked");
    };

    assert!(blockers.contains(&ExportBlocker::Disagreement(Finding::BalanceChangeDiffers)));
    assert_eq!(owner.outbox(), [""; 0]);
}
