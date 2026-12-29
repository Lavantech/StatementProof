use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};

use statementproof_review_server::choose_password;

use crate::bank_files::BankFiles;
use crate::program::{Configured, PROGRAM, start_problem};

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}

fn configured(port: u16) -> Configured {
    let files = BankFiles::new(&["home"]);
    let review = format!(
        "[review]\npassword_file = {:?}\nport = {port}",
        files.folder("home", "password")
    );
    Configured::with(files, &review)
}

fn with_password(port: u16) -> Configured {
    let configured = configured(port);
    choose_password(&configured.files.folder("home", "password"), |_| {
        Ok("synthetic owner password".to_owned())
    })
    .unwrap();
    configured
}

#[test]
fn the_review_page_opens_on_this_computer_and_asks_for_the_password() {
    let configured = with_password(0);
    let mut command = Command::new(PROGRAM);
    command.arg("review").arg("--config").arg(&configured.path);
    let mut program = Running(command.stderr(Stdio::piped()).spawn().unwrap());

    let mut announced = String::new();
    BufReader::new(program.0.stderr.take().unwrap())
        .read_line(&mut announced)
        .unwrap();
    let address = announced
        .split("http://")
        .nth(1)
        .and_then(|rest| rest.split(". ").next())
        .unwrap();
    let mut page = TcpStream::connect(address).unwrap();
    let request = format!("GET / HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    page.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    page.read_to_string(&mut answer).unwrap();

    assert!(address.starts_with("127.0.0.1:"));
    assert!(answer.starts_with("HTTP/1.1 303"));
    assert!(answer.contains("location: /sign-in"));
}

#[test]
fn the_review_page_needs_its_settings_and_a_password() {
    let without_settings = Configured::new(BankFiles::new(&["home"]));
    for command in ["review", "password"] {
        assert_eq!(
            start_problem(command, &without_settings.path),
            "statementproof: the configuration has no [review] table with a password_file\n"
        );
    }

    assert_eq!(
        start_problem("review", &configured(0).path),
        "statementproof: choose a password first with: statementproof password\n"
    );
}

#[test]
fn a_port_that_is_in_use_is_named() {
    let other = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = other.local_addr().unwrap().port();

    assert_eq!(
        start_problem("review", &with_password(port).path),
        format!("statementproof: port {port} is in use. Set another one under [review]\n")
    );
}
