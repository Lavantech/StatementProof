use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use statementproof_application::{
    AssessmentRules, EvidenceMemory, ExportFormat, ExportScope, ItemResult, MissingPostingDates,
    PrintedPage, ProposalReader, ProposedTransaction, StatementExport, StatementHistory,
    StatementIntake, export_statements, process_statements, record_reading, take_in_statements,
    unread_pages,
};
use statementproof_export_files::OfxCsvXlsx;
use statementproof_pdf_statements::PdfStatementReader;
use statementproof_statement_files::{StatementFolders, Workspace};
use statementproof_workspace_store::{Retention, WorkspaceStore};

use statementproof_made_up_statements::draw_pages;

use crate::careful_reader::read_carefully;

pub(crate) struct Processor {
    root: PathBuf,
    workspace: Workspace,
}

impl Processor {
    pub(crate) fn in_folder(root: &Path) -> Self {
        let folder = |name| {
            let folder = root.join(name);
            fs::create_dir_all(&folder).unwrap();
            folder
        };
        let statements = [folder("statements")];
        let workspace = Workspace::open(&statements, Some(&folder("outbox")), &folder("state"));
        Self {
            root: root.to_path_buf(),
            workspace: workspace.unwrap(),
        }
    }

    pub(crate) fn add(&self, name: &str, pages: &[&str]) {
        self.write(&format!("{name}.pdf"), &draw_pages(pages));
    }

    pub(crate) fn write(&self, name: &str, content: &[u8]) {
        fs::write(self.root.join("statements").join(name), content).unwrap();
    }

    pub(crate) fn store(&self) -> WorkspaceStore {
        WorkspaceStore::open(self.workspace.state(), Retention::Persistent).unwrap()
    }

    pub(crate) fn take_in(&self) -> StatementIntake {
        take_in_statements(
            &StatementFolders::open(self.workspace.statements(), BTreeSet::new()),
            &PdfStatementReader,
            &EvidenceMemory::default(),
            &self.store().recorded_pdfs().unwrap(),
        )
        .unwrap()
    }

    pub(crate) fn process(&self) -> Vec<ItemResult> {
        self.process_with(&read_carefully)
    }

    pub(crate) fn process_with(
        &self,
        read: &dyn Fn(&PrintedPage) -> Vec<ProposedTransaction>,
    ) -> Vec<ItemResult> {
        self.process_through(&PdfStatementReader, read)
    }

    pub(crate) fn process_through(
        &self,
        proposals: &dyn ProposalReader,
        read: &dyn Fn(&PrintedPage) -> Vec<ProposedTransaction>,
    ) -> Vec<ItemResult> {
        let mut store = self.store();
        let rules = AssessmentRules {
            missing_posting_dates: MissingPostingDates::BlockExport,
            proposals,
        };
        let intake = self.take_in();
        for unread in unread_pages(&intake.statements, &rules, &store).unwrap() {
            let _is_accepted =
                record_reading(&unread, &read(unread.page), false, &mut store).is_ok();
        }
        let review = process_statements(intake, &rules, &mut store).unwrap();
        let items = review.items.into_iter();
        items.map(|item| item.assessment.result).collect()
    }

    pub(crate) fn export(&self, scope: ExportScope) -> Vec<StatementExport> {
        self.export_as(ExportFormat::Ofx, scope)
    }

    pub(crate) fn export_as(
        &self,
        format: ExportFormat,
        scope: ExportScope,
    ) -> Vec<StatementExport> {
        let mut store = self.store();
        export_statements(
            scope,
            &store.statements().unwrap(),
            &mut store,
            &[format].into(),
            &OfxCsvXlsx,
            self.workspace.outbox().unwrap(),
        )
    }

    pub(crate) fn outbox(&self) -> Vec<String> {
        let files = self.outbox_files().into_iter();
        files.map(|file| String::from_utf8(file).unwrap()).collect()
    }

    pub(crate) fn outbox_files(&self) -> Vec<Vec<u8>> {
        let folder = fs::read_dir(self.root.join("outbox")).unwrap();
        let mut files: Vec<Vec<u8>> = folder
            .map(|entry| fs::read(entry.unwrap().path()).unwrap())
            .collect();
        files.sort();
        files
    }
}
