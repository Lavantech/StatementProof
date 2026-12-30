use std::io::{self, Write};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};

use statementproof_application::{JobId, JobProblem};

use crate::JobFailure;

#[derive(Debug)]
pub(crate) struct BackgroundJob {
    pub(crate) id: JobId,
    pub(crate) was_awaited: bool,
    thread: JoinHandle<()>,
    failure: Arc<OnceLock<JobFailure>>,
}

impl BackgroundJob {
    pub(crate) fn start(
        id: JobId,
        work: impl FnOnce(&JobId) -> Result<(), JobProblem> + Send + 'static,
    ) -> Self {
        let failure = Arc::new(OnceLock::new());
        let reported = Arc::clone(&failure);
        let job = id.clone();
        let thread = thread::spawn(move || {
            if let Err(problem) = work(&job) {
                reported.get_or_init(|| JobFailure::from(problem));
                drop(writeln!(
                    io::stderr(),
                    "statementproof: a job stopped: {problem:?}"
                ));
            }
        });
        Self {
            id,
            was_awaited: false,
            thread,
            failure,
        }
    }

    pub(crate) fn running(&self) -> Option<&JobId> {
        (!self.thread.is_finished()).then_some(&self.id)
    }

    pub(crate) fn failure(&self) -> JobFailure {
        self.failure.get().copied().unwrap_or(JobFailure::Internal)
    }
}
