use std::collections::BTreeSet;

use rusqlite::types::FromSqlError;
use rusqlite::{Connection, Row, params};
use statementproof_application::{
    Confirmation, ConfirmedColumns, ConfirmedFacts, ConfirmedStatement, DateOrder, DecisionStore,
    MatchedColumn, OwnerDecision, OwnerDecisions, SourceSet, StatementField, StoreProblem,
};
use statementproof_domain::{AmountOwed, Date, Fingerprint, SourceSign, StatementPeriod};

use crate::WorkspaceStore;
use crate::column_match_records::read_field;
use crate::stored_values::Stored;
use crate::workspace_store::store_problem;

const BETWEEN_SOURCES: &str = ",";
const MONTH_FIRST: &str = "month_first";
const DAY_FIRST: &str = "day_first";
const PURCHASES_POSITIVE: &str = "purchases_positive";
const PURCHASES_NEGATIVE: &str = "purchases_negative";
const NOT_USED: &str = "not_used";

impl DecisionStore for WorkspaceStore {
    fn decisions(&self) -> Result<OwnerDecisions, StoreProblem> {
        read_decisions(&self.connection).map_err(store_problem)
    }

    fn record_decision(&mut self, decision: &OwnerDecision) -> Result<(), StoreProblem> {
        let transaction = self.connection.transaction().map_err(store_problem)?;
        let OwnerDecision {
            sources,
            revision,
            csv,
            statement,
        } = decision;
        transaction
            .execute(
                "INSERT INTO owner_decisions
                (sources, revision, csv_currency, csv_date_order, csv_source_sign, has_csv_columns,
                    account_digits, first_day, last_day, opening_cents, closing_cents,
                    balance_date, currency)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    write_sources(sources),
                    revision,
                    csv.currency.map(|currency| currency.code()),
                    csv.date_order.map(write_date_order),
                    csv.source_sign.map(write_source_sign),
                    csv.columns.is_some(),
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
        for (position, (name, field)) in write_columns(csv.columns.as_ref()).enumerate() {
            transaction
                .execute(
                    "INSERT INTO owner_decision_columns (decision, position, name, field)
                    VALUES (?1, ?2, ?3, ?4)",
                    params![id, position, name, field],
                )
                .map_err(store_problem)?;
        }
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
        .prepare_cached("SELECT * FROM current_decisions ORDER BY id")?
        .query_map([], |row| {
            Ok(OwnerDecision {
                sources: read_sources(&row.get::<_, String>("sources")?)?,
                revision: row.get("revision")?,
                csv: read_csv_facts(connection, row)?,
                statement: read_statement_facts(connection, row)?,
            })
        })?
        .collect()
}

fn read_csv_facts(connection: &Connection, row: &Row<'_>) -> rusqlite::Result<ConfirmedFacts> {
    let has_columns: bool = row.get("has_csv_columns")?;
    let columns = has_columns
        .then(|| read_columns(connection, row.get("id")?))
        .transpose()?;
    let date_order: Option<String> = row.get("csv_date_order")?;
    let source_sign: Option<String> = row.get("csv_source_sign")?;
    Ok(ConfirmedFacts {
        columns,
        currency: optional(row, "csv_currency")?,
        date_order: date_order
            .map(|order| match order.as_str() {
                MONTH_FIRST => Ok(DateOrder::MonthFirst),
                DAY_FIRST => Ok(DateOrder::DayFirst),
                _ => Err(FromSqlError::InvalidType),
            })
            .transpose()?,
        source_sign: source_sign
            .map(|sign| match sign.as_str() {
                PURCHASES_POSITIVE => Ok(SourceSign::PurchasesPositive),
                PURCHASES_NEGATIVE => Ok(SourceSign::PurchasesNegative),
                _ => Err(FromSqlError::InvalidType),
            })
            .transpose()?,
    })
}

fn write_columns(
    columns: Option<&ConfirmedColumns>,
) -> impl Iterator<Item = (&str, Option<&'static str>)> {
    let columns: Vec<(&str, Option<&str>)> = match columns {
        None => Vec::new(),
        Some(ConfirmedColumns::Named(names)) => {
            names.iter().map(|name| (name.as_str(), None)).collect()
        }
        Some(ConfirmedColumns::Matched(columns)) => columns
            .iter()
            .map(|column| {
                let field = column.field.map_or(NOT_USED, StatementField::code);
                (column.name.as_str(), Some(field))
            })
            .collect(),
    };
    columns.into_iter()
}

fn read_columns(connection: &Connection, decision: i64) -> rusqlite::Result<ConfirmedColumns> {
    let columns: Vec<(String, Option<String>)> = connection
        .prepare_cached(
            "SELECT name, field FROM owner_decision_columns WHERE decision = ?1 ORDER BY position",
        )?
        .query_map([decision], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if columns.iter().all(|(_, field)| field.is_none()) {
        let names = columns.into_iter().map(|(name, _)| name);
        return Ok(ConfirmedColumns::Named(names.collect()));
    }
    let matched = columns.into_iter().map(|(name, field)| {
        let field = match field.as_deref() {
            None => return Err(FromSqlError::InvalidType.into()),
            Some(NOT_USED) => None,
            Some(field) => Some(read_field(field)?),
        };
        Ok(MatchedColumn { name, field })
    });
    matched
        .collect::<rusqlite::Result<_>>()
        .map(ConfirmedColumns::Matched)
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

fn write_sources(sources: &SourceSet) -> String {
    let names: Vec<String> = sources.iter().map(ToString::to_string).collect();
    names.join(BETWEEN_SOURCES)
}

fn read_sources(written: &str) -> rusqlite::Result<SourceSet> {
    let sources: Option<BTreeSet<Fingerprint>> = written
        .split(BETWEEN_SOURCES)
        .map(Fingerprint::from_hex)
        .collect();
    sources.ok_or(FromSqlError::InvalidType.into())
}

fn write_date_order(order: DateOrder) -> &'static str {
    match order {
        DateOrder::MonthFirst => MONTH_FIRST,
        DateOrder::DayFirst => DAY_FIRST,
    }
}

fn write_source_sign(sign: SourceSign) -> &'static str {
    match sign {
        SourceSign::PurchasesPositive => PURCHASES_POSITIVE,
        SourceSign::PurchasesNegative => PURCHASES_NEGATIVE,
    }
}
