use schemars::JsonSchema;
use serde::Serialize;

#[derive(Serialize, JsonSchema)]
pub(crate) struct FolderAnswer {
    workspace: String,
    permission: Permission,
    #[serde(skip_serializing_if = "Option::is_none")]
    question: Option<String>,
}

#[derive(Clone, Copy, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Permission {
    Given,
    Refused,
    AskTheUser,
}

impl FolderAnswer {
    pub(crate) fn given(workspace: String) -> Self {
        Self::new(workspace, Permission::Given, None)
    }

    pub(crate) fn refused(workspace: String) -> Self {
        Self::new(workspace, Permission::Refused, None)
    }

    pub(crate) fn open(workspace: String, question: String) -> Self {
        Self::new(workspace, Permission::AskTheUser, Some(question))
    }

    fn new(workspace: String, permission: Permission, question: Option<String>) -> Self {
        Self {
            workspace,
            permission,
            question,
        }
    }
}
