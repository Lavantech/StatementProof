use std::fs;
use std::path::{Path, PathBuf};

use crate::assistant::start;
use crate::home::Home;
use crate::reading_assistant::agree;

const NOT_CHOSEN: &str = "\nThe first export asks you where to save the files.\n";

async fn permit(home: &Home, name: &str) -> PathBuf {
    let folder = home.path(name);
    fs::create_dir_all(&folder).unwrap();
    let assistant = start(home.assistant()).await;
    agree(&assistant, "ask_for_folder", folder.to_str()).await;
    assistant.cancel().await.unwrap();
    fs::canonicalize(folder).unwrap()
}

fn listed(folders: &[&Path]) -> String {
    let lines = folders.iter().map(|folder| folder.display());
    let lines: String = lines.map(|folder| format!("{folder}\n")).collect();
    lines + NOT_CHOSEN
}

#[tokio::test]
async fn the_user_sees_every_permitted_folder_and_can_take_a_permission_back() {
    let home = Home::new();
    assert_eq!(
        home.output("folders", &[]),
        format!("You have not permitted a folder in a conversation yet.\n{NOT_CHOSEN}")
    );
    let first = permit(&home, "first").await;
    let second = permit(&home, "second").await;
    assert_eq!(home.output("folders", &[]), listed(&[&first, &second]));

    let left = home.output("folders", &["--forget", &home.text("first")]);

    assert_eq!(left, listed(&[&second]));
    assert_eq!(
        home.problem("folders", &["--forget", &home.text("first")]),
        format!(
            "statementproof: there is no permission for {}\n",
            first.display()
        )
    );
    fs::remove_dir(&second).unwrap();
    home.output("folders", &["--forget", second.to_str().unwrap()]);
    assert!(home.output("folders", &[]).starts_with("You have not"));
}

#[tokio::test]
async fn the_user_sees_where_the_exports_are_saved() {
    let home = Home::new();
    let assistant = start(home.assistant()).await;
    let folder = home.path("budget/2026");

    agree(&assistant, "ask_where_to_save", folder.to_str()).await;
    assistant.cancel().await.unwrap();

    let folder = fs::canonicalize(folder).unwrap();
    let shown = format!("\nExported files appear in {}\n", folder.display());
    for command in ["folders", "setup"] {
        assert!(home.output(command, &[]).contains(&shown), "{command}");
    }
}
