use std::sync::Barrier;
use std::thread;

use statementproof_application::ProposalStore;

use crate::exports::export;
use crate::state::{State, cafe, key, pdf, record, refund, statement};

const PROGRAMS: usize = 4;
const ROUNDS: usize = 25;

fn at_once<T: Send>(work: impl Fn() -> T + Sync) -> Vec<T> {
    let start = Barrier::new(PROGRAMS);
    let program = || {
        start.wait();
        work()
    };
    thread::scope(|scope| {
        let programs: Vec<_> = (0..PROGRAMS).map(|_| scope.spawn(program)).collect();
        let results = programs.into_iter().map(|program| program.join().unwrap());
        results.collect()
    })
}

#[test]
fn programs_that_record_exports_at_once_wait_for_each_other() {
    let state = State::new();
    record(
        &mut state.open(),
        &statement(key("1234", 3), vec![cafe(), refund()]),
    );

    let recorded = at_once(|| {
        let mut store = state.open();
        let mut exports = (0..ROUNDS).map(|_| export(&mut store, 1, &[0, 1]));
        exports.try_for_each(|recorded| recorded)
    });

    assert_eq!(recorded, [Ok(()); PROGRAMS]);
    assert_eq!(
        state.count("exports"),
        i64::try_from(PROGRAMS * ROUNDS).unwrap()
    );
}

#[test]
fn programs_that_open_a_new_workspace_at_once_all_can_use_it() {
    for _ in 0..ROUNDS {
        let state = State::new();

        let discarded = at_once(|| state.open().discard_proposals(&pdf(1)));

        assert_eq!(discarded, [Ok(()); PROGRAMS]);
    }
}
