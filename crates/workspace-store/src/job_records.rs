use std::collections::BTreeSet;

use rusqlite::types::FromSqlError;
use rusqlite::{Connection, OptionalExtension, Row, params};
use statementproof_application::{
    ItemOutcome, ItemResult, Job, JobId, JobItem, JobStore, ReviewCause, SourceSet, StatementKey,
    StoreProblem,
};
use statementproof_domain::{Date, Fingerprint, StatementPeriod};

use crate::WorkspaceStore;
use crate::statement_records::{find_statement, insert_correction, insert_statement};
use crate::stored_values::Stored;
use crate::workspace_store::store_problem;

const RECORDED: &str = "recorded";
const UNCHANGED: &str = "unchanged";
const CORRECTED: &str = "corrected";
const NEEDS_REVIEW: &str = "needs_review";

impl JobStore for WorkspaceStore {
    fn start_job(&mut self, items: &[SourceSet]) -> Result<JobId, StoreProblem> {
        self.forget_old_details().map_err(store_problem)?;
        let transaction = self.connection.transaction().map_err(store_problem)?;
        let (number, id): (i64, String) = transaction
            .query_row(
                "INSERT INTO jobs DEFAULT VALUES RETURNING number, id",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(store_problem)?;
        for (position, sources) in items.iter().enumerate() {
            transaction
                .execute(
                    "INSERT INTO job_items (job, position) VALUES (?1, ?2)",
                    params![number, position],
                )
                .map_err(store_problem)?;
            for source in sources {
                transaction
                    .execute(
                        "INSERT INTO job_item_sources (job, position, sha256) VALUES (?1, ?2, ?3)",
                        params![number, position, source.sha256().as_slice()],
                    )
                    .map_err(store_problem)?;
            }
        }
        transaction.commit().map_err(store_problem)?;
        JobId::parse(&id).ok_or(StoreProblem::Damaged)
    }

    fn job(&self, id: &JobId) -> Result<Option<Job>, StoreProblem> {
        read_job(
            &self.connection,
            "SELECT number, id FROM jobs WHERE id = ?1",
            &[&id.to_string()],
        )
        .map_err(store_problem)
    }

    fn latest_job(&self) -> Result<Option<Job>, StoreProblem> {
        read_job(
            &self.connection,
            "SELECT number, id FROM jobs ORDER BY number DESC LIMIT 1",
            &[],
        )
        .map_err(store_problem)
    }

    fn finish_item(
        &mut self,
        job: &JobId,
        position: usize,
        result: &ItemResult,
    ) -> Result<(), StoreProblem> {
        let transaction = self.connection.transaction().map_err(store_problem)?;
        let (outcome, statement) = match result {
            ItemResult::New(statement) => {
                (RECORDED, Some(insert_statement(&transaction, statement)?))
            }
            ItemResult::Unchanged(key) => (UNCHANGED, Some(find_statement(&transaction, key)?)),
            ItemResult::Corrected(correction) => (
                CORRECTED,
                Some(insert_correction(&transaction, correction)?),
            ),
            ItemResult::NeedsReview(_) => (NEEDS_REVIEW, None),
        };
        let finished = transaction
            .execute(
                "UPDATE job_items SET outcome = ?3, statement = ?4
                WHERE job = (SELECT number FROM jobs WHERE id = ?1) AND position = ?2",
                params![job.to_string(), position, outcome, statement],
            )
            .map_err(store_problem)?;
        if finished != 1 {
            return Err(StoreProblem::ChangedMeanwhile);
        }
        if let ItemResult::NeedsReview(causes) = result {
            for cause in causes {
                transaction
                    .execute(
                        "INSERT INTO job_item_causes (job, position, cause)
                        SELECT number, ?2, ?3 FROM jobs WHERE id = ?1",
                        params![job.to_string(), position, cause.code()],
                    )
                    .map_err(store_problem)?;
            }
        }
        transaction.commit().map_err(store_problem)
    }
}

fn read_job(
    connection: &Connection,
    query: &str,
    parameters: &[&dyn rusqlite::ToSql],
) -> rusqlite::Result<Option<Job>> {
    let found: Option<(i64, String)> = connection
        .query_row(query, parameters, |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let Some((number, id)) = found else {
        return Ok(None);
    };
    let id = JobId::parse(&id).ok_or(FromSqlError::InvalidType)?;
    let mut query = connection.prepare_cached(
        "SELECT position, outcome, account_digits, currency, first_day, last_day
        FROM job_items LEFT JOIN statements ON statements.id = job_items.statement
        WHERE job = ?1 ORDER BY position",
    )?;
    let items = query
        .query_map([number], |row| {
            let position: i64 = row.get("position")?;
            let outcome: Option<String> = row.get("outcome")?;
            let outcome = match outcome.as_deref() {
                None => None,
                Some(RECORDED) => Some(ItemOutcome::Recorded(statement_key(row)?)),
                Some(UNCHANGED) => Some(ItemOutcome::Unchanged(statement_key(row)?)),
                Some(CORRECTED) => Some(ItemOutcome::Corrected(statement_key(row)?)),
                Some(NEEDS_REVIEW) => Some(ItemOutcome::NeedsReview(read_causes(
                    connection, number, position,
                )?)),
                Some(_) => return Err(FromSqlError::InvalidType.into()),
            };
            Ok(JobItem {
                sources: read_sources(connection, number, position)?,
                outcome,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(Job { id, items }))
}

pub(crate) fn statement_key(row: &Row<'_>) -> rusqlite::Result<StatementKey> {
    let Stored(account) = row.get("account_digits")?;
    let Stored(currency) = row.get("currency")?;
    let Stored(first): Stored<Date> = row.get("first_day")?;
    let Stored(last): Stored<Date> = row.get("last_day")?;
    Ok(StatementKey {
        account,
        currency,
        period: StatementPeriod::new(first, last).ok_or(FromSqlError::InvalidType)?,
    })
}

fn read_sources(connection: &Connection, job: i64, position: i64) -> rusqlite::Result<SourceSet> {
    connection
        .prepare_cached("SELECT sha256 FROM job_item_sources WHERE job = ?1 AND position = ?2")?
        .query_map(params![job, position], |row| {
            let Stored(source): Stored<Fingerprint> = row.get(0)?;
            Ok(source)
        })?
        .collect()
}

fn read_causes(
    connection: &Connection,
    job: i64,
    position: i64,
) -> rusqlite::Result<BTreeSet<ReviewCause>> {
    connection
        .prepare_cached("SELECT cause FROM job_item_causes WHERE job = ?1 AND position = ?2")?
        .query_map(params![job, position], |row| {
            let code: String = row.get(0)?;
            ReviewCause::from_code(&code).ok_or(FromSqlError::InvalidType.into())
        })?
        .collect()
}
