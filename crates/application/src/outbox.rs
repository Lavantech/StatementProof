use statementproof_domain::{Fingerprint, private_debug};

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

private_debug!(PublishedFile { fingerprint });
