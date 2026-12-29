use rusqlite::{Connection, params};

const SECONDS_IN_A_DAY: i64 = 86_400;
const FORGET: &str = "
    UPDATE statements SET details_forgotten = 1
    WHERE details_forgotten = 0
        AND (SELECT max(exported_at) FROM exports WHERE statement = statements.id)
            <= unixepoch() - ?1
        AND NOT EXISTS (
            SELECT 1 FROM current_transactions
            WHERE statement = statements.id AND NOT is_exported
        )";
const DELETE_FORGOTTEN: &str = "
    DELETE FROM transaction_revisions
    WHERE statement IN (SELECT id FROM statements WHERE details_forgotten)";
const DELETE_FORGOTTEN_READINGS: &str = "
    DELETE FROM ai_page_readings
    WHERE pdf_sha256 IN (
        SELECT sha256
        FROM job_item_sources
        JOIN job_items USING (job, position)
        JOIN statements ON statements.id = job_items.statement
        WHERE details_forgotten
    )";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Retention {
    #[default]
    Persistent,
    Hybrid {
        days_after_export: u16,
    },
    Stateless,
}

pub(crate) fn forget_old_details(
    connection: &mut Connection,
    retention: Retention,
) -> rusqlite::Result<()> {
    let Retention::Hybrid { days_after_export } = retention else {
        return Ok(());
    };
    let seconds = i64::from(days_after_export).saturating_mul(SECONDS_IN_A_DAY);
    let transaction = connection.transaction()?;
    transaction.execute(FORGET, params![seconds])?;
    transaction.execute(DELETE_FORGOTTEN, [])?;
    transaction.execute(DELETE_FORGOTTEN_READINGS, [])?;
    transaction.commit()
}
