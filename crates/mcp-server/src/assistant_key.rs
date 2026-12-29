use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use base16ct::lower;
use sha2::{Digest, Sha256};
use statementproof_local_processor::write_private_file;

const KEY_BYTES: usize = 32;

#[derive(Clone)]
pub struct AssistantKey {
    hash: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyProblem {
    NotMadeYet,
    FileUnusable,
    NoRandomNumbers,
}

impl AssistantKey {
    pub fn read(file: &Path) -> Result<Self, KeyProblem> {
        let hash = fs::read_to_string(file).map_err(|error| match error.kind() {
            ErrorKind::NotFound => KeyProblem::NotMadeYet,
            _ => KeyProblem::FileUnusable,
        })?;
        let is_a_hash = lower::decode_vec(&hash).is_ok_and(|hash| hash.len() == KEY_BYTES);
        if !is_a_hash {
            return Err(KeyProblem::FileUnusable);
        }
        Ok(Self { hash })
    }

    #[must_use]
    pub fn is(&self, key: &str) -> bool {
        self.hash == hash_of(key)
    }
}

pub fn make_assistant_key(file: &Path) -> Result<String, KeyProblem> {
    let mut random = [0; KEY_BYTES];
    getrandom::fill(&mut random).map_err(|_| KeyProblem::NoRandomNumbers)?;
    let key = lower::encode_string(&random);
    write_private_file(file, &hash_of(&key)).map_err(|_| KeyProblem::FileUnusable)?;
    Ok(key)
}

fn hash_of(key: &str) -> String {
    lower::encode_string(&Sha256::digest(key))
}

impl fmt::Debug for AssistantKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AssistantKey")
            .finish_non_exhaustive()
    }
}

impl fmt::Display for KeyProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotMadeYet => "make a key first with: statementproof assistant-key",
            Self::FileUnusable => "the key file of the assistant cannot be used",
            Self::NoRandomNumbers => "this computer gave no random numbers for a key",
        })
    }
}
