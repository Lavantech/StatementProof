use std::collections::BTreeSet;
use std::sync::Barrier;
use std::thread;

use statementproof_application::ExportScope::NewAndCorrected;
use statementproof_local_workspace::{Configuration, LocalWorkspace};

use crate::bank_files::BankFiles;
use crate::file_names::file_names;
use crate::made_up_assistant::read_everything;
use crate::mood::Mood;

const PROGRAMS: usize = 3;
const MONTHS: usize = 4;
const ROUNDS: usize = 5;

fn process_and_export(configuration: &Configuration, start: &Barrier) -> BTreeSet<String> {
    start.wait();
    let workspace = LocalWorkspace::open(configuration.clone()).unwrap();

    read_everything(Mood::Careful, &workspace);
    workspace.process().unwrap();

    let recorded = workspace.statements(&BTreeSet::new()).unwrap();
    let exports = workspace.export(NewAndCorrected, &recorded, &BTreeSet::new());
    let files = exports
        .unwrap()
        .into_iter()
        .map(|export| export.result.unwrap().file.name);
    files.collect()
}

#[test]
fn programs_that_share_a_workspace_name_every_file_between_them() {
    for _ in 0..ROUNDS {
        let files = BankFiles::new();
        for month in 0..MONTHS {
            files.add_month(month);
        }
        let configuration = Configuration::parse(&files.settings("")).unwrap();
        let start = Barrier::new(PROGRAMS);

        let named: BTreeSet<String> = thread::scope(|scope| {
            let program = || process_and_export(&configuration, &start);
            let programs: Vec<_> = (0..PROGRAMS).map(|_| scope.spawn(program)).collect();
            let named = programs.into_iter().map(|program| program.join().unwrap());
            named.flatten().collect()
        });

        assert_eq!(named.len(), MONTHS);
        assert_eq!(Vec::from_iter(named), file_names(&files.folder("outbox")));
    }
}
