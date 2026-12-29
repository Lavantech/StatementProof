use std::fs;

use serde_json::{Value, json};
use statementproof_ai_reading::{LanguageModel, Question};
use statementproof_application::AiProblem;
use statementproof_language_models::ApiKey;

pub(crate) const SYNTHETIC_KEY: &str = "synthetic-key";

pub(crate) fn schema() -> Value {
    json!({ "type": "object" })
}

pub(crate) fn ask(model: &dyn LanguageModel) -> Result<String, AiProblem> {
    model.answer(&Question {
        name: "synthetic_question",
        instructions: "Read the page.",
        text: "1| SYNTHETIC",
        answer_schema: &schema(),
    })
}

pub(crate) fn synthetic_key() -> ApiKey {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("key");
    fs::write(&file, format!("{SYNTHETIC_KEY}\n")).unwrap();
    ApiKey::read(&file).unwrap()
}
