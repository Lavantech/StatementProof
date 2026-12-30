use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use rmcp::handler::server::tool::{
    InputResponses, IntoCallToolResult, RequestState, ToolRouter, schema_for_output,
};
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::{
    CallToolResponse, ElicitResult, Implementation, InputRequiredResult, ServerCapabilities,
    ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use statementproof_application::{ExportScope, JobId};
use statementproof_local_processor::{
    AssistantSettings, JobStatus, LocalProcessor, LocalWorkspace,
};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::task::spawn_blocking;

use crate::export_run::{Asking, Export, ExportRun, Progress, Reply, Step};
use crate::questions::Form;
use crate::responses::{
    ExportList, ReviewList, Started, StatementList, Status, WorkspaceStatements,
};
use crate::tool_problem::ToolProblem;

const LONGEST_WAIT: Duration = Duration::from_secs(50);
const MOST_FORMS: usize = 200;
const AFTER_POSITION: char = '-';
const ANSWER_QUESTIONS: &str = "answer_questions";

const INSTRUCTIONS: &str = "\
StatementProof turns bank statements on the user's computer into verified OFX files. \
When the user wants to export statements, call export_ofx. It does everything: it processes the \
statements, asks the user what is missing, checks the answers and writes the files. \
It asks in a form that the user's assistant shows. The answers go straight to StatementProof, and \
you never see them. \
When state is running, call export_ofx again until it is finished. \
Results contain only counts, dates, states and reason codes. \
You cannot approve, correct or see a transaction. \
A PDF without a CSV is read by the AI model the user chose in the configuration, never by you. \
When something is still waiting, tell the user the reason in plain words. Offer to call \
export_ofx again when its question is not_answered. \
Also tell the user about rows_left_out and files_not_opened. \
Never make up a missing value. \
Never open, read or ask for the statement files, the outbox, the database or the configuration \
yourself.";

const ONLY_FORMS: &str = " \
Never ask the user for a missing value yourself. When a question is not_possible, this assistant \
cannot show forms, so tell the user to use one that can.";

const ALSO_WORDS: &str = " \
When a result has questions, ask the user each of them in the conversation, and pass the exact \
answers to answer_questions.";

type Earlier = (ExportRun, Vec<(String, Reply)>);

#[derive(Clone)]
pub(crate) struct McpServer {
    processor: Arc<LocalProcessor>,
    options: AssistantOptions,
    tool_router: ToolRouter<Self>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssistantOptions {
    pub may_pass_answers: bool,
    pub longest_wait: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerStopped;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ListRequest {}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct WorkspaceRequest {
    #[schemars(description = "Workspace name. Needed only when there are several.")]
    workspace: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct JobRequest {
    #[schemars(description = "Workspace name. Needed only when there are several.")]
    workspace: Option<String>,
    #[schemars(description = "Job ID from process_statements. The latest job when left out.")]
    job_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ExportRequest {
    #[schemars(description = "Workspace name. Needed only when there are several.")]
    workspace: Option<String>,
    #[serde(default)]
    #[schemars(description = "new_and_corrected leaves out everything exported before.")]
    scope: Scope,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AnswerRequest {
    #[schemars(description = "Workspace name. Needed only when there are several.")]
    workspace: Option<String>,
    #[schemars(description = "The question_id of the questions the user answered.")]
    question_id: String,
    #[schemars(
        description = "What the user answered, by the name under ask_for. Leave out what the user \
            did not say. Never guess."
    )]
    answers: BTreeMap<String, String>,
}

#[derive(Debug, Default, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Scope {
    #[default]
    NewAndCorrected,
    Everything,
}

impl From<AssistantSettings> for AssistantOptions {
    fn from(settings: AssistantSettings) -> Self {
        Self {
            may_pass_answers: settings.may_pass_answers,
            longest_wait: LONGEST_WAIT,
        }
    }
}

pub async fn serve_assistant(
    processor: LocalProcessor,
    options: AssistantOptions,
    requests: impl AsyncRead + Send + Unpin + 'static,
    responses: impl AsyncWrite + Send + Unpin + 'static,
) -> Result<(), ServerStopped> {
    let server = McpServer::new(Arc::new(processor), options);
    let running = server
        .serve((requests, responses))
        .await
        .map_err(|_| ServerStopped)?;
    running.waiting().await.map_err(|_| ServerStopped)?;
    Ok(())
}

#[tool_router]
impl McpServer {
    #[tool(
        description = "Count the statement files in each workspace and show the days and number \
            of transactions of every recorded statement. Changes nothing.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn list_statements(
        &self,
        _: Parameters<ListRequest>,
    ) -> Result<Json<StatementList>, ToolProblem> {
        let processor = Arc::clone(&self.processor);
        run_blocking(move || {
            let workspaces = processor.workspaces().iter().map(|(name, workspace)| {
                let intake = workspace.take_in()?;
                let recorded = workspace.statements()?;
                Ok(WorkspaceStatements::new(name.clone(), &intake, &recorded))
            });
            let workspaces = workspaces.collect::<Result<_, ToolProblem>>()?;
            Ok(StatementList::new(workspaces))
        })
        .await
        .map(Json)
    }

    #[tool(
        description = "Start processing every statement of a workspace in the background without \
            exporting it, or continue a job that was interrupted. To export, call export_ofx \
            instead. A PDF without a CSV is read by the AI model the user chose, which may be a \
            cloud service. Returns a job ID for get_status. When leaves_out_new_files is true, \
            call it again after this job finished.",
        annotations(
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    async fn process_statements(
        &self,
        Parameters(request): Parameters<WorkspaceRequest>,
    ) -> Result<Json<Started>, ToolProblem> {
        self.in_workspace(request.workspace, |name, workspace| {
            Ok(Started::new(name, &workspace.process()?))
        })
        .await
    }

    #[tool(
        description = "Report the progress and the results of a job as counts. When stopped_by has a \
            value, tell the user that reason before you continue the job.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn get_status(
        &self,
        Parameters(request): Parameters<JobRequest>,
    ) -> Result<Json<Status>, ToolProblem> {
        self.in_workspace(request.workspace, move |name, workspace| {
            Ok(Status::new(
                name,
                &find_job(workspace, request.job_id.as_deref())?,
            ))
        })
        .await
    }

    #[tool(
        description = "List the statements of a job that wait for the user, with reason codes, \
            without asking anything. export_ofx asks the user about them. rows_left_out counts \
            the CSV rows that no statement covers now, and files_not_opened the files \
            StatementProof cannot open.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn list_review_items(
        &self,
        Parameters(request): Parameters<JobRequest>,
    ) -> Result<Json<ReviewList>, ToolProblem> {
        self.in_workspace(request.workspace, move |name, workspace| {
            let job = find_job(workspace, request.job_id.as_deref())?;
            Ok(ReviewList::new(name, &job, &workspace.left_out()?))
        })
        .await
    }

    #[tool(
        description = "Export the user's statements as OFX files. Processes every statement, asks \
            the user in a form for what the files leave open, checks the answers and writes a \
            file for each verified statement into the user's outbox. When state is running, call \
            it again. A PDF without a CSV is read by the AI model the user chose, which may be a \
            cloud service. Statements that wait for the user do not hold back the others.",
        output_schema = schema_for_output::<ExportList>(),
        annotations(
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    async fn export_ofx(
        &self,
        Parameters(request): Parameters<ExportRequest>,
        RequestState(state): RequestState,
        InputResponses(replies): InputResponses,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ToolProblem> {
        let earlier = state.map(|state| {
            let replies = read_replies(replies.unwrap_or_default());
            (ExportRun::after(&state), replies)
        });
        self.export(request, earlier, &context).await
    }

    #[tool(
        description = "Pass on what the user answered in the conversation to the questions of \
            export_ofx, then continue the export. Pass only what the user said, exactly. The \
            answers are checked against the statement, and nothing is saved when they do not fit.",
        output_schema = schema_for_output::<ExportList>(),
        annotations(
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    async fn answer_questions(
        &self,
        Parameters(request): Parameters<AnswerRequest>,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ToolProblem> {
        let reply = Reply::Answered(request.answers.into());
        let export = ExportRequest {
            workspace: request.workspace,
            scope: Scope::default(),
        };
        let earlier = (ExportRun::default(), vec![(request.question_id, reply)]);
        self.export(export, Some(earlier), &context).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for McpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "statementproof",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(format!(
                "{INSTRUCTIONS}{}",
                if self.options.may_pass_answers {
                    ALSO_WORDS
                } else {
                    ONLY_FORMS
                }
            ))
    }
}

impl McpServer {
    pub(crate) fn new(processor: Arc<LocalProcessor>, options: AssistantOptions) -> Self {
        let mut tool_router = Self::tool_router();
        if !options.may_pass_answers {
            tool_router.remove_route(ANSWER_QUESTIONS);
        }
        Self {
            processor,
            options,
            tool_router,
        }
    }

    async fn export(
        &self,
        request: ExportRequest,
        earlier: Option<Earlier>,
        context: &RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ToolProblem> {
        let mut asking = self.asking(context);
        let (mut run, mut replies) = earlier.unzip();
        let mut forms_shown: usize = 0;
        loop {
            let (current, step) = self
                .advance(&request, run.unwrap_or_default(), replies, asking)
                .await?;
            let forms = match step {
                Step::Done(exported) => {
                    let result = Json(exported).into_call_tool_result();
                    return result.map_err(|_| ToolProblem::Internal);
                }
                Step::Ask(forms) => forms,
            };
            if asks_on_a_retry(context) {
                return ask_on_a_retry(forms, &current.progress);
            }
            let mut current = current;
            replies = match show_first(forms, context).await? {
                Some(reply) => Some(vec![reply]),
                None => {
                    asking = self.asking_without_forms();
                    Some(Vec::new())
                }
            };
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
        let scope = match request.scope {
            Scope::NewAndCorrected => ExportScope::NewAndCorrected,
            Scope::Everything => ExportScope::Everything,
        };
        let longest_wait = self.options.longest_wait;
        self.with_workspace(request.workspace.clone(), move |name, workspace| {
            let export = Export {
                name,
                workspace,
                scope,
                asking,
                longest_wait,
            };
            let step = match replies {
                Some(replies) => {
                    run.take(workspace, replies)?;
                    run.go_on(export)?
                }
                None => run.start(export)?,
            };
            Ok((run, step))
        })
        .await
    }

    fn asking(&self, context: &RequestContext<RoleServer>) -> Asking {
        let capabilities = context.client_capabilities();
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

    async fn in_workspace<T: Send + 'static>(
        &self,
        name: Option<String>,
        work: impl FnOnce(String, &LocalWorkspace) -> Result<T, ToolProblem> + Send + 'static,
    ) -> Result<Json<T>, ToolProblem> {
        self.with_workspace(name, work).await.map(Json)
    }

    async fn with_workspace<T: Send + 'static>(
        &self,
        name: Option<String>,
        work: impl FnOnce(String, &LocalWorkspace) -> Result<T, ToolProblem> + Send + 'static,
    ) -> Result<T, ToolProblem> {
        let processor = Arc::clone(&self.processor);
        run_blocking(move || {
            let workspaces = processor.workspaces();
            let (name, workspace) = match name {
                Some(name) => workspaces
                    .get_key_value(&name)
                    .ok_or(ToolProblem::UnknownWorkspace)?,
                None => workspaces
                    .first_key_value()
                    .filter(|_| workspaces.len() == 1)
                    .ok_or(ToolProblem::WorkspaceRequired)?,
            };
            work(name.clone(), workspace)
        })
        .await
    }
}

async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ToolProblem> + Send + 'static,
) -> Result<T, ToolProblem> {
    spawn_blocking(work)
        .await
        .map_err(|_| ToolProblem::Internal)?
}

fn asks_on_a_retry(context: &RequestContext<RoleServer>) -> bool {
    context
        .protocol_version()
        .is_some_and(|version| !version.has_initialize())
}

fn ask_on_a_retry(forms: Vec<Form>, progress: &Progress) -> Result<CallToolResponse, ToolProblem> {
    let forms = forms.into_iter().zip(1_usize..).map(|(form, position)| {
        let place = format!("{position:03}{AFTER_POSITION}{}", form.id);
        (place, form.into_input_request())
    });
    let state = serde_json::to_string(progress).map_err(|_| ToolProblem::Internal)?;
    Ok(InputRequiredResult::new(Some(forms.collect()), Some(state)).into())
}

fn read_replies(replies: BTreeMap<String, Value>) -> Vec<(String, Reply)> {
    let replies = replies.into_iter().filter_map(|(place, reply)| {
        let (_, id) = place.split_once(AFTER_POSITION)?;
        let reply: ElicitResult = serde_json::from_value(reply).ok()?;
        Some((id.to_owned(), reply.into()))
    });
    replies.collect()
}

async fn show_first(
    forms: Vec<Form>,
    context: &RequestContext<RoleServer>,
) -> Result<Option<(String, Reply)>, ToolProblem> {
    let form = forms.into_iter().next().ok_or(ToolProblem::Internal)?;
    let id = form.id.clone();
    let answered = context.peer.create_elicitation(form.into_parameters());
    let answered = context
        .ct
        .run_until_cancelled(answered)
        .await
        .ok_or(ToolProblem::Cancelled)?;
    Ok(answered.ok().map(|result| (id, result.into())))
}

fn find_job(workspace: &LocalWorkspace, id: Option<&str>) -> Result<JobStatus, ToolProblem> {
    let missing = if id.is_some() {
        ToolProblem::UnknownJob
    } else {
        ToolProblem::NoJobYet
    };
    let id = id
        .map(|id| JobId::parse(id).ok_or(ToolProblem::UnknownJob))
        .transpose()?;
    workspace.job(id.as_ref())?.ok_or(missing)
}
