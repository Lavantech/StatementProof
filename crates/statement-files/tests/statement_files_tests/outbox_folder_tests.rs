use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;

use statementproof_application::{Outbox, OutboxProblem, PublishedFile};
use statementproof_domain::Fingerprint;
use statementproof_statement_files::OutboxFolder;
use tempfile::TempDir;

const SHA256_OF_ABC: [u8; 32] = [
    0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22, 0x23,
    0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00, 0x15, 0xad,
];

struct Owner {
    _root: TempDir,
    outbox: PathBuf,
    folder: OutboxFolder,
}

impl Owner {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let outbox = fs::canonicalize(root.path()).unwrap().join("outbox");
        Self {
            _root: root,
            folder: OutboxFolder::create(&outbox).unwrap(),
            outbox,
        }
    }

    fn publish(&self, name: &str, content: &str) -> Result<PublishedFile, OutboxProblem> {
        self.folder.publish(name, "ofx", content.as_bytes())
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.outbox)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

#[test]
fn a_published_file_is_complete_and_private() {
    let owner = Owner::new();

    let published = owner.publish("march", "abc").unwrap();

    assert_eq!(
        published,
        PublishedFile {
            folder: owner.outbox.clone(),
            name: "march-ba7816bf.ofx".to_owned(),
            fingerprint: Fingerprint::from_sha256(SHA256_OF_ABC),
        }
    );
    assert_eq!(owner.files(), ["march-ba7816bf.ofx"]);
    let path = owner.outbox.join(&published.name);
    assert_eq!(fs::read_to_string(&path).unwrap(), "abc");
    let mode = fs::metadata(path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn publishing_the_same_file_again_changes_nothing() {
    let owner = Owner::new();
    let first = owner.publish("march", "abc").unwrap();
    let path = owner.outbox.join(&first.name);
    let written = fs::metadata(&path).unwrap().modified().unwrap();

    assert_eq!(owner.publish("march", "abc").unwrap(), first);

    assert_eq!(owner.files().len(), 1);
    assert_eq!(fs::metadata(path).unwrap().modified().unwrap(), written);
}

#[test]
fn a_file_that_others_can_read_becomes_private_again() {
    let owner = Owner::new();
    let path = owner
        .outbox
        .join(owner.publish("march", "abc").unwrap().name);
    fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();

    owner.publish("march", "abc").unwrap();

    let mode = fs::metadata(path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn a_corrected_file_is_published_beside_the_first_one() {
    let owner = Owner::new();
    owner.publish("march", "abc").unwrap();
    owner.publish("march", "abd").unwrap();

    assert_eq!(owner.files().len(), 2);
}

#[test]
fn a_file_that_is_already_there_is_never_overwritten() {
    let owner = Owner::new();
    let taken = owner.outbox.join("march-ba7816bf.ofx");
    fs::write(&taken, "something else").unwrap();

    assert_eq!(
        owner.publish("march", "abc").unwrap_err(),
        OutboxProblem::NameTaken
    );
    assert_eq!(fs::read_to_string(taken).unwrap(), "something else");
}

#[test]
fn a_link_that_leads_outside_the_outbox_is_left_alone() {
    let owner = Owner::new();
    let outside = tempfile::NamedTempFile::new().unwrap();
    let link = owner.outbox.join("march-ba7816bf.ofx");
    symlink(outside.path(), &link).unwrap();

    assert_eq!(
        owner.publish("march", "abc").unwrap_err(),
        OutboxProblem::Unwritable
    );
    assert_eq!(fs::read_link(link).unwrap(), outside.path());
    assert_eq!(fs::read(outside.path()).unwrap(), b"");
}

#[test]
fn an_outbox_that_cannot_keep_its_files_is_reported() {
    let owner = Owner::new();
    owner.publish("march", "abc").unwrap();
    assert_eq!(owner.folder.keep_published_files(), Ok(()));

    fs::set_permissions(&owner.outbox, Permissions::from_mode(0o300)).unwrap();
    let refused = owner.folder.keep_published_files();
    fs::set_permissions(&owner.outbox, Permissions::from_mode(0o700)).unwrap();

    assert_eq!(refused, Err(OutboxProblem::Unwritable));
}

#[test]
fn a_failed_publication_leaves_nothing_behind() {
    let owner = Owner::new();
    fs::set_permissions(&owner.outbox, Permissions::from_mode(0o500)).unwrap();
    let refused = owner.publish("march", "abc");
    fs::set_permissions(&owner.outbox, Permissions::from_mode(0o700)).unwrap();
    assert_eq!(refused.unwrap_err(), OutboxProblem::Unwritable);

    assert_eq!(
        owner.publish("../march", "abc").unwrap_err(),
        OutboxProblem::Unwritable
    );
    assert_eq!(owner.files(), [""; 0]);
}

#[test]
fn a_new_outbox_is_private_and_starts_empty() {
    let root = tempfile::tempdir().unwrap();
    let real_root = fs::canonicalize(root.path()).unwrap();
    let outbox = real_root.join("budget/exports");

    OutboxFolder::create(&outbox).unwrap();

    for folder in [&outbox, outbox.parent().unwrap()] {
        let mode = fs::metadata(folder).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
    assert_eq!(fs::read_dir(outbox).unwrap().count(), 0);
}

#[test]
fn a_folder_that_exists_keeps_its_files_and_its_rights() {
    let root = tempfile::tempdir().unwrap();
    let outbox = fs::canonicalize(root.path()).unwrap();
    fs::write(outbox.join("notes.txt"), "mine").unwrap();
    fs::set_permissions(&outbox, Permissions::from_mode(0o750)).unwrap();

    OutboxFolder::create(&outbox).unwrap();

    assert_eq!(
        fs::read_to_string(outbox.join("notes.txt")).unwrap(),
        "mine"
    );
    let mode = fs::metadata(outbox).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o750);
}

#[test]
fn a_folder_that_cannot_hold_files_is_refused_at_once() {
    let root = tempfile::tempdir().unwrap();
    let real_root = fs::canonicalize(root.path()).unwrap();
    let [locked, file, link] = ["locked", "file", "link"].map(|name| real_root.join(name));
    fs::create_dir(&locked).unwrap();
    fs::write(&file, "").unwrap();
    symlink(&locked, &link).unwrap();
    fs::set_permissions(&locked, Permissions::from_mode(0o500)).unwrap();

    for folder in [&locked, &locked.join("new"), &file, &file.join("new")] {
        assert!(OutboxFolder::create(folder).is_err(), "{folder:?}");
    }

    fs::set_permissions(&locked, Permissions::from_mode(0o700)).unwrap();
    assert!(OutboxFolder::create(&link).is_err());
    assert!(OutboxFolder::open(&link).is_err());
    assert!(OutboxFolder::open(&real_root.join("missing")).is_err());
    assert!(OutboxFolder::open(&locked).is_ok());
}
