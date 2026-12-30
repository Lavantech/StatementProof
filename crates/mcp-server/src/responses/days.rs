use statementproof_application::StatementKey;
use statementproof_domain::Date;

pub(super) fn written(days: Option<(Date, Date)>) -> (Option<String>, Option<String>) {
    let (first, last) = days.unzip();
    (
        first.map(|day| day.to_string()),
        last.map(|day| day.to_string()),
    )
}

pub(super) fn days(key: &StatementKey) -> (String, String) {
    (
        key.period.first().to_string(),
        key.period.last().to_string(),
    )
}
