use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::json;

use crate::fake_server::{FakeServer, Reply};
use crate::ollama_server::{ollama_server, transactions};
use crate::printed_rows::read_rows;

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
        let server = ollama_server(move |page| answer(page, *current.lock().unwrap()));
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

fn answer(page: &str, mood: Mood) -> Reply {
    let mut rows = read_rows(page);
    match mood {
        Mood::Busy => return Reply::with_status(503, "{}"),
        Mood::LeavesOneOut => drop(rows.pop()),
        Mood::Invents => rows[0]["amount"] = json!("$9,999.99"),
        Mood::Right => {}
    }
    transactions(&rows)
}
