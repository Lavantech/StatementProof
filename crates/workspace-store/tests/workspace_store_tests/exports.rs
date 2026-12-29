use statementproof_application::{
    PublishedFile, StatementHistory, StatementRevision, StoreProblem,
};
use statementproof_domain::Fingerprint;
use statementproof_workspace_store::WorkspaceStore;

use crate::state::key;

pub(crate) fn export(
    store: &mut WorkspaceStore,
    revision: u32,
    positions: &[usize],
) -> Result<(), StoreProblem> {
    let exported = StatementRevision {
        key: key("1234", 3),
        revision,
    };
    let file = PublishedFile {
        name: "card-1234.ofx".to_owned(),
        fingerprint: Fingerprint::from_sha256([7; 32]),
    };
    store.record_export(&exported, &positions.iter().copied().collect(), &file)
}

pub(crate) fn not_exported(store: &WorkspaceStore) -> Vec<usize> {
    let statements = store.statements().unwrap();
    let details = statements[0].details.as_ref().unwrap();
    details.not_exported.iter().copied().collect()
}
