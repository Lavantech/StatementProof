#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fingerprint {
    sha256: [u8; 32],
}

impl Fingerprint {
    #[must_use]
    pub fn from_sha256(sha256: [u8; 32]) -> Self {
        Self { sha256 }
    }

    #[must_use]
    pub fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }
}
