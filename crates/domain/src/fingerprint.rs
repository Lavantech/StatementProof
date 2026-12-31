use std::fmt;

const SHA256_BYTES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fingerprint {
    sha256: [u8; SHA256_BYTES],
}

impl Fingerprint {
    #[must_use]
    pub fn from_sha256(sha256: [u8; SHA256_BYTES]) -> Self {
        Self { sha256 }
    }

    #[must_use]
    pub fn sha256(&self) -> &[u8; SHA256_BYTES] {
        &self.sha256
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&base16ct::lower::encode_string(&self.sha256))
    }
}
