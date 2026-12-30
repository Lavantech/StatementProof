use statementproof_application::StatementKey;

pub(super) fn days(key: &StatementKey) -> (String, String) {
    (
        key.period.first().to_string(),
        key.period.last().to_string(),
    )
}
