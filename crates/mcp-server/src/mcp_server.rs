use std::sync::Arc;
use std::time::Duration;

use rmcp::handler::server::tool::{InputResponses, RequestState, ToolRouter, schema_for_output};
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::{CallToolResponse, Implementation, ServerCapabilities, ServerConfig};
use rmcp::service::RequestContext;
use rmcp::{RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use statementproof_application::JobId;
use statementproof_local_processor::{
    AssistantSettings, JobStatus, LocalProcessor, LocalWorkspace,
};
use tokio::io::{AsyncRead, AsyncWrite};

use crate::asked_questions::AskedQuestions;
use crate::export_conversation::{Earlier, ExportConversation};
use crate::instructions::instructions;
use crate::requests::{
    AnswerRequest, ExportRequest, JobRequest, ListRequest, Scope, WorkspaceRequest,
};
use crate::responses::{
    ExportList, ReviewList, Started, StatementList, Status, WorkspaceStatements,
};
use crate::tool_problem::ToolProblem;
use crate::workspace_access::WorkspaceAccess;

const LONGEST_WAIT: Duration = Duration::from_secs(50);
const ANSWER_QUESTIONS: &str = "answer_questions";

#[derive(Clone)]
pub(crate) struct McpServer {
    workspaces: WorkspaceAccess,
    asked: AskedQuestions,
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
        let workspaces = self.workspaces.all(|name, workspace| {
            let intake = workspace.take_in()?;
            let recorded = workspace.statements()?;
            Ok(WorkspaceStatements::new(name, &intake, &recorded))
        });
        Ok(Json(StatementList::new(workspaces.await?)))
    }

    #[tool(
        description = "Start processing every statement of a workspace in the background without \
            exporting it, or continue a job that was interrupted. To export, call export_statements \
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
        let started = self.workspaces.one(request.workspace, |name, workspace| {
            Ok(Started::new(name, &workspace.process()?))
        });
        started.await.map(Json)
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
        let status = self
            .workspaces
            .one(request.workspace, move |name, workspace| {
                let job = find_job(workspace, request.job_id.as_deref())?;
                Ok(Status::new(name, &job))
            });
        status.await.map(Json)
    }

    #[tool(
        description = "List the statements of a job that wait for the user, with reason codes, \
            without asking anything. export_statements asks the user about them. rows_left_out counts \
            the CSV rows that no statement covers now, and files_not_opened the files \
            StatementProof cannot open.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn list_review_items(
        &self,
        Parameters(request): Parameters<JobRequest>,
    ) -> Result<Json<ReviewList>, ToolProblem> {
        let items = self
            .workspaces
            .one(request.workspace, move |name, workspace| {
                let job = find_job(workspace, request.job_id.as_deref())?;
                Ok(ReviewList::new(name, &job, &workspace.left_out()?))
            });
        items.await.map(Json)
    }

    #[tool(
        description = "Export the user's statements as OFX, CSV or XLSX files. Processes every \
            statement, asks the user in a form for what the files leave open, checks the answers \
            and writes a file for each verified statement into the user's outbox. When state is running, call \
            it again. A PDF without a CSV is read by the AI model the user chose, which may be a \
            cloud service. Statements that wait for the user do not hold back the others.",
        output_schema = schema_for_output::<ExportList>(),
        annotations(
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    async fn export_statements(
        &self,
        Parameters(request): Parameters<ExportRequest>,
        RequestState(state): RequestState,
        InputResponses(replies): InputResponses,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ToolProblem> {
        let earlier =
            state.map(|state| Earlier::asked_on_a_retry(&state, replies.unwrap_or_default()));
        self.export(request, earlier, &context).await
    }

    #[tool(
        description = "Pass on what the user answered in the conversation to the questions of \
            export_statements, then continue the export. Pass only what the user said, exactly. The \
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
        let export = ExportRequest {
            workspace: request.workspace,
            scope: Scope::default(),
            formats: request.formats,
        };
        let earlier = Earlier::asked_in_words(request.question_id, request.answers);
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
            .with_instructions(instructions(self.options.may_pass_answers))
    }
}

impl McpServer {
    pub(crate) fn new(processor: Arc<LocalProcessor>, options: AssistantOptions) -> Self {
        let mut tool_router = Self::tool_router();
        if !options.may_pass_answers {
            tool_router.remove_route(ANSWER_QUESTIONS);
        }
        Self {
            workspaces: WorkspaceAccess::new(processor),
            asked: AskedQuestions::default(),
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
        let conversation = ExportConversation {
            workspaces: &self.workspaces,
            asked: &self.asked,
            options: self.options,
            context,
        };
        conversation.hold(request, earlier).await
    }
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
