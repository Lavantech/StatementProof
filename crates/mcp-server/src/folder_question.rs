use std::collections::BTreeMap;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use rmcp::handler::server::tool::IntoCallToolResult;
use rmcp::handler::server::wrapper::Json;
use rmcp::model::CallToolResponse;
use serde_json::Value;
use statementproof_local_workspace::{LocalWorkspace, PlannedFolder};

use crate::asked_questions::AskedQuestions;
use crate::form_window::{FormWindow, Reply, ask_on_a_retry, replies_on_a_retry};
use crate::questions::{
    Answers, Form, WHERE_TO_SAVE_FORM, reading_form, saving_form, where_to_save_form,
};
use crate::requests::{ExportFolderRequest, FolderRequest};
use crate::responses::FolderAnswer;
use crate::tool_problem::ToolProblem;
use crate::workspace_access::WorkspaceAccess;

pub(crate) struct FolderQuestion<'a> {
    pub(crate) workspace: &'a WorkspaceAccess,
    pub(crate) asked: &'a AskedQuestions,
    pub(crate) window: FormWindow<'a>,
}

enum ExportFolder {
    Named(PlannedFolder),
    Open { suggested: PathBuf },
}

impl ExportFolder {
    fn wanted(
        workspace: &LocalWorkspace,
        named: Option<&Path>,
    ) -> Result<Option<Self>, ToolProblem> {
        let Some(named) = named else {
            let suggested = workspace.suggested_export_folder()?;
            return Ok(Some(Self::Open { suggested }));
        };
        let planned = workspace.plan_export_folder(named)?;
        let is_used = workspace.saves_exports_in(&planned)?;
        Ok((!is_used).then_some(Self::Named(planned)))
    }
}

impl FolderQuestion<'_> {
    pub(crate) async fn ask_to_read(
        &self,
        request: FolderRequest,
        replies: BTreeMap<String, Value>,
    ) -> Result<CallToolResponse, ToolProblem> {
        let folder = self
            .workspace
            .run(move |workspace| Ok(workspace.find_folder(Path::new(&request.folder))?))
            .await?;
        if folder.is_permitted {
            return answer(FolderAnswer::given());
        }
        let form = reading_form(&folder.real_path);
        let is_agreed = request.user_agreed && self.asked.forget(&form.id);
        if let ControlFlow::Break(response) = self.agreement(form, replies, is_agreed).await? {
            return Ok(response);
        }
        self.workspace
            .run(move |workspace| Ok(workspace.permit(&folder.real_path)?))
            .await?;
        answer(FolderAnswer::given())
    }

    pub(crate) async fn ask_where_to_save(
        &self,
        request: ExportFolderRequest,
        replies: BTreeMap<String, Value>,
    ) -> Result<CallToolResponse, ToolProblem> {
        let named = request.folder.map(PathBuf::from);
        let wanted = self
            .workspace
            .run(move |workspace| ExportFolder::wanted(workspace, named.as_deref()))
            .await?;
        let Some(wanted) = wanted else {
            return answer(FolderAnswer::given());
        };
        let form = match &wanted {
            ExportFolder::Named(planned) => saving_form(planned),
            ExportFolder::Open { suggested } => where_to_save_form(suggested),
        };
        let is_agreed = request.user_agreed
            && (self.asked.forget(WHERE_TO_SAVE_FORM) || self.asked.forget(&form.id));
        let answers = match self.agreement(form, replies, is_agreed).await? {
            ControlFlow::Continue(answers) => answers,
            ControlFlow::Break(response) => return Ok(response),
        };
        self.workspace
            .run(move |workspace| {
                let folder = match wanted {
                    ExportFolder::Named(planned) => planned,
                    ExportFolder::Open { suggested } => {
                        let typed = answers.export_folder().unwrap_or(&suggested);
                        workspace.plan_export_folder(typed)?
                    }
                };
                Ok(workspace.save_exports_in(&folder)?)
            })
            .await?;
        answer(FolderAnswer::given())
    }

    async fn agreement(
        &self,
        form: Form,
        replies: BTreeMap<String, Value>,
        is_agreed_in_words: bool,
    ) -> Result<ControlFlow<CallToolResponse, Answers>, ToolProblem> {
        let mut replies = replies_on_a_retry(replies).into_iter();
        let reply = if !self.window.exists() {
            None
        } else if let Some(reply) = replies.find(|(id, _)| *id == form.id) {
            Some(reply)
        } else if self.window.answers_on_a_retry() {
            return Ok(ControlFlow::Break(ask_on_a_retry(vec![form], None)));
        } else {
            self.window.show(form.clone()).await?
        };
        Ok(match reply {
            Some((_, Reply::Answered(answers))) => ControlFlow::Continue(answers),
            Some(_) => ControlFlow::Break(answer(FolderAnswer::refused())?),
            None if is_agreed_in_words => ControlFlow::Continue(Answers::default()),
            None => {
                self.asked.remember(std::slice::from_ref(&form));
                ControlFlow::Break(answer(FolderAnswer::open(form.message))?)
            }
        })
    }
}

fn answer(answer: FolderAnswer) -> Result<CallToolResponse, ToolProblem> {
    let result = Json(answer).into_call_tool_result();
    result.map_err(|_| ToolProblem::Internal)
}
