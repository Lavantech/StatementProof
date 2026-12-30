use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};

use serde_json::json;
use statementproof_mcp_server::make_assistant_key;

use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::file_names::file_names;
use crate::http_assistant::HttpAssistant;
use crate::program::{Configured, PROGRAM, run, start_problem};

fn home_server(model: &str, more: &str) -> Configured {
    let files = BankFiles::new(&["home"]);
    let settings = format!(
        "{model}\n[server]\nassistant_key_file = {:?}\n{more}",
        files.folder("home", "assistant-key"),
    );
    Configured::with(files, &settings)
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
fn an_assistant_on_another_device_uses_the_server() {
    let ollama = FakeOllama::start(Mood::Right);
    let configured = home_server(&ollama.settings(), "listen = \"127.0.0.1:0\"");
    configured.files.add_month("home", 0);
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
        .split_once("an assistant can connect to ")
        .and_then(|(_, address)| address.trim().strip_suffix("/mcp"))
        .unwrap();
    assert!(url.starts_with("http://localhost:"));
    let assistant = HttpAssistant::new(url, key.trim());
    assert_eq!(assistant.process()["recorded"], 1);
    let exported = assistant.ask("export_statements", &json!({}));
    assert_eq!(exported["exports"][0]["transactions"], 2);
    assert_eq!(
        file_names(&configured.files.folder("home", "outbox")).len(),
        1
    );
    let stranger = HttpAssistant::new(url, "another key");
    assert_eq!(stranger.call("export_statements", &json!({})).status(), 401);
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
    let configured = home_server(
        "",
        &format!("listen = \"127.0.0.1:{port}\"\naddress = \"https://nas.example.com\""),
    );
    let key = make_assistant_key(&configured.files.folder("home", "assistant-key")).unwrap();

    let (program, announced) = start(&configured);

    assert_eq!(
        announced,
        "statementproof: an assistant can connect to https://nas.example.com/mcp\n"
    );
    for (host, status) in [
        ("nas.example.com", "406 Not Acceptable"),
        ("192.168.1.5", "403 Forbidden"),
    ] {
        let answer = first_line(port, "POST /mcp", host, &key);
        assert_eq!(answer, format!("HTTP/1.1 {status}"));
    }
    stop(program);
}

#[test]
fn the_server_needs_its_settings_and_a_key() {
    let without_settings = Configured::new(BankFiles::new(&["home"]));
    for command in ["serve", "assistant-key"] {
        assert_eq!(
            start_problem(command, &without_settings.path),
            "statementproof: the configuration has no [server] table with an assistant_key_file\n"
        );
    }

    let configured = home_server("", "");
    assert_eq!(
        start_problem("serve", &configured.path),
        "statementproof: make a key first with: statementproof assistant-key\n"
    );
}

#[test]
fn a_port_that_is_in_use_is_named() {
    let other = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = other.local_addr().unwrap().port();
    let configured = home_server("", &format!("listen = \"127.0.0.1:{port}\""));
    make_assistant_key(&configured.files.folder("home", "assistant-key")).unwrap();

    assert_eq!(
        start_problem("serve", &configured.path),
        format!("statementproof: port {port} is in use. Set another one under [server]\n")
    );
}
