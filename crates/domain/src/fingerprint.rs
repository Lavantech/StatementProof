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

    #[must_use]
    pub fn from_hex(written: &str) -> Option<Self> {
        let mut sha256 = [0; SHA256_BYTES];
        let is_complete = base16ct::lower::decode(written, &mut sha256)
            .is_ok_and(|decoded| decoded.len() == SHA256_BYTES);
        is_complete.then_some(Self { sha256 })
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&base16ct::lower::encode_string(&self.sha256))
    }
}
