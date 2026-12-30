use std::collections::BTreeMap;
use std::fs::{self, File, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use statementproof_application::{
    FileListing, FileProblem, RefusedFile, StatementFile, StatementSource, TooManyFiles,
};
use statementproof_domain::Fingerprint;
use statementproof_statement_files::{DeclaredFolders, WorkspaceFolders, Workspaces};
use tempfile::TempDir;

const SHA256_OF_ABC: [u8; 32] = [
    0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22, 0x23,
    0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00, 0x15, 0xad,
];
const LARGEST_FILE: u64 = 20 * 1024 * 1024;
const LONGEST_RACE: Duration = Duration::from_secs(30);

struct Owner {
    root: TempDir,
    inbox: PathBuf,
}

fn statements(workspaces: &Workspaces) -> &WorkspaceFolders {
    workspaces.get("personal").unwrap().statements()
}

impl Owner {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let inbox = root.path().join("inbox");
        fs::create_dir(&inbox).unwrap();
        fs::create_dir(root.path().join("outbox")).unwrap();
        fs::create_dir(root.path().join("state")).unwrap();
        Self { root, inbox }
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.inbox.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn workspaces(&self) -> Workspaces {
        Workspaces::open(&BTreeMap::from([(
            "personal".to_owned(),
            DeclaredFolders {
                statements: vec![self.inbox.clone()],
                outbox: self.root.path().join("outbox"),
                state: self.root.path().join("state"),
            },
        )]))
        .unwrap()
    }

    fn list(&self) -> FileListing {
        let mut listing = statements(&self.workspaces()).list().unwrap();
        listing.files.sort();
        listing.refused.sort_by(|a, b| a.file.cmp(&b.file));
        listing
    }

    fn read(&self, path: impl AsRef<Path>) -> Result<Vec<u8>, FileProblem> {
        statements(&self.workspaces())
            .read(&self.file(path))
            .map(|document| document.bytes)
    }

    fn file(&self, path: impl AsRef<Path>) -> StatementFile {
        StatementFile::new(self.inbox.clone(), path.as_ref().to_path_buf())
    }

    fn refused(&self, path: &str, problem: FileProblem) -> RefusedFile {
        RefusedFile {
            file: self.file(path),
            problem,
        }
    }
}

#[test]
fn pdf_files_are_found_in_subfolders() {
    let owner = Owner::new();
    for path in ["march.pdf", "2026/card/APRIL.PDF", "2026/may.Pdf"] {
        owner.write(path, "synthetic");
    }

    assert_eq!(
        owner.list().files,
        ["2026/card/APRIL.PDF", "2026/may.Pdf", "march.pdf"].map(|path| owner.file(path))
    );
}

#[test]
fn files_that_are_not_a_pdf_are_counted_and_not_listed() {
    let owner = Owner::new();
    for path in ["notes.txt", "photo.jpg", "march.csv", "april.xlsx", "pdf"] {
        owner.write(path, "synthetic");
    }
    let _socket = UnixListener::bind(owner.inbox.join("s.pdf")).unwrap();

    assert_eq!(
        owner.list(),
        FileListing {
            other_files: 6,
            ..FileListing::default()
        }
    );
}

#[test]
fn hidden_files_and_folders_are_ignored() {
    let owner = Owner::new();
    for path in [".DS_Store", "._march.pdf", ".hidden/april.pdf"] {
        owner.write(path, "synthetic");
    }

    assert_eq!(owner.list(), FileListing::default());
}

#[test]
fn a_path_that_leaves_the_folder_is_refused() {
    let owner = Owner::new();
    owner.write("card/march.pdf", "inside");
    let secret = owner.root.path().join("secret.pdf");
    fs::write(&secret, "outside").unwrap();

    for escape in [
        "../secret.pdf",
        "card/../../secret.pdf",
        "../inbox/card/march.pdf",
    ] {
        assert_eq!(
            owner.read(escape),
            Err(FileProblem::OutsideFolder),
            "{escape}"
        );
    }
    assert_eq!(owner.read(&secret), Err(FileProblem::OutsideFolder));
    assert_eq!(owner.read("card/../card/march.pdf").unwrap(), b"inside");
}

#[test]
fn a_link_that_leaves_the_folder_is_refused() {
    let owner = Owner::new();
    let root = owner.root.path();
    fs::create_dir(root.join("private")).unwrap();
    fs::write(root.join("private/secret.pdf"), "outside").unwrap();
    symlink("../private/secret.pdf", owner.inbox.join("relative.pdf")).unwrap();
    symlink(
        root.join("private/secret.pdf"),
        owner.inbox.join("absolute.pdf"),
    )
    .unwrap();
    symlink("../private", owner.inbox.join("folder")).unwrap();
    symlink("folder/secret.pdf", owner.inbox.join("twice.pdf")).unwrap();

    assert_eq!(
        owner.list(),
        FileListing {
            refused: ["absolute.pdf", "folder", "relative.pdf", "twice.pdf"]
                .map(|path| owner.refused(path, FileProblem::OutsideFolder))
                .to_vec(),
            ..FileListing::default()
        }
    );
    for link in [
        "relative.pdf",
        "absolute.pdf",
        "twice.pdf",
        "folder/secret.pdf",
    ] {
        assert_eq!(owner.read(link), Err(FileProblem::OutsideFolder), "{link}");
    }
}

#[test]
fn a_file_swapped_for_an_outside_link_after_listing_is_refused() {
    let owner = Owner::new();
    owner.write("march.pdf", "inside");
    fs::write(owner.root.path().join("secret.pdf"), "outside").unwrap();
    let workspaces = owner.workspaces();
    let personal = statements(&workspaces);
    let listed = personal.list().unwrap().files.remove(0);

    fs::remove_file(owner.inbox.join("march.pdf")).unwrap();
    symlink("../secret.pdf", owner.inbox.join("march.pdf")).unwrap();

    assert_eq!(
        personal.read(&listed).unwrap_err(),
        FileProblem::OutsideFolder
    );
}

#[test]
fn a_file_swapped_for_an_outside_link_during_reading_never_leaks() {
    let owner = Owner::new();
    owner.write("march.pdf", "inside");
    let march = owner.inbox.join("march.pdf");
    let staged = owner.root.path().join("staged");
    let secret = owner.root.path().join("secret.pdf");
    fs::write(&secret, "outside").unwrap();
    let workspaces = owner.workspaces();
    let personal = statements(&workspaces);
    let file = owner.file("march.pdf");
    let is_done = AtomicBool::new(false);

    let (inside, refused) = thread::scope(|scope| {
        scope.spawn(|| {
            while !is_done.load(Ordering::Relaxed) {
                symlink(&secret, &staged).unwrap();
                fs::rename(&staged, &march).unwrap();
                fs::write(&staged, "inside").unwrap();
                fs::rename(&staged, &march).unwrap();
            }
        });
        let mut counts = (0, 0);
        let started = Instant::now();
        while counts.0.min(counts.1) < 2_000 && started.elapsed() < LONGEST_RACE {
            match personal.read(&file) {
                Ok(document) if document.bytes == b"inside" => counts.0 += 1,
                Ok(_) => {
                    is_done.store(true, Ordering::Relaxed);
                    panic!("read a file outside the folder");
                }
                Err(_) => counts.1 += 1,
            }
        }
        is_done.store(true, Ordering::Relaxed);
        counts
    });

    assert!(inside > 0 && refused > 0);
}

#[test]
fn links_that_stay_inside_the_folder_are_followed_once() {
    let owner = Owner::new();
    owner.write("card/march.pdf", "inside");
    symlink("card/march.pdf", owner.inbox.join("link.pdf")).unwrap();
    symlink(".", owner.inbox.join("loop")).unwrap();

    let listing = owner.list();

    assert_eq!(
        listing.files,
        ["card/march.pdf", "link.pdf"].map(|path| owner.file(path))
    );
    assert_eq!(listing.refused, []);
    assert_eq!(owner.read("link.pdf").unwrap(), b"inside");
}

#[test]
fn a_folder_that_was_not_declared_is_refused() {
    let owner = Owner::new();
    owner.write("card/march.pdf", "inside");
    let workspaces = owner.workspaces();
    let personal = statements(&workspaces);

    for folder in [owner.root.path().to_path_buf(), owner.inbox.join("card")] {
        let file = StatementFile::new(folder, PathBuf::from("march.pdf"));
        assert_eq!(
            personal.read(&file).unwrap_err(),
            FileProblem::UndeclaredFolder
        );
    }
}

#[test]
fn only_regular_files_are_read() {
    let owner = Owner::new();
    owner.write("card/march.pdf", "inside");
    let _socket = UnixListener::bind(owner.inbox.join("s.pdf")).unwrap();

    assert_eq!(owner.read("card"), Err(FileProblem::NotAFile));
    assert_eq!(owner.read("s.pdf"), Err(FileProblem::NotAFile));
    assert_eq!(owner.read("missing.pdf"), Err(FileProblem::Unreadable));
}

#[test]
fn a_broken_link_is_reported() {
    let owner = Owner::new();
    symlink("gone.pdf", owner.inbox.join("march.pdf")).unwrap();

    assert_eq!(
        owner.list().refused,
        [owner.refused("march.pdf", FileProblem::Unreadable)]
    );
}

#[test]
fn a_file_without_read_permission_is_not_mistaken_for_one_outside() {
    let owner = Owner::new();
    owner.write("private.pdf", "synthetic");
    let private = owner.inbox.join("private.pdf");
    fs::set_permissions(private, Permissions::from_mode(0o000)).unwrap();

    assert_eq!(owner.read("private.pdf"), Err(FileProblem::Unreadable));
}

#[test]
fn a_file_over_the_size_limit_is_refused() {
    let owner = Owner::new();
    for (name, size) in [
        ("largest.pdf", LARGEST_FILE),
        ("larger.pdf", LARGEST_FILE + 1),
    ] {
        let file = File::create(owner.inbox.join(name)).unwrap();
        file.set_len(size).unwrap();
    }

    assert_eq!(
        owner.read("largest.pdf").unwrap().len(),
        usize::try_from(LARGEST_FILE).unwrap()
    );
    assert_eq!(owner.read("larger.pdf"), Err(FileProblem::TooLarge));
}

#[test]
fn a_folder_with_too_many_files_is_refused_as_a_whole() {
    let owner = Owner::new();
    for number in 0..10_000 {
        File::create(owner.inbox.join(format!("{number}.txt"))).unwrap();
    }
    assert_eq!(owner.list().other_files, 10_000);

    owner.write("march.pdf", "synthetic");
    let workspaces = owner.workspaces();
    assert_eq!(statements(&workspaces).list(), Err(TooManyFiles));
}

#[test]
fn the_fingerprint_is_the_sha_256_of_the_content() {
    let owner = Owner::new();
    owner.write("a.pdf", "abc");
    owner.write("b.pdf", "abc");
    owner.write("c.pdf", "abd");
    let workspaces = owner.workspaces();
    let fingerprint = |path| {
        let personal = statements(&workspaces);
        personal.read(&owner.file(path)).unwrap().fingerprint
    };

    assert_eq!(
        fingerprint("a.pdf"),
        Fingerprint::from_sha256(SHA256_OF_ABC)
    );
    assert_eq!(fingerprint("a.pdf"), fingerprint("b.pdf"));
    assert_ne!(fingerprint("a.pdf"), fingerprint("c.pdf"));
}

#[test]
fn reading_needs_no_write_access_and_changes_nothing() {
    let owner = Owner::new();
    owner.write("march.pdf", "synthetic");
    let file = owner.inbox.join("march.pdf");
    fs::set_permissions(&file, Permissions::from_mode(0o400)).unwrap();
    fs::set_permissions(&owner.inbox, Permissions::from_mode(0o500)).unwrap();
    let state = || -> (Vec<u8>, SystemTime, SystemTime, usize) {
        (
            fs::read(&file).unwrap(),
            fs::metadata(&file).unwrap().modified().unwrap(),
            fs::metadata(&owner.inbox).unwrap().modified().unwrap(),
            fs::read_dir(&owner.inbox).unwrap().count(),
        )
    };
    let before = state();

    assert_eq!(owner.list().files, [owner.file("march.pdf")]);
    assert_eq!(owner.read("march.pdf").unwrap(), b"synthetic");

    let after = state();
    fs::set_permissions(&owner.inbox, Permissions::from_mode(0o700)).unwrap();
    assert_eq!(before, after);
}
