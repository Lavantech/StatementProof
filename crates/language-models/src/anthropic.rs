use serde::Deserialize;
use serde_json::json;
use statementproof_ai_reading::{LanguageModel, Question};
use statementproof_application::AiProblem;

use crate::ApiKey;
use crate::connection::Connection;

const ADDRESS: &str = "https://api.anthropic.com";
const API_VERSION: &str = "2026-10-21";
const LONGEST_ANSWER_IN_TOKENS: u32 = 16_000;
const COMPLETE: &str = "end_turn";
const REFUSED: &str = "refusal";

pub struct AnthropicModel {
    connection: Connection,
    name: String,
    key: ApiKey,
}

#[derive(Deserialize)]
struct Reply {
    stop_reason: Option<String>,
    content: Vec<Block>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    Text {
        text: String,
    },
    #[serde(other)]
    Other,
}

impl AnthropicModel {
    #[must_use]
    pub fn new(name: &str, key: ApiKey) -> Self {
        Self::at(ADDRESS, name, key)
    }

    #[must_use]
    pub fn at(address: &str, name: &str, key: ApiKey) -> Self {
        Self {
            connection: Connection::cloud(address),
            name: name.to_owned(),
            key,
        }
    }
}

impl LanguageModel for AnthropicModel {
    fn answer(&self, question: &Question<'_>) -> Result<String, AiProblem> {
        let body = json!({
            "model": self.name,
            "max_tokens": LONGEST_ANSWER_IN_TOKENS,
            "system": question.instructions,
            "messages": [{ "role": "user", "content": question.text }],
            "output_config": {
                "format": { "type": "json_schema", "schema": question.answer_schema },
            },
        });
        let headers = [
            ("x-api-key", self.key.text()),
            ("anthropic-version", API_VERSION),
        ];
        let reply: Reply = self.connection.ask("/v1/messages", &headers, &body)?;
        match reply.stop_reason.as_deref() {
            Some(COMPLETE) => {}
            Some(REFUSED) => return Err(AiProblem::Declined),
            _ => return Err(AiProblem::AnswerUnusable),
        }
        reply
            .content
            .into_iter()
            .rev()
            .find_map(|block| match block {
                Block::Text { text } => Some(text),
                Block::Other => None,
            })
            .ok_or(AiProblem::AnswerUnusable)
    }
}
