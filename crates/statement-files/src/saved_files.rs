use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::UnusableFolder;
use crate::named_folder::problem_of;

#[derive(Default)]
pub struct SavedFiles {
    names: BTreeMap<PathBuf, Option<BTreeSet<OsString>>>,
}

impl SavedFiles {
    pub fn is_gone(&mut self, folder: &Path, name: &str) -> bool {
        let names = self
            .names
            .entry(folder.to_path_buf())
            .or_insert_with(|| names_in(folder));
        names
            .as_ref()
            .is_some_and(|names| !names.contains(OsStr::new(name)))
    }
}

fn names_in(folder: &Path) -> Option<BTreeSet<OsString>> {
    let names = fs::read_dir(folder).and_then(|entries| {
        let names = entries.map(|entry| entry.map(|entry| entry.file_name()));
        names.collect::<io::Result<_>>()
    });
    match names {
        Ok(names) => Some(names),
        Err(error) => (problem_of(&error) == UnusableFolder::NotFound).then(BTreeSet::new),
    }
}
