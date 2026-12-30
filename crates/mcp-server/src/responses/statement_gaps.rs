use schemars::JsonSchema;
use serde::Serialize;
use statementproof_application::{RecordedStatement, find_gaps};

#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct Gap {
    reason: Reason,
    first_day: String,
    last_day: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Reason {
    StatementMissing,
    BalancesContradict,
}

pub(super) fn gaps_in(recorded: &[RecordedStatement]) -> Vec<Gap> {
    find_gaps(recorded)
        .into_iter()
        .map(|gap| {
            let (reason, first, last) = match gap.missing_days {
                Some(days) => (Reason::StatementMissing, days.first(), days.last()),
                None => (
                    Reason::BalancesContradict,
                    gap.earlier.revision.key.period.last(),
                    gap.later.revision.key.period.first(),
                ),
            };
            Gap {
                reason,
                first_day: first.to_string(),
                last_day: last.to_string(),
            }
        })
        .collect()
}
