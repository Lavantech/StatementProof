use std::sync::Arc;

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use statementproof_application::{ExportScope, JobId};
use statementproof_local_processor::{JobStatus, LocalProcessor, LocalWorkspace};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::task::spawn_blocking;

use crate::responses::{
    ExportList, ReviewList, Started, StatementList, Status, WorkspaceStatements,
};
use crate::tool_problem::ToolProblem;

const INSTRUCTIONS: &str = "\
StatementProof turns bank statements on the user's computer into verified OFX files. \
To process statements, call process_statements, then get_status until the state is finished, \
then list_review_items, then export_ofx. \
Results contain only counts, dates, states and reason codes. \
You cannot approve, correct or see a transaction. \
A PDF without a CSV is read by the AI model the user chose in the configuration, never by you. \
When a statement needs review, tell the user the reason and that only they can resolve it, \
on the review page of StatementProof. \
When rows are left out or files cannot be opened, tell the user that the review page lists them. \
Never open that page, and never open, read or ask for the statement files, the outbox, the database, \
the configuration or the password yourself.";

#[derive(Debug, Clone)]
pub(crate) struct McpServer {
    pub(crate) processor: Arc<LocalProcessor>,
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

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Scope {
    #[default]
    NewAndCorrected,
    Everything,
}

pub async fn serve_assistant(
    processor: LocalProcessor,
    requests: impl AsyncRead + Send + Unpin + 'static,
    responses: impl AsyncWrite + Send + Unpin + 'static,
) -> Result<(), ServerStopped> {
    let server = McpServer {
        processor: Arc::new(processor),
    };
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
    }

    #[tool(
        description = "Start processing every statement of a workspace in the background, or \
            continue a job that was interrupted. A PDF without a CSV is read by the AI model the \
            user chose, which may be a cloud service. Returns a job ID for get_status. When \
            leaves_out_new_files is true, call it again after this job finished.",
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
        description = "List the statements of a job that wait for the user, with reason codes. \
            Only the user can resolve them. rows_left_out counts the CSV rows that no statement \
            covers now, and files_not_opened the files StatementProof cannot open.",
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
        description = "Write an OFX file for each verified statement into the user's outbox. \
            Statements that need review are left out.",
        annotations(
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn export_ofx(
        &self,
        Parameters(request): Parameters<ExportRequest>,
    ) -> Result<Json<ExportList>, ToolProblem> {
        let scope = match request.scope {
            Scope::NewAndCorrected => ExportScope::NewAndCorrected,
            Scope::Everything => ExportScope::Everything,
        };
        self.in_workspace(request.workspace, move |name, workspace| {
            Ok(ExportList::new(name, &workspace.export(scope)?))
        })
        .await
    }
}

#[tool_handler]
impl ServerHandler for McpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "statementproof",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(INSTRUCTIONS)
    }
}

impl McpServer {
    async fn in_workspace<T: Send + 'static>(
        &self,
        name: Option<String>,
        work: impl FnOnce(String, &LocalWorkspace) -> Result<T, ToolProblem> + Send + 'static,
    ) -> Result<Json<T>, ToolProblem> {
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
) -> Result<Json<T>, ToolProblem> {
    spawn_blocking(work)
        .await
        .map_err(|_| ToolProblem::Internal)?
        .map(Json)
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
