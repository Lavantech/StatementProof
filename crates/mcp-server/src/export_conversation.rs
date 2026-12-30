use std::collections::BTreeMap;
use std::time::Instant;

use rmcp::RoleServer;
use rmcp::handler::server::tool::IntoCallToolResult;
use rmcp::handler::server::wrapper::Json;
use rmcp::model::{CallToolResponse, ElicitResult, InputRequiredResult};
use rmcp::service::RequestContext;
use serde_json::Value;

use crate::AssistantOptions;
use crate::asked_questions::AskedQuestions;
use crate::export_run::{Asking, Export, ExportRun, Progress, Reply, Step};
use crate::questions::Form;
use crate::requests::ExportRequest;
use crate::tool_problem::ToolProblem;
use crate::workspace_access::WorkspaceAccess;

const MOST_FORMS: usize = 200;
const AFTER_POSITION: char = '-';

pub(crate) struct ExportConversation<'a> {
    pub(crate) workspaces: &'a WorkspaceAccess,
    pub(crate) asked: &'a AskedQuestions,
    pub(crate) options: AssistantOptions,
    pub(crate) context: &'a RequestContext<RoleServer>,
}

pub(crate) struct Earlier {
    run: ExportRun,
    replies: Vec<(String, Reply)>,
}

impl Earlier {
    pub(crate) fn asked_on_a_retry(state: &str, replies: BTreeMap<String, Value>) -> Self {
        let replies = replies.into_iter().filter_map(|(place, reply)| {
            let (_, id) = place.split_once(AFTER_POSITION)?;
            let reply: ElicitResult = serde_json::from_value(reply).ok()?;
            Some((id.to_owned(), reply.into()))
        });
        Self {
            run: ExportRun::after(state),
            replies: replies.collect(),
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
        let mut forms_shown: usize = 0;
        loop {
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
            if self.asks_on_a_retry() {
                return ask_on_a_retry(forms, &current.progress);
            }
            let reply = self.show_first(forms).await?;
            if reply.is_none() {
                asking = self.asking_without_forms();
            }
            replies = Some(reply.into_iter().collect());
            forms_shown = forms_shown.saturating_add(1);
            if forms_shown == MOST_FORMS {
                current.stop_asking();
            }
            run = Some(current);
        }
    }

    async fn advance(
        &self,
        request: &ExportRequest,
        mut run: ExportRun,
        replies: Option<Vec<(String, Reply)>>,
        asking: Asking,
    ) -> Result<(ExportRun, Step), ToolProblem> {
        let scope = request.scope.into();
        let formats = request.formats.iter().copied().map(Into::into).collect();
        let longest_wait = self.options.longest_wait;
        let asked = self.asked.clone();
        self.workspaces
            .one(request.workspace.clone(), move |name, workspace| {
                let export = Export {
                    name,
                    workspace,
                    scope,
                    formats,
                    asking,
                    asked: &asked,
                    called: Instant::now(),
                    longest_wait,
                };
                let step = match replies {
                    Some(replies) => {
                        run.take(&export, replies)?;
                        run.go_on(export)?
                    }
                    None => run.start(export)?,
                };
                Ok((run, step))
            })
            .await
    }

    fn asking(&self) -> Asking {
        let capabilities = self.context.client_capabilities();
        let shows_forms = capabilities
            .and_then(|capabilities| capabilities.elicitation)
            .is_some_and(|elicitation| elicitation.supports_form());
        if shows_forms {
            Asking::InForms
        } else {
            self.asking_without_forms()
        }
    }

    fn asking_without_forms(&self) -> Asking {
        if self.options.may_pass_answers {
            Asking::InWords
        } else {
            Asking::Impossible
        }
    }

    fn asks_on_a_retry(&self) -> bool {
        self.context
            .protocol_version()
            .is_some_and(|version| !version.has_initialize())
    }

    async fn show_first(&self, forms: Vec<Form>) -> Result<Option<(String, Reply)>, ToolProblem> {
        let form = forms.into_iter().next().ok_or(ToolProblem::Internal)?;
        let id = form.id.clone();
        let answered = self.context.peer.create_elicitation(form.into_parameters());
        let answered = self
            .context
            .ct
            .run_until_cancelled(answered)
            .await
            .ok_or(ToolProblem::Cancelled)?;
        Ok(answered.ok().map(|result| (id, result.into())))
    }
}

fn ask_on_a_retry(forms: Vec<Form>, progress: &Progress) -> Result<CallToolResponse, ToolProblem> {
    let forms = forms.into_iter().zip(1_usize..).map(|(form, position)| {
        let place = format!("{position:03}{AFTER_POSITION}{}", form.id);
        (place, form.into_input_request())
    });
    let state = serde_json::to_string(progress).map_err(|_| ToolProblem::Internal)?;
    Ok(InputRequiredResult::new(Some(forms.collect()), Some(state)).into())
}
