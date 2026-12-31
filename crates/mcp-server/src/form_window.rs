use std::collections::BTreeMap;

use rmcp::RoleServer;
use rmcp::model::{CallToolResponse, ElicitResult, InputRequiredResult};
use rmcp::service::RequestContext;
use serde_json::Value;

use crate::questions::{Answers, Form};
use crate::tool_problem::ToolProblem;

const AFTER_POSITION: char = '-';

pub(crate) struct FormWindow<'a>(pub(crate) &'a RequestContext<RoleServer>);

#[derive(Clone)]
pub(crate) enum Reply {
    Answered(Answers),
    Skipped,
    Stopped,
}

impl FormWindow<'_> {
    pub(crate) fn exists(&self) -> bool {
        let capabilities = self.0.client_capabilities();
        capabilities
            .and_then(|capabilities| capabilities.elicitation)
            .is_some_and(|elicitation| elicitation.supports_form())
    }

    pub(crate) fn answers_on_a_retry(&self) -> bool {
        let version = self.0.protocol_version();
        version.is_some_and(|version| !version.has_initialize())
    }

    pub(crate) async fn show(&self, form: Form) -> Result<Option<(String, Reply)>, ToolProblem> {
        let id = form.id.clone();
        let answered = self.0.peer.create_elicitation(form.into_parameters());
        let answered = self.0.ct.run_until_cancelled(answered).await;
        let answered = answered.ok_or(ToolProblem::Cancelled)?;
        Ok(answered.ok().map(|result| (id, result.into())))
    }
}

pub(crate) fn ask_on_a_retry(forms: Vec<Form>, state: Option<String>) -> CallToolResponse {
    let forms = forms.into_iter().zip(1_usize..).map(|(form, position)| {
        let place = format!("{position:03}{AFTER_POSITION}{}", form.id);
        (place, form.into_input_request())
    });
    InputRequiredResult::new(Some(forms.collect()), state).into()
}

pub(crate) fn replies_on_a_retry(replies: BTreeMap<String, Value>) -> Vec<(String, Reply)> {
    let replies = replies.into_iter().filter_map(|(place, reply)| {
        let (_, id) = place.split_once(AFTER_POSITION)?;
        let reply: ElicitResult = serde_json::from_value(reply).ok()?;
        Some((id.to_owned(), reply.into()))
    });
    replies.collect()
}
