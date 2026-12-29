use sha2::{Digest, Sha256};
use statementproof_domain::Fingerprint;

pub(crate) fn fingerprint(content: &[u8]) -> Fingerprint {
    Fingerprint::from_sha256(Sha256::digest(content).into())
}
