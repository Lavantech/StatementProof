use std::path::PathBuf;

use statementproof_domain::{Fingerprint, private_debug};

pub trait Outbox: Sync {
    fn publish(
        &self,
        name: &str,
        extension: &str,
        content: &[u8],
    ) -> Result<PublishedFile, OutboxProblem>;

    fn keep_published_files(&self) -> Result<(), OutboxProblem>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutboxProblem {
    NameTaken,
    Unwritable,
}

#[derive(Clone, PartialEq, Eq)]
pub struct PublishedFile {
    pub folder: PathBuf,
    pub name: String,
    pub fingerprint: Fingerprint,
}

private_debug!(PublishedFile { fingerprint });
