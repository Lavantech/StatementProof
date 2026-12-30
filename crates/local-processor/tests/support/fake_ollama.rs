use std::sync::{Arc, Mutex, MutexGuard};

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

pub(crate) fn with_unknown_names(csv: &str) -> String {
    let (_, rows) = csv.split_once('\n').unwrap();
    format!("Datum,Boekdatum,Omschrijving,Af CAD,Bij CAD\n{rows}")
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

    pub(crate) fn hold_answers(&self) -> MutexGuard<'_, Mood> {
        self.mood.lock().unwrap()
    }

    pub(crate) fn settings(&self) -> String {
        format!(
            "ai = \"local\"\n[ai.local]\naddress = {:?}\nmodel = \"synthetic\"\n",
            self.server.address()
        )
    }

    pub(crate) fn questions_asked(&self) -> usize {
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
    let text = request.body["messages"][1]["content"].as_str().unwrap();
    let is_about_a_page = request.body["format"]["properties"]["transactions"].is_object();
    let content = if is_about_a_page {
        read_page(text, mood)
    } else {
        match_columns(text, mood)
    };
    Reply::ok(&json!({
        "message": { "role": "assistant", "content": content.to_string() },
        "done_reason": "stop",
    }))
}

fn read_page(page: &str, mood: Mood) -> Value {
    let mut transactions: Vec<Value> = page.lines().filter_map(read_line).collect();
    match mood {
        Mood::LeavesOneOut => drop(transactions.pop()),
        Mood::Invents => transactions[0]["amount"] = json!("$9,999.99"),
        Mood::Right | Mood::Busy => {}
    }
    json!({ "transactions": transactions })
}

fn match_columns(names: &str, mood: Mood) -> Value {
    let number_of = |name: &str| {
        let line = names.lines().find(|line| line.ends_with(name));
        line.map(|line| line.split('|').next().unwrap().parse::<usize>().unwrap())
    };
    let mut matched = json!({
        "transaction_date": number_of("| Datum"),
        "posting_date": number_of("| Boekdatum"),
        "description": number_of("| Omschrijving"),
        "type": null,
        "amount": null,
        "debit": number_of("| Af CAD"),
        "credit": number_of("| Bij CAD"),
        "currency": null,
    });
    match mood {
        Mood::LeavesOneOut => matched["description"] = Value::Null,
        Mood::Invents => matched["amount"] = json!(99),
        Mood::Right | Mood::Busy => {}
    }
    matched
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
