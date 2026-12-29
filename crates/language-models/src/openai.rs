use serde::Deserialize;
use serde_json::json;
use statementproof_ai_reading::{LanguageModel, Question};
use statementproof_application::AiProblem;

use crate::ApiKey;
use crate::connection::Connection;

const ADDRESS: &str = "https://api.openai.com";
const LONGEST_ANSWER_IN_TOKENS: u32 = 16_000;
const COMPLETE: &str = "completed";

pub struct OpenAiModel {
    connection: Connection,
    name: String,
    key: ApiKey,
}

#[derive(Deserialize)]
struct Reply {
    status: String,
    output: Vec<Output>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Output {
    Message {
        content: Vec<Content>,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Content {
    OutputText {
        text: String,
    },
    Refusal,
    #[serde(other)]
    Other,
}

impl OpenAiModel {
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

impl LanguageModel for OpenAiModel {
    fn answer(&self, question: &Question<'_>) -> Result<String, AiProblem> {
        let body = json!({
            "model": self.name,
            "instructions": question.instructions,
            "input": question.text,
            "store": false,
            "max_output_tokens": LONGEST_ANSWER_IN_TOKENS,
            "text": {
                "format": {
                    "type": "json_schema",
                    "name": question.name,
                    "strict": true,
                    "schema": question.answer_schema,
                },
            },
        });
        let authorization = format!("Bearer {}", self.key.text());
        let headers = [("authorization", authorization.as_str())];
        let reply: Reply = self.connection.ask("/v1/responses", &headers, &body)?;
        if reply.status != COMPLETE {
            return Err(AiProblem::AnswerUnusable);
        }
        reply
            .output
            .into_iter()
            .filter_map(|output| match output {
                Output::Message { content } => Some(content),
                Output::Other => None,
            })
            .flatten()
            .find_map(|content| match content {
                Content::OutputText { text } => Some(Ok(text)),
                Content::Refusal => Some(Err(AiProblem::Declined)),
                Content::Other => None,
            })
            .unwrap_or(Err(AiProblem::AnswerUnusable))
    }
}
