use std::collections::BTreeMap;
use std::fs;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use statementproof_application::{
    AssessmentRules, EvidenceMemory, ExportFormat, ExportReader, ExportScope, ExportWriter,
    FormatTools, ItemOutcome, Job, JobProgress, JobStore, MissingPostingDates, StatementExport,
    StatementIntake, StatementReaders, export_statements, run_job, start_job, take_in_statements,
};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_csv_xlsx_export::{CsvReader, CsvWriter, XlsxReader, XlsxWriter};
use statementproof_ofx_export::{OfxReader, OfxWriter};
use statementproof_pdf_statements::PdfStatementReader;
use statementproof_statement_files::{DeclaredFolders, Workspace, Workspaces};
use statementproof_workspace_store::{Retention, WorkspaceStore};

use statementproof_pdf_drawing::draw_pages;

const WORKSPACE: &str = "home";

pub(crate) struct Processor {
    root: PathBuf,
    workspaces: Workspaces,
}

impl Processor {
    pub(crate) fn in_folder(root: &Path) -> Self {
        let folder = |name| {
            let folder = root.join(name);
            fs::create_dir_all(&folder).unwrap();
            folder
        };
        let folders = DeclaredFolders {
            statements: vec![folder("statements")],
            outbox: folder("outbox"),
            state: folder("state"),
        };
        let declared = BTreeMap::from([(WORKSPACE.to_owned(), folders)]);
        Self {
            root: root.to_path_buf(),
            workspaces: Workspaces::open(&declared).unwrap(),
        }
    }

    pub(crate) fn add(&self, name: &str, csv: &str, pdf: &str) {
        self.add_csv(name, csv);
        self.add_pdf(name, pdf);
    }

    pub(crate) fn add_csv(&self, name: &str, csv: &str) {
        let file = self.root.join("statements").join(format!("{name}.csv"));
        fs::write(file, csv).unwrap();
    }

    pub(crate) fn add_pdf(&self, name: &str, pdf: &str) {
        let file = self.root.join("statements").join(format!("{name}.pdf"));
        fs::write(file, draw_pages(&[pdf])).unwrap();
    }

    fn workspace(&self) -> &Workspace {
        self.workspaces.get(WORKSPACE).unwrap()
    }

    pub(crate) fn store(&self) -> WorkspaceStore {
        WorkspaceStore::open(self.workspace().state(), Retention::Persistent).unwrap()
    }

    pub(crate) fn take_in(&self) -> StatementIntake {
        let readers = StatementReaders {
            detectors: &[&CsvStatementReader, &PdfStatementReader],
            csv: &CsvStatementReader,
            pdf: &PdfStatementReader,
            already_read: &EvidenceMemory::default(),
        };
        take_in_statements(self.workspace().statements(), &readers, &BTreeMap::new()).unwrap()
    }

    pub(crate) fn run(
        &self,
        job: &Job,
        on_progress: &mut dyn FnMut(JobProgress) -> ControlFlow<()>,
    ) {
        run_job(
            &job.id,
            &self.take_in(),
            &AssessmentRules {
                missing_posting_dates: MissingPostingDates::BlockExport,
                proposals: &PdfStatementReader,
                ai: None,
            },
            &mut self.store(),
            on_progress,
        )
        .unwrap()
        .continue_value()
        .unwrap();
    }

    pub(crate) fn process(&self) -> Vec<Option<ItemOutcome>> {
        start_job(&self.take_in(), &mut self.store()).unwrap();
        let job = self.latest_job();
        self.run(&job, &mut |_| ControlFlow::Continue(()));
        self.outcomes()
    }

    pub(crate) fn latest_job(&self) -> Job {
        self.store().latest_job().unwrap().unwrap()
    }

    pub(crate) fn outcomes(&self) -> Vec<Option<ItemOutcome>> {
        let items = self.latest_job().items.into_iter();
        items.map(|item| item.outcome).collect()
    }

    pub(crate) fn export(&self, scope: ExportScope) -> Vec<StatementExport> {
        self.export_as(ExportFormat::Ofx, scope)
    }

    pub(crate) fn export_as(
        &self,
        format: ExportFormat,
        scope: ExportScope,
    ) -> Vec<StatementExport> {
        let (writer, reader): (&dyn ExportWriter, &dyn ExportReader) = match format {
            ExportFormat::Ofx => (&OfxWriter, &OfxReader),
            ExportFormat::Csv => (&CsvWriter, &CsvReader),
            ExportFormat::Xlsx => (&XlsxWriter, &XlsxReader),
        };
        let tools = FormatTools {
            format,
            writer,
            reader,
        };
        let outbox = self.workspace().outbox();
        export_statements(scope, &mut self.store(), &[tools], outbox).unwrap()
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
