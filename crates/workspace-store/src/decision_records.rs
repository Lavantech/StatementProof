use std::collections::BTreeSet;

use rusqlite::types::FromSqlError;
use rusqlite::{Connection, Row, params};
use statementproof_application::{
    Confirmation, ConfirmedStatement, DecisionStore, OwnerDecision, OwnerDecisions, StoreProblem,
};
use statementproof_domain::{AmountOwed, Date, StatementPeriod};

use crate::WorkspaceStore;
use crate::stored_values::Stored;
use crate::workspace_store::store_problem;

impl DecisionStore for WorkspaceStore {
    fn decisions(&self) -> Result<OwnerDecisions, StoreProblem> {
        read_decisions(&self.connection()).map_err(store_problem)
    }

    fn record_decision(&mut self, decision: &OwnerDecision) -> Result<(), StoreProblem> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(store_problem)?;
        let OwnerDecision {
            pdf,
            revision,
            statement,
        } = decision;
        transaction
            .execute(
                "INSERT INTO owner_decisions
                (pdf_sha256, revision, account_digits, first_day, last_day, opening_cents,
                    closing_cents, balance_date, currency)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    pdf.sha256().as_slice(),
                    revision,
                    statement
                        .account
                        .as_ref()
                        .map(|account| account.last_digits()),
                    statement.period.map(|period| period.first().to_string()),
                    statement.period.map(|period| period.last().to_string()),
                    statement.opening_balance.map(AmountOwed::cents),
                    statement.closing_balance.map(AmountOwed::cents),
                    statement.balance_date.map(|date| date.to_string()),
                    statement.currency.map(|currency| currency.code()),
                ],
            )
            .map_err(store_problem)?;
        let id = transaction.last_insert_rowid();
        for confirmation in &statement.confirmations {
            transaction
                .execute(
                    "INSERT INTO owner_confirmations (decision, confirmation) VALUES (?1, ?2)",
                    params![id, confirmation.code()],
                )
                .map_err(store_problem)?;
        }
        transaction.commit().map_err(store_problem)
    }
}

fn read_decisions(connection: &Connection) -> rusqlite::Result<OwnerDecisions> {
    connection
        .prepare_cached("SELECT * FROM current_decisions")?
        .query_map([], |row| {
            let Stored(pdf) = row.get("pdf_sha256")?;
            Ok(OwnerDecision {
                pdf,
                revision: row.get("revision")?,
                statement: read_statement_facts(connection, row)?,
            })
        })?
        .collect()
}

fn read_confirmations(
    connection: &Connection,
    decision: i64,
) -> rusqlite::Result<BTreeSet<Confirmation>> {
    connection
        .prepare_cached("SELECT confirmation FROM owner_confirmations WHERE decision = ?1")?
        .query_map([decision], |row| {
            let code: String = row.get(0)?;
            Confirmation::from_code(&code).ok_or(FromSqlError::InvalidType.into())
        })?
        .collect()
}

fn read_statement_facts(
    connection: &Connection,
    row: &Row<'_>,
) -> rusqlite::Result<ConfirmedStatement> {
    let first: Option<Date> = optional(row, "first_day")?;
    let last: Option<Date> = optional(row, "last_day")?;
    let period = first
        .zip(last)
        .map(|(first, last)| StatementPeriod::new(first, last).ok_or(FromSqlError::InvalidType))
        .transpose()?;
    let balance = |column| -> rusqlite::Result<Option<AmountOwed>> {
        let cents: Option<i64> = row.get(column)?;
        Ok(cents.map(AmountOwed::from_cents))
    };
    Ok(ConfirmedStatement {
        account: optional(row, "account_digits")?,
        period,
        opening_balance: balance("opening_cents")?,
        closing_balance: balance("closing_cents")?,
        balance_date: optional(row, "balance_date")?,
        currency: optional(row, "currency")?,
        confirmations: read_confirmations(connection, row.get("id")?)?,
    })
}

fn optional<T>(row: &Row<'_>, column: &str) -> rusqlite::Result<Option<T>>
where
    Stored<T>: rusqlite::types::FromSql,
{
    let value: Option<Stored<T>> = row.get(column)?;
    Ok(value.map(|Stored(value)| value))
}
