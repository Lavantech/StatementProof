use axum::http::{StatusCode, header};
use statementproof_local_processor::HomeAddress;
use statementproof_review_server::ReviewOptions;

use crate::bank_files::BankFiles;
use crate::browser::{Browser, PASSWORD};

fn on_a_home_server(files: &BankFiles) -> Browser {
    let options = ReviewOptions {
        address: HomeAddress::parse("https://nas.example.com"),
        ..ReviewOptions::default()
    };
    Browser::with_options(files, "", options)
}

#[tokio::test]
async fn the_page_only_answers_to_its_own_names() {
    let files = BankFiles::new(&["home"]);
    let mut on_this_computer = Browser::new(&files, "");
    for (host, status) in [
        ("localhost:8420", StatusCode::OK),
        ("LOCALHOST", StatusCode::OK),
        ("127.0.0.1:8420", StatusCode::OK),
        ("[::1]:8420", StatusCode::OK),
        ("nas.example.com", StatusCode::MISDIRECTED_REQUEST),
        ("192.168.1.5:8420", StatusCode::MISDIRECTED_REQUEST),
        ("not a host", StatusCode::MISDIRECTED_REQUEST),
    ] {
        on_this_computer.host = host.to_owned();
        assert_eq!(
            on_this_computer.get("/sign-in").await.status,
            status,
            "{host}"
        );
    }

    let mut remote = on_a_home_server(&files);
    for (host, status) in [
        ("nas.example.com", StatusCode::OK),
        ("localhost:8420", StatusCode::OK),
        ("192.168.1.5:8420", StatusCode::MISDIRECTED_REQUEST),
    ] {
        remote.host = host.to_owned();
        assert_eq!(remote.get("/sign-in").await.status, status, "{host}");
    }
}

#[tokio::test]
async fn a_remote_sign_in_is_only_sent_over_an_encrypted_connection() {
    let files = BankFiles::new(&["home"]);

    let remote = on_a_home_server(&files).sign_in(PASSWORD).await;
    let on_this_computer = Browser::new(&files, "").sign_in(PASSWORD).await;

    assert!(remote.header(header::SET_COOKIE).contains("; Secure"));
    assert!(
        !on_this_computer
            .header(header::SET_COOKIE)
            .contains("; Secure")
    );
}
