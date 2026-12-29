use std::fmt;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::Path;

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use tempfile::NamedTempFile;

const SHORTEST_PASSWORD: usize = 12;

#[derive(Clone)]
pub struct OwnerPassword {
    hash: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordProblem {
    NotChosenYet,
    FileUnusable,
    TerminalUnavailable,
    WrongPassword,
    TooShort,
    NotRepeated,
}

impl OwnerPassword {
    pub fn read(file: &Path) -> Result<Self, PasswordProblem> {
        let hash = fs::read_to_string(file).map_err(|error| match error.kind() {
            ErrorKind::NotFound => PasswordProblem::NotChosenYet,
            _ => PasswordProblem::FileUnusable,
        })?;
        PasswordHash::new(&hash).map_err(|_| PasswordProblem::FileUnusable)?;
        Ok(Self { hash })
    }

    #[must_use]
    pub fn is(&self, password: &str) -> bool {
        PasswordHash::new(&self.hash).is_ok_and(|hash| {
            Argon2::default()
                .verify_password(password.as_bytes(), &hash)
                .is_ok()
        })
    }

    fn new(password: &str) -> Result<Self, PasswordProblem> {
        if password.chars().count() < SHORTEST_PASSWORD {
            return Err(PasswordProblem::TooShort);
        }
        let hash = Argon2::default()
            .hash_password(password.as_bytes())
            .map_err(|_| PasswordProblem::FileUnusable)?;
        Ok(Self {
            hash: hash.to_string(),
        })
    }

    fn write(&self, file: &Path) -> io::Result<()> {
        let folder = file.parent().ok_or(ErrorKind::InvalidInput)?;
        let mut new = NamedTempFile::new_in(folder)?;
        new.write_all(self.hash.as_bytes())?;
        new.as_file().sync_all()?;
        new.persist(file)?;
        Ok(())
    }
}

pub fn choose_password(
    file: &Path,
    mut ask: impl FnMut(&str) -> io::Result<String>,
) -> Result<(), PasswordProblem> {
    let mut ask = |question| ask(question).map_err(|_| PasswordProblem::TerminalUnavailable);
    match OwnerPassword::read(file) {
        Ok(current) => {
            if !current.is(&ask("Current password: ")?) {
                return Err(PasswordProblem::WrongPassword);
            }
        }
        Err(PasswordProblem::NotChosenYet) => {}
        Err(problem) => return Err(problem),
    }
    let password = ask("New password, at least 12 characters: ")?;
    let chosen = OwnerPassword::new(&password)?;
    if ask("The same password again: ")? != password {
        return Err(PasswordProblem::NotRepeated);
    }
    chosen
        .write(file)
        .map_err(|_| PasswordProblem::FileUnusable)
}

impl fmt::Debug for OwnerPassword {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OwnerPassword")
            .finish_non_exhaustive()
    }
}

impl fmt::Display for PasswordProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotChosenYet => "choose a password first with: syncengine password",
            Self::FileUnusable => "the password file cannot be used",
            Self::TerminalUnavailable => "a password can only be typed in a terminal",
            Self::WrongPassword => "that is not the current password",
            Self::TooShort => "the password needs at least 12 characters",
            Self::NotRepeated => "the two passwords differ",
        })
    }
}
