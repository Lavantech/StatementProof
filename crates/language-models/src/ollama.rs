use serde::Deserialize;
use serde_json::json;
use statementproof_ai_reading::{LanguageModel, Question};
use statementproof_application::AiProblem;

use crate::connection::Connection;
use crate::local_address::is_local;

const TOKENS_OF_A_QUESTION_AND_ITS_ANSWER: u32 = 16_384;
const COMPLETE: &str = "stop";
const CLOUD_TAG: &str = "cloud";

pub struct OllamaModel {
    connection: Connection,
    name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotALocalModel {
    Address,
    Name,
}

#[derive(Deserialize)]
struct ModelDetails {
    #[serde(default)]
    remote_host: String,
    #[serde(default)]
    remote_model: String,
}

#[derive(Deserialize)]
struct Reply {
    message: Message,
    done_reason: Option<String>,
}

#[derive(Deserialize)]
struct Message {
    content: String,
}

impl OllamaModel {
    pub fn new(address: &str, name: &str) -> Result<Self, NotALocalModel> {
        if !is_local(address) {
            return Err(NotALocalModel::Address);
        }
        let tag = name.rsplit_once(':').map(|(_, tag)| tag);
        if tag.is_some_and(|tag| tag.ends_with(CLOUD_TAG)) {
            return Err(NotALocalModel::Name);
        }
        Ok(Self {
            connection: Connection::local(address),
            name: name.to_owned(),
        })
    }

    fn refuse_a_model_that_runs_elsewhere(&self) -> Result<(), AiProblem> {
        let details: ModelDetails =
            self.connection
                .ask("/api/show", &[], &json!({ "model": self.name }))?;
        if details.remote_host.is_empty() && details.remote_model.is_empty() {
            Ok(())
        } else {
            Err(AiProblem::Refused)
        }
    }
}

impl LanguageModel for OllamaModel {
    fn answer(&self, question: &Question<'_>) -> Result<String, AiProblem> {
        self.refuse_a_model_that_runs_elsewhere()?;
        let body = json!({
            "model": self.name,
            "messages": [
                { "role": "system", "content": question.instructions },
                { "role": "user", "content": question.text },
            ],
            "format": question.answer_schema,
            "stream": false,
            "truncate": false,
            "shift": false,
            "options": {
                "temperature": 0,
                "num_ctx": TOKENS_OF_A_QUESTION_AND_ITS_ANSWER,
            },
        });
        let reply: Reply = self.connection.ask("/api/chat", &[], &body)?;
        if reply.done_reason.as_deref() != Some(COMPLETE) {
            return Err(AiProblem::AnswerUnusable);
        }
        Ok(reply.message.content)
    }
}
