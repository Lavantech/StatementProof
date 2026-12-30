use std::fmt;

use statementproof_domain::Fingerprint;

pub trait Outbox {
    fn publish(
        &self,
        name: &str,
        extension: &str,
        content: &[u8],
    ) -> Result<PublishedFile, OutboxProblem>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutboxProblem {
    NameTaken,
    Unwritable,
}

#[derive(Clone, PartialEq, Eq)]
pub struct PublishedFile {
    pub name: String,
    pub fingerprint: Fingerprint,
}

impl fmt::Debug for PublishedFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PublishedFile")
            .field("fingerprint", &self.fingerprint)
            .finish_non_exhaustive()
    }
}
