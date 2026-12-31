use schemars::JsonSchema;
use serde::Serialize;

#[derive(Serialize, JsonSchema)]
pub(crate) struct FolderAnswer {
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
    pub(crate) fn given() -> Self {
        Self::new(Permission::Given, None)
    }

    pub(crate) fn refused() -> Self {
        Self::new(Permission::Refused, None)
    }

    pub(crate) fn open(question: String) -> Self {
        Self::new(Permission::AskTheUser, Some(question))
    }

    fn new(permission: Permission, question: Option<String>) -> Self {
        Self {
            permission,
            question,
        }
    }
}
