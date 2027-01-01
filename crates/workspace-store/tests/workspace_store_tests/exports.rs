use std::collections::{BTreeMap, BTreeSet};

use statementproof_application::ExportFormat::{self, Ofx};
use statementproof_application::{
    PublishedFile, StatementHistory, StatementRevision, StoreProblem,
};
use statementproof_domain::Fingerprint;
use statementproof_workspace_store::WorkspaceStore;

use crate::state::key;

pub(crate) const FOLDER: &str = "/exports";

pub(crate) fn export(
    store: &mut WorkspaceStore,
    revision: u32,
    positions: &[usize],
) -> Result<(), StoreProblem> {
    export_as(Ofx, store, revision, positions)
}

pub(crate) fn export_as(
    format: ExportFormat,
    store: &mut WorkspaceStore,
    revision: u32,
    positions: &[usize],
) -> Result<(), StoreProblem> {
    let exported = StatementRevision {
        key: key("1234", 3),
        revision,
    };
    let file = PublishedFile {
        folder: FOLDER.into(),
        name: format!("card-1234.{}", format.code()),
        fingerprint: Fingerprint::from_sha256([7; 32]),
    };
    let positions = positions.iter().copied().collect();
    store.record_export(&exported, format, &positions, &file)
}

pub(crate) fn exported(store: &WorkspaceStore) -> Vec<(ExportFormat, BTreeSet<usize>)> {
    let statements = store.statements().unwrap();
    let mut exported: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for export in &statements[0].exports {
        let positions = exported.entry(export.format).or_default();
        positions.extend(&export.positions);
    }
    exported.into_iter().collect()
}

pub(crate) fn not_exported(store: &WorkspaceStore) -> Vec<usize> {
    let statements = store.statements().unwrap();
    statements[0].never_exported().into_iter().collect()
}
