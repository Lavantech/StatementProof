use std::io::Write;
use std::net::TcpStream;

use serde_json::json;
use statementproof_language_models::OllamaModel;

use crate::fake_server::{FakeServer, Reply};
use crate::question::ask;

const REQUEST: &str = "POST /api/chat HTTP/1.1\r\nContent-Length: 11\r\n\r\n{\"a\": true}";

#[test]
fn a_program_that_stops_while_it_asks_does_not_stop_the_server() {
    let server = FakeServer::start(|_| {
        Reply::ok(&json!({
            "message": { "role": "assistant", "content": "{}" },
            "done_reason": "stop",
        }))
    });
    let address = server.address();

    for length in 0..REQUEST.len() {
        let mut stopped = TcpStream::connect(address.trim_start_matches("http://")).unwrap();
        stopped.write_all(&REQUEST.as_bytes()[..length]).unwrap();
    }

    let model = OllamaModel::new(&address, "synthetic").unwrap();
    assert_eq!(ask(&model).unwrap(), "{}");
}
