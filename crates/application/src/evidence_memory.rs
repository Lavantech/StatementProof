use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use statementproof_domain::Fingerprint;

use crate::{EvidenceProblem, StatementEvidence};

pub(crate) type EvidenceReading = Result<Arc<StatementEvidence>, EvidenceProblem>;

#[derive(Debug, Default)]
pub struct EvidenceMemory {
    readings: Mutex<BTreeMap<Fingerprint, EvidenceReading>>,
}

impl EvidenceMemory {
    pub(crate) fn recall(
        &self,
        fingerprint: Fingerprint,
        read: impl FnOnce() -> Result<StatementEvidence, EvidenceProblem>,
    ) -> EvidenceReading {
        let earlier = self.readings().get(&fingerprint).cloned();
        earlier.unwrap_or_else(|| {
            let reading = read().map(Arc::new);
            if !reading.as_ref().is_err_and(can_change) {
                self.readings().insert(fingerprint, reading.clone());
            }
            reading
        })
    }

    pub(crate) fn forget_unless(&self, is_present: impl Fn(&Fingerprint) -> bool) {
        self.readings()
            .retain(|fingerprint, _| is_present(fingerprint));
    }

    fn readings(&self) -> MutexGuard<'_, BTreeMap<Fingerprint, EvidenceReading>> {
        self.readings.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn can_change(problem: &EvidenceProblem) -> bool {
    matches!(
        problem,
        EvidenceProblem::TookTooLong
            | EvidenceProblem::TextRecognitionMissing
            | EvidenceProblem::ScanWaiting
    )
}
