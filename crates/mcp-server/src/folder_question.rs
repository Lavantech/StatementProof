use std::collections::BTreeMap;

use rmcp::handler::server::tool::IntoCallToolResult;
use rmcp::handler::server::wrapper::Json;
use rmcp::model::CallToolResponse;
use serde_json::Value;

use crate::asked_questions::AskedQuestions;
use crate::form_window::{FormWindow, Reply, ask_on_a_retry, replies_on_a_retry};
use crate::questions::folder_form;
use crate::requests::FolderRequest;
use crate::responses::FolderAnswer;
use crate::tool_problem::ToolProblem;
use crate::workspace_access::WorkspaceAccess;

pub(crate) struct FolderQuestion<'a> {
    pub(crate) workspaces: &'a WorkspaceAccess,
    pub(crate) asked: &'a AskedQuestions,
    pub(crate) window: FormWindow<'a>,
}

impl FolderQuestion<'_> {
    pub(crate) async fn ask(
        &self,
        request: FolderRequest,
        replies: BTreeMap<String, Value>,
    ) -> Result<CallToolResponse, ToolProblem> {
        let folder = self
            .workspaces
            .find_folder(request.workspace, request.folder);
        let (workspace, folder) = folder.await?;
        if folder.is_permitted {
            return answer(FolderAnswer::given(workspace));
        }
        let form = folder_form(&folder.real_path);
        let mut replies = replies_on_a_retry(replies).into_iter();
        let reply = if !self.window.exists() {
            None
        } else if let Some(reply) = replies.find(|(id, _)| *id == form.id) {
            Some(reply)
        } else if self.window.answers_on_a_retry() {
            return Ok(ask_on_a_retry(vec![form], None));
        } else {
            self.window.show(form.clone()).await?
        };
        let is_given = match reply {
            Some((_, reply)) => matches!(reply, Reply::Answered(_)),
            None if request.user_agreed && self.asked.forget(&workspace, &form.id) => true,
            None => {
                self.asked.remember(&workspace, std::slice::from_ref(&form));
                return answer(FolderAnswer::open(workspace, form.message));
            }
        };
        if !is_given {
            return answer(FolderAnswer::refused(workspace));
        }
        let permitted = self.workspaces.permit(workspace.clone(), folder.real_path);
        permitted.await?;
        answer(FolderAnswer::given(workspace))
    }
}

fn answer(answer: FolderAnswer) -> Result<CallToolResponse, ToolProblem> {
    let result = Json(answer).into_call_tool_result();
    result.map_err(|_| ToolProblem::Internal)
}
