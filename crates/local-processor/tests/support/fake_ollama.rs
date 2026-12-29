use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::fake_server::{FakeServer, Reply, Request};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mood {
    Right,
    LeavesOneOut,
    Invents,
    Busy,
}

pub(crate) struct FakeOllama {
    server: FakeServer,
    mood: Arc<Mutex<Mood>>,
}

impl FakeOllama {
    pub(crate) fn start(mood: Mood) -> Self {
        let mood = Arc::new(Mutex::new(mood));
        let current = Arc::clone(&mood);
        let server = FakeServer::start(move |request| match request.path.as_str() {
            "/api/show" => Reply::ok(&json!({})),
            _ => answer(request, *current.lock().unwrap()),
        });
        Self { server, mood }
    }

    pub(crate) fn set(&self, mood: Mood) {
        *self.mood.lock().unwrap() = mood;
    }

    pub(crate) fn settings(&self) -> String {
        format!(
            "ai = \"local\"\n[ai.local]\naddress = {:?}\nmodel = \"synthetic\"\n",
            self.server.address()
        )
    }

    pub(crate) fn pages_read(&self) -> usize {
        let received = self.server.received();
        let chats = received
            .iter()
            .filter(|request| request.path == "/api/chat");
        chats.count()
    }
}

fn answer(request: &Request, mood: Mood) -> Reply {
    if mood == Mood::Busy {
        return Reply::with_status(503, "{}");
    }
    let page = request.body["messages"][1]["content"].as_str().unwrap();
    let mut transactions: Vec<Value> = page.lines().filter_map(read_line).collect();
    match mood {
        Mood::LeavesOneOut => drop(transactions.pop()),
        Mood::Invents => transactions[0]["amount"] = json!("$9,999.99"),
        Mood::Right | Mood::Busy => {}
    }
    let content = json!({ "transactions": transactions }).to_string();
    Reply::ok(&json!({
        "message": { "role": "assistant", "content": content },
        "done_reason": "stop",
    }))
}

fn read_line(line: &str) -> Option<Value> {
    let (number, text) = line.split_once("| ")?;
    let number: usize = number.parse().ok()?;
    let columns: Vec<&str> = text.split("  ").collect();
    let [transacted, posted, description, amount] = columns[..] else {
        return None;
    };
    amount.starts_with('$').then(|| {
        json!({
            "first_line": number,
            "last_line": number,
            "transaction_date": transacted,
            "posting_date": posted,
            "description": description,
            "amount": amount,
            "direction": "increases_debt",
        })
    })
}
