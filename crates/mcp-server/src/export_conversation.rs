use std::collections::BTreeMap;

use rmcp::handler::server::tool::IntoCallToolResult;
use rmcp::handler::server::wrapper::Json;
use rmcp::model::CallToolResponse;
use serde_json::Value;
use statementproof_local_processor::AssistantSettings;

use crate::asked_questions::AskedQuestions;
use crate::export_run::{Asking, Export, ExportRun, Step};
use crate::form_window::{FormWindow, Reply, ask_on_a_retry, replies_on_a_retry};
use crate::requests::ExportRequest;
use crate::tool_problem::ToolProblem;
use crate::workspace_access::{Place, WorkspaceAccess};

const MOST_FORMS: usize = 200;

pub(crate) struct ExportConversation<'a> {
    pub(crate) workspaces: &'a WorkspaceAccess,
    pub(crate) asked: &'a AskedQuestions,
    pub(crate) settings: AssistantSettings,
    pub(crate) window: FormWindow<'a>,
}

pub(crate) struct Earlier {
    run: ExportRun,
    replies: Vec<(String, Reply)>,
}

impl Earlier {
    pub(crate) fn asked_on_a_retry(state: &str, replies: BTreeMap<String, Value>) -> Self {
        Self {
            run: ExportRun::after(state),
            replies: replies_on_a_retry(replies),
        }
    }

    pub(crate) fn asked_in_words(question: String, answers: BTreeMap<String, String>) -> Self {
        Self {
            run: ExportRun::default(),
            replies: vec![(question, Reply::Answered(answers.into()))],
        }
    }
}

impl ExportConversation<'_> {
    pub(crate) async fn hold(
        &self,
        request: ExportRequest,
        earlier: Option<Earlier>,
    ) -> Result<CallToolResponse, ToolProblem> {
        let mut asking = self.asking();
        let (mut run, mut replies) = earlier
            .map(|earlier| (earlier.run, earlier.replies))
            .unzip();
        for forms_left in (0..=MOST_FORMS).rev() {
            let (mut current, step) = self
                .advance(&request, run.unwrap_or_default(), replies, asking)
                .await?;
            let forms = match step {
                Step::Done(exported) => {
                    let result = Json(exported).into_call_tool_result();
                    return result.map_err(|_| ToolProblem::Internal);
                }
                Step::Ask(forms) => forms,
            };
            if self.window.answers_on_a_retry() {
                let state = serde_json::to_string(&current.progress);
                let state = state.map_err(|_| ToolProblem::Internal)?;
                return Ok(ask_on_a_retry(forms, Some(state)));
            }
            let form = forms.into_iter().next().ok_or(ToolProblem::Internal)?;
            let reply = self.window.show(form).await?;
            if reply.is_none() {
                asking = self.asking_without_forms();
            }
            replies = Some(reply.into_iter().collect());
            if forms_left == 1 {
                current.stop_asking();
            }
            run = Some(current);
        }
        Err(ToolProblem::Internal)
    }

    async fn advance(
        &self,
        request: &ExportRequest,
        mut run: ExportRun,
        replies: Option<Vec<(String, Reply)>>,
        asking: Asking,
    ) -> Result<(ExportRun, Step), ToolProblem> {
        let place = Place {
            workspace: request.workspace.clone(),
            folder: request.folder.clone(),
        };
        let scope = request.scope.into();
        let formats = request.formats.iter().copied().map(Into::into).collect();
        let asked = self.asked.clone();
        self.workspaces
            .within(place, move |name, workspace| {
                let export = Export {
                    name,
                    workspace,
                    scope,
                    formats,
                    asking,
                    asked: &asked,
                };
                if let Some(replies) = replies {
                    run.take(&export, replies)?;
                }
                let step = run.go_on(export)?;
                Ok((run, step))
            })
            .await
    }

    fn asking(&self) -> Asking {
        if self.window.exists() {
            Asking::InForms
        } else {
            self.asking_without_forms()
        }
    }

    fn asking_without_forms(&self) -> Asking {
        if self.settings.may_pass_answers {
            Asking::InWords
        } else {
            Asking::Impossible
        }
    }
}
