use std::collections::BTreeSet;

use rusqlite::types::FromSqlError;
use rusqlite::{Connection, Row, params};
use statementproof_application::{
    PostedTransaction, PublishedFile, RecordedDetails, RecordedStatement, SourceSet,
    StatementContents, StatementHistory, StatementKey, StatementRevision, StoreProblem,
    VerifiedStatement,
};
use statementproof_domain::{AmountOwed, Currency, Date, MaskedAccount, Money, StatementPeriod};

use crate::WorkspaceStore;
use crate::export_records::insert_export;
use crate::job_records::statement_key;
use crate::stored_values::Stored;
use crate::workspace_store::store_problem;

const STATEMENTS: &str = "
    SELECT id, account_digits, currency, first_day, last_day, details_forgotten,
        revision, opening_cents, closing_cents, balance_date
    FROM current_statements
    WHERE (?1 IS NULL OR account_digits = ?1) AND (?2 IS NULL OR currency = ?2)
    ORDER BY account_digits, currency, first_day, last_day";
const RECORDED_FROM: &str = "
    SELECT DISTINCT account_digits, currency, first_day, last_day
    FROM job_item_sources
    JOIN job_items USING (job, position)
    JOIN statements ON statements.id = job_items.statement
    WHERE sha256 = ?1";
const TRANSACTIONS: &str = "
    SELECT position, posted, transacted, cents, description, bank_id, is_exported
    FROM current_transactions
    WHERE statement = ?1
    ORDER BY position";

struct StatementRow {
    id: i64,
    revision: StatementRevision,
    opening_balance: AmountOwed,
    closing_balance: AmountOwed,
    balance_date: Date,
    is_forgotten: bool,
}

impl StatementHistory for WorkspaceStore {
    fn statements(&self) -> Result<Vec<RecordedStatement>, StoreProblem> {
        read_statements(&self.connection, None, None)
    }

    fn statements_of(
        &self,
        account: &MaskedAccount,
        currency: Currency,
    ) -> Result<Vec<RecordedStatement>, StoreProblem> {
        read_statements(
            &self.connection,
            Some(account.last_digits()),
            Some(currency.code()),
        )
    }

    fn recorded_from(&self, sources: &SourceSet) -> Result<Vec<StatementKey>, StoreProblem> {
        let mut query = self
            .connection
            .prepare_cached(RECORDED_FROM)
            .map_err(store_problem)?;
        let mut keys = BTreeSet::new();
        for source in sources {
            let found = query
                .query_map([source.sha256().as_slice()], statement_key)
                .map_err(store_problem)?;
            for key in found {
                keys.insert(key.map_err(store_problem)?);
            }
        }
        Ok(keys.into_iter().collect())
    }

    fn record_export(
        &mut self,
        exported: &StatementRevision,
        positions: &BTreeSet<usize>,
        file: &PublishedFile,
    ) -> Result<(), StoreProblem> {
        let transaction = self.connection.transaction().map_err(store_problem)?;
        insert_export(&transaction, exported, positions, file)?;
        transaction.commit().map_err(store_problem)
    }
}

fn read_statements(
    connection: &Connection,
    account_digits: Option<&str>,
    currency: Option<&str>,
) -> Result<Vec<RecordedStatement>, StoreProblem> {
    let mut query = connection
        .prepare_cached(STATEMENTS)
        .map_err(store_problem)?;
    let rows: Vec<StatementRow> = query
        .query_map(params![account_digits, currency], statement_row)
        .and_then(Iterator::collect)
        .map_err(store_problem)?;
    rows.into_iter()
        .map(|row| {
            let details = if row.is_forgotten {
                None
            } else {
                Some(read_details(connection, &row)?)
            };
            Ok(RecordedStatement {
                revision: row.revision,
                opening_balance: row.opening_balance,
                closing_balance: row.closing_balance,
                details,
            })
        })
        .collect()
}

fn statement_row(row: &Row<'_>) -> rusqlite::Result<StatementRow> {
    let Stored(first): Stored<Date> = row.get("first_day")?;
    let Stored(last): Stored<Date> = row.get("last_day")?;
    let Stored(account) = row.get("account_digits")?;
    let Stored(currency) = row.get("currency")?;
    let Stored(balance_date) = row.get("balance_date")?;
    let period = StatementPeriod::new(first, last).ok_or(FromSqlError::InvalidType)?;
    Ok(StatementRow {
        id: row.get("id")?,
        revision: StatementRevision {
            key: StatementKey {
                account,
                currency,
                period,
            },
            revision: row.get("revision")?,
        },
        opening_balance: AmountOwed::from_cents(row.get("opening_cents")?),
        closing_balance: AmountOwed::from_cents(row.get("closing_cents")?),
        balance_date,
        is_forgotten: row.get("details_forgotten")?,
    })
}

fn read_details(
    connection: &Connection,
    statement: &StatementRow,
) -> Result<RecordedDetails, StoreProblem> {
    let currency = statement.revision.key.currency;
    let mut query = connection
        .prepare_cached(TRANSACTIONS)
        .map_err(store_problem)?;
    let rows: Vec<(PostedTransaction, bool)> = query
        .query_map([statement.id], |row| {
            let Stored(posted) = row.get("posted")?;
            let transacted: Option<Stored<Date>> = row.get("transacted")?;
            let transaction = PostedTransaction {
                posted,
                transacted: transacted.map(|Stored(date)| date),
                amount: Money::from_cents(row.get("cents")?, currency),
                description: row.get("description")?,
                bank_id: row.get("bank_id")?,
            };
            Ok((transaction, row.get("is_exported")?))
        })
        .and_then(Iterator::collect)
        .map_err(store_problem)?;
    let not_exported = rows
        .iter()
        .enumerate()
        .filter(|(_, (_, is_exported))| !is_exported)
        .map(|(position, _)| position)
        .collect();
    let contents = StatementContents {
        key: statement.revision.key.clone(),
        opening_balance: statement.opening_balance,
        closing_balance: statement.closing_balance,
        balance_date: statement.balance_date,
        transactions: rows
            .into_iter()
            .map(|(transaction, _)| transaction)
            .collect(),
    };
    let statement = VerifiedStatement::from_record(contents).map_err(|_| StoreProblem::Damaged)?;
    Ok(RecordedDetails {
        statement,
        not_exported,
    })
}
