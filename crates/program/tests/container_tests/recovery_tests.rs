use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use serde_json::json;

use crate::file_names::file_names;
use crate::home_server::HomeServer;
use crate::http_assistant::HttpAssistant;
use crate::synthetic_statement::pdf_of;

fn with_two_statements() -> HomeServer {
    let server = HomeServer::new();
    for month in 0..2 {
        server.write(&format!("{month}.pdf"), pdf_of(month));
    }
    server
}

fn copy(from: &Path, to: &Path) {
    let copied = Command::new("cp").arg("-pR").args([from, to]).status();
    assert!(copied.unwrap().success());
}

#[test]
#[ignore = "needs Docker and the image from docker compose build"]
fn a_backup_restores_the_history_on_a_new_server() {
    let first = with_two_statements();
    let key = first.make_key();
    let (assistant, _) = first.start(&key);
    let exported = assistant.export();
    assert_eq!(exported["exports"].as_array().unwrap().len(), 2);
    let outbox = first.folder("exports");
    let exported = file_names(&outbox);
    assert_eq!(exported.len(), 2);
    for name in &exported {
        let mode = fs::metadata(outbox.join(name))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    first.compose(&["stop"]);
    let backup = tempfile::tempdir().unwrap();
    copy(&first.folder("state"), backup.path());
    copy(&first.folder("settings"), backup.path());
    drop(first);

    let second = with_two_statements();
    for folder in ["state", "settings"] {
        fs::remove_dir_all(second.folder(folder)).unwrap();
        copy(&backup.path().join(folder), &second.folder(folder));
    }
    let (assistant, _) = second.start(&key);

    assert_eq!(assistant.read_every_page(), 0);
    let restored = assistant.ask("export_statements", &json!({}));
    let written = restored["exports"].as_array().unwrap();
    assert_eq!(written.len(), 2);
    for file in written {
        assert_eq!(file["replaces_missing_file"], true);
    }
    assert_eq!(restored["waiting"], json!([]));
    assert_eq!(file_names(&second.folder("exports")), exported);

    let again = assistant.ask("export_statements", &json!({}));
    assert_eq!(again["exports"], json!([]));
    assert_eq!(again["already_exported"][0]["statements"], 2);
    assert_eq!(file_names(&second.folder("exports")), exported);
}

#[test]
#[ignore = "needs Docker and the image from docker compose build"]
fn the_container_only_writes_where_it_must_and_keeps_strangers_out() {
    let server = HomeServer::new();
    let key = server.make_key();
    let (assistant, _) = server.start(&key);

    let known = assistant.ask("list_statements", &json!({}));
    assert_eq!(known["files"]["pdf"], 0);
    let stranger = HttpAssistant::new("http://localhost:18420", "another key");
    assert_eq!(stranger.call("list_statements", &json!({})).status(), 401);

    let mounts = server.process_information("mounts");
    let is_read_only = |target: &str| {
        let options = mounts.lines().find_map(|line| {
            let mut words = line.split(' ').skip(1);
            (words.next() == Some(target)).then(|| words.nth(1).unwrap())
        });
        options.unwrap().split(',').any(|option| option == "ro")
    };
    assert!(is_read_only("/") && is_read_only("/statements"));
    for folder in ["/exports", "/state", "/settings"] {
        assert!(!is_read_only(folder), "{folder}");
    }
    let status = server.process_information("status");
    let has = |wanted: &str| status.lines().any(|line| line == wanted);
    assert!(has("CapEff:\t0000000000000000") && has("NoNewPrivs:\t1"));
    assert!(!status.contains("Uid:\t0"));
}
