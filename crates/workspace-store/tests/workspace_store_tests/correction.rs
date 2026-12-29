use statementproof_application::{Correction, ItemResult, StatementRevision, VerifiedStatement};

pub(crate) fn correction(statement: VerifiedStatement, changed: &[usize]) -> ItemResult {
    ItemResult::Corrected(Correction {
        corrects: StatementRevision {
            key: statement.contents().key.clone(),
            revision: 1,
        },
        statement,
        changed: changed.iter().copied().collect(),
    })
}
