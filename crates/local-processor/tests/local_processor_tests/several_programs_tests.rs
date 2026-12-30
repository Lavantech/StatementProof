use std::collections::BTreeSet;
use std::sync::Barrier;
use std::thread;
use std::time::Duration;

use statementproof_application::ExportScope::NewAndCorrected;
use statementproof_local_processor::{Configuration, JobState, LocalProcessor};

use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::file_names::file_names;

const PROGRAMS: usize = 3;
const MONTHS: usize = 4;
const ROUNDS: usize = 5;
const LONGEST_JOB: Duration = Duration::from_secs(20);

fn process_and_export(configuration: &Configuration, start: &Barrier) -> BTreeSet<String> {
    start.wait();
    let processor = LocalProcessor::open(configuration).unwrap();
    let workspace = &processor.workspaces()["home"];

    let job = workspace.process_within(LONGEST_JOB).unwrap();
    assert_eq!((job.state, job.stopped_by), (JobState::Finished, None));

    let exports = workspace.export(NewAndCorrected, &BTreeSet::new()).unwrap();
    let files = exports
        .into_iter()
        .map(|export| export.result.unwrap().file.name);
    files.collect()
}

#[test]
fn programs_that_share_a_workspace_name_every_file_between_them() {
    let ollama = FakeOllama::start(Mood::Right);
    for _ in 0..ROUNDS {
        let files = BankFiles::new(&["home"]);
        for month in 0..MONTHS {
            files.add_month("home", month);
        }
        let configuration =
            Configuration::parse(&files.settings("home", &ollama.settings())).unwrap();
        let start = Barrier::new(PROGRAMS);

        let named: BTreeSet<String> = thread::scope(|scope| {
            let program = || process_and_export(&configuration, &start);
            let programs: Vec<_> = (0..PROGRAMS).map(|_| scope.spawn(program)).collect();
            let named = programs.into_iter().map(|program| program.join().unwrap());
            named.flatten().collect()
        });

        assert_eq!(named.len(), MONTHS);
        assert_eq!(
            Vec::from_iter(named),
            file_names(&files.folder("home", "outbox"))
        );
    }
}
