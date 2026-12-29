use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::Value;
use statementproof_application::AiProblem;
use ureq::Agent;
use ureq::config::ConfigBuilder;
use ureq::typestate::AgentScope;

const LONGEST_CONNECTING: Duration = Duration::from_secs(10);
const LONGEST_ANSWER_OF_A_LOCAL_MODEL: Duration = Duration::from_mins(15);
const LONGEST_ANSWER_OF_A_CLOUD_MODEL: Duration = Duration::from_mins(5);
const LARGEST_ANSWER_IN_BYTES: u64 = 4 * 1024 * 1024;
const REQUEST_TIMEOUT: u16 = 408;
const TOO_MANY_REQUESTS: u16 = 429;
const PROBLEMS_OF_THIS_QUESTION: [u16; 3] = [400, 413, 422];

pub(crate) struct Connection {
    agent: Agent,
    address: String,
}

impl Connection {
    pub(crate) fn local(address: &str) -> Self {
        let settings = settings(LONGEST_ANSWER_OF_A_LOCAL_MODEL).proxy(None);
        Self::new(address, settings)
    }

    pub(crate) fn cloud(address: &str) -> Self {
        Self::new(address, settings(LONGEST_ANSWER_OF_A_CLOUD_MODEL))
    }

    fn new(address: &str, settings: ConfigBuilder<AgentScope>) -> Self {
        Self {
            agent: settings.build().new_agent(),
            address: address.trim_end_matches('/').to_owned(),
        }
    }

    pub(crate) fn ask<T: DeserializeOwned>(
        &self,
        path: &str,
        headers: &[(&str, &str)],
        body: &Value,
    ) -> Result<T, AiProblem> {
        let mut request = self.agent.post(format!("{}{path}", self.address));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut response = request
            .send_json(body)
            .map_err(|_| AiProblem::Unavailable)?;
        let status = response.status();
        if status.is_server_error()
            || [REQUEST_TIMEOUT, TOO_MANY_REQUESTS].contains(&status.as_u16())
        {
            return Err(AiProblem::Unavailable);
        }
        if PROBLEMS_OF_THIS_QUESTION.contains(&status.as_u16()) {
            return Err(AiProblem::Declined);
        }
        if !status.is_success() {
            return Err(AiProblem::Refused);
        }
        let answer = response
            .body_mut()
            .with_config()
            .limit(LARGEST_ANSWER_IN_BYTES)
            .read_to_vec()
            .map_err(|error| match error {
                ureq::Error::BodyExceedsLimit(_) => AiProblem::AnswerUnusable,
                _ => AiProblem::Unavailable,
            })?;
        serde_json::from_slice(&answer).map_err(|_| AiProblem::AnswerUnusable)
    }
}

fn settings(longest_answer: Duration) -> ConfigBuilder<AgentScope> {
    Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_connect(Some(LONGEST_CONNECTING))
        .timeout_global(Some(longest_answer))
}
