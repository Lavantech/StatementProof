use std::sync::Mutex;

use serde_json::Value;
use statementproof_ai_reading::{LanguageModel, Question};
use statementproof_application::AiProblem;

#[derive(Clone, Default)]
pub(crate) struct Conversation {
    pub(crate) text: String,
    pub(crate) instructions: String,
    pub(crate) schema: Value,
}

pub(crate) struct ScriptedModel {
    answer: Result<String, AiProblem>,
    conversation: Mutex<Conversation>,
}

impl ScriptedModel {
    pub(crate) fn answering(answer: Result<String, AiProblem>) -> Self {
        Self {
            answer,
            conversation: Mutex::default(),
        }
    }

    pub(crate) fn conversation(&self) -> Conversation {
        self.conversation.lock().unwrap().clone()
    }
}

impl LanguageModel for ScriptedModel {
    fn answer(&self, question: &Question<'_>) -> Result<String, AiProblem> {
        *self.conversation.lock().unwrap() = Conversation {
            text: question.text.to_owned(),
            instructions: question.instructions.to_owned(),
            schema: question.answer_schema.clone(),
        };
        self.answer.clone()
    }
}
