use std::io::{self, ErrorKind, Write};
use std::path::Path;

use tempfile::NamedTempFile;

pub fn write_private_file(file: &Path, content: &str) -> io::Result<()> {
    prepare(file, content)?.persist(file)?;
    Ok(())
}

pub fn create_private_file(file: &Path, content: &str) -> io::Result<()> {
    prepare(file, content)?.persist_noclobber(file)?;
    Ok(())
}

fn prepare(file: &Path, content: &str) -> io::Result<NamedTempFile> {
    let folder = file.parent().ok_or(ErrorKind::InvalidInput)?;
    let mut new = NamedTempFile::new_in(folder)?;
    new.write_all(content.as_bytes())?;
    new.as_file().sync_all()?;
    Ok(new)
}
