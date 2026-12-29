use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const GUIDE: &str = include_str!("../../../../docs/homelab/README.md");
const DATABASE: &str = "statementproof/state/home/statementproof.sqlite";
const PASSWORD: &str = "statementproof/settings/review-password";

fn follow_the_guide(step: &str, home: &Path) {
    let command = GUIDE.lines().find(|line| line.contains(step)).unwrap();
    let done = Command::new("sh")
        .args(["-c", &format!("umask 022; {command}")])
        .env("HOME", home)
        .status();
    assert!(done.unwrap().success(), "{command}");
}

fn home_with(files: &[(&str, &str)]) -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    for folder in ["state/home", "settings"] {
        fs::create_dir_all(home.path().join("statementproof").join(folder)).unwrap();
    }
    for (file, content) in files {
        fs::write(home.path().join(file), content).unwrap();
    }
    home
}

#[test]
fn the_backup_in_the_guide_is_private_and_can_be_unpacked() {
    let old = home_with(&[(DATABASE, "history"), (PASSWORD, "hash")]);
    let new = home_with(&[]);
    let backup = "statementproof-backup.tar.gz";

    follow_the_guide("tar -czf", old.path());
    fs::copy(old.path().join(backup), new.path().join(backup)).unwrap();
    follow_the_guide("tar -xzf", new.path());

    let mode = fs::metadata(old.path().join(backup))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    let restored = |file: &str| fs::read_to_string(new.path().join(file)).unwrap();
    assert_eq!(restored(DATABASE), "history");
    assert_eq!(restored(PASSWORD), "hash");
}
