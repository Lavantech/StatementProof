use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};

use serde_json::json;
use statementproof_mcp_server::make_assistant_key;
use statementproof_review_server::choose_password;

use crate::bank_files::BankFiles;
use crate::file_names::file_names;
use crate::http_assistant::HttpAssistant;
use crate::program::{Configured, PROGRAM, run, start_problem};

fn home_server(more: &str) -> Configured {
    let files = BankFiles::new(&["home"]);
    let settings = format!(
        "[review]\npassword_file = {:?}\n[server]\nassistant_key_file = {:?}\n{more}",
        files.folder("home", "password"),
        files.folder("home", "assistant-key"),
    );
    Configured::with(files, &settings)
}

fn set_password(configured: &Configured) {
    choose_password(&configured.files.folder("home", "password"), |_| {
        Ok("synthetic owner password".to_owned())
    })
    .unwrap();
}

fn start(configured: &Configured) -> (Child, String) {
    let mut program = Command::new(PROGRAM)
        .arg("serve")
        .env("STATEMENTPROOF_CONFIG", &configured.path)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut announced = String::new();
    BufReader::new(program.stderr.take().unwrap())
        .read_line(&mut announced)
        .unwrap();
    (program, announced)
}

fn stop(mut program: Child) {
    let id = program.id().to_string();
    let asked = Command::new("kill").args(["-TERM", &id]).status().unwrap();
    assert!(asked.success());
    assert!(program.wait().unwrap().success());
}

#[test]
fn one_server_offers_the_page_and_the_assistant_tools() {
    let configured = home_server("listen = \"127.0.0.1:0\"");
    configured.files.add_month("home", 0);
    set_password(&configured);
    let made = run(&[
        "assistant-key",
        "--config",
        configured.path.to_str().unwrap(),
    ]);
    assert!(made.status.success());
    let key = String::from_utf8(made.stdout).unwrap();
    assert!(!String::from_utf8(made.stderr).unwrap().contains(key.trim()));

    let (program, announced) = start(&configured);

    let url = announced
        .split_once("the review page is open at ")
        .and_then(|(_, rest)| rest.split(' ').next())
        .unwrap();
    assert!(url.starts_with("http://localhost:"));
    assert!(announced.contains(&format!("connect to {url}/mcp.")));
    let assistant = HttpAssistant::new(url, key.trim());
    assert_eq!(
        assistant.open("/").unwrap().headers()["location"],
        "/sign-in"
    );
    assert_eq!(assistant.process()["recorded"], 1);
    let exported = assistant.ask("export_ofx", &json!({}));
    assert_eq!(exported["exports"][0]["transactions"], 2);
    assert_eq!(
        file_names(&configured.files.folder("home", "outbox")).len(),
        1
    );
    let stranger = HttpAssistant::new(url, "another key");
    assert_eq!(stranger.call("export_ofx", &json!({})).status(), 401);
    stop(program);
}

fn free_port() -> u16 {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.local_addr().unwrap().port()
}

fn first_line(port: u16, request: &str, host: &str, key: &str) -> String {
    let mut server = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let headers = format!(
        "Host: {host}\r\nAuthorization: Bearer {key}\r\nContent-Length: 0\r\nConnection: close"
    );
    write!(server, "{request} HTTP/1.1\r\n{headers}\r\n\r\n").unwrap();
    let mut answer = String::new();
    BufReader::new(server).read_line(&mut answer).unwrap();
    answer.trim().to_owned()
}

#[test]
fn the_server_answers_to_its_encrypted_address() {
    let port = free_port();
    let configured = home_server(&format!(
        "listen = \"127.0.0.1:{port}\"\naddress = \"https://nas.example.com\""
    ));
    set_password(&configured);
    let key = make_assistant_key(&configured.files.folder("home", "assistant-key")).unwrap();

    let (program, announced) = start(&configured);

    assert_eq!(
        announced,
        "statementproof: the review page is open at https://nas.example.com \
        and an assistant can connect to https://nas.example.com/mcp.\n"
    );
    for (host, page, tools) in [
        ("nas.example.com", "200 OK", "406 Not Acceptable"),
        ("192.168.1.5", "421 Misdirected Request", "403 Forbidden"),
    ] {
        let page_answer = first_line(port, "GET /sign-in", host, "");
        assert_eq!(page_answer, format!("HTTP/1.1 {page}"));
        let tools_answer = first_line(port, "POST /mcp", host, &key);
        assert_eq!(tools_answer, format!("HTTP/1.1 {tools}"));
    }
    stop(program);
}

#[test]
fn the_server_needs_its_settings_a_password_and_a_key() {
    let without_settings = Configured::new(BankFiles::new(&["home"]));
    for command in ["serve", "assistant-key"] {
        assert_eq!(
            start_problem(command, &without_settings.path),
            "statementproof: the configuration has no [server] table with an assistant_key_file\n"
        );
    }

    let configured = home_server("");
    assert_eq!(
        start_problem("serve", &configured.path),
        "statementproof: choose a password first with: statementproof password\n"
    );
    set_password(&configured);
    assert_eq!(
        start_problem("serve", &configured.path),
        "statementproof: make a key first with: statementproof assistant-key\n"
    );
}
