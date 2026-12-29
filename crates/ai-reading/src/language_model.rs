use serde_json::Value;
use statementproof_application::AiProblem;

pub trait LanguageModel: Send + Sync {
    fn answer(&self, question: &Question<'_>) -> Result<String, AiProblem>;
}

#[derive(Clone, Copy)]
pub struct Question<'a> {
    pub name: &'static str,
    pub instructions: &'static str,
    pub text: &'a str,
    pub answer_schema: &'a Value,
}
