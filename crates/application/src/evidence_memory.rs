use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use statementproof_domain::Fingerprint;

use crate::{EvidenceProblem, StatementEvidence};

type Reading = Result<StatementEvidence, EvidenceProblem>;

#[derive(Debug, Default)]
pub struct EvidenceMemory {
    readings: Mutex<BTreeMap<Fingerprint, Reading>>,
}

impl EvidenceMemory {
    pub(crate) fn recall(
        &self,
        fingerprint: Fingerprint,
        read: impl FnOnce() -> Reading,
    ) -> Reading {
        let earlier = self.readings().get(&fingerprint).cloned();
        earlier.unwrap_or_else(|| {
            let reading = read();
            if reading != Err(EvidenceProblem::TookTooLong) {
                self.readings().insert(fingerprint, reading.clone());
            }
            reading
        })
    }

    pub(crate) fn forget_unless(&self, is_present: impl Fn(&Fingerprint) -> bool) {
        self.readings()
            .retain(|fingerprint, _| is_present(fingerprint));
    }

    fn readings(&self) -> MutexGuard<'_, BTreeMap<Fingerprint, Reading>> {
        self.readings.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
