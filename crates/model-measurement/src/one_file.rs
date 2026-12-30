use std::path::PathBuf;

use statementproof_application::{
    Document, FileListing, FileProblem, StatementFile, StatementSource, TooManyFiles,
};
use statementproof_domain::Fingerprint;

pub(crate) const FINGERPRINT_OF_THE_FILE: [u8; 32] = [0; 32];

pub(crate) struct OneFile {
    pub(crate) bytes: Vec<u8>,
}

impl StatementSource for OneFile {
    fn list(&self) -> Result<FileListing, TooManyFiles> {
        Ok(FileListing {
            files: vec![StatementFile::new(PathBuf::new(), PathBuf::new())],
            ..FileListing::default()
        })
    }

    fn read(&self, _: &StatementFile) -> Result<Document, FileProblem> {
        Ok(Document {
            fingerprint: Fingerprint::from_sha256(FINGERPRINT_OF_THE_FILE),
            bytes: self.bytes.clone(),
        })
    }
}
