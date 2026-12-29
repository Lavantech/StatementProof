use std::collections::BTreeSet;

use rusqlite::types::FromSqlError;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use statementproof_application::{
    Correction, PostedTransaction, PublishedFile, RecordedDetails, RecordedStatement, SourceSet,
    StatementContents, StatementHistory, StatementKey, StatementRevision, StoreProblem,
    VerifiedStatement,
};
use statementproof_domain::{AmountOwed, Currency, Date, MaskedAccount, Money, StatementPeriod};

use crate::WorkspaceStore;
use crate::job_records::statement_key;
use crate::stored_values::Stored;
use crate::workspace_store::store_problem;

const FIRST_REVISION: u32 = 1;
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

pub(crate) fn insert_statement(
    transaction: &Transaction<'_>,
    statement: &VerifiedStatement,
) -> Result<i64, StoreProblem> {
    let contents = statement.contents();
    let StatementKey {
        account,
        currency,
        period,
    } = &contents.key;
    transaction
        .execute(
            "INSERT INTO statements (account_digits, currency, first_day, last_day)
            VALUES (?1, ?2, ?3, ?4)",
            params![
                account.last_digits(),
                currency.code(),
                period.first().to_string(),
                period.last().to_string(),
            ],
        )
        .map_err(store_problem)?;
    let id = transaction.last_insert_rowid();
    let everything = (0..contents.transactions.len()).collect();
    insert_revision(transaction, id, FIRST_REVISION, contents, &everything)?;
    Ok(id)
}

pub(crate) fn insert_correction(
    transaction: &Transaction<'_>,
    correction: &Correction,
) -> Result<i64, StoreProblem> {
    let id = find_statement(transaction, &correction.corrects.key)?;
    let revision = correction.corrects.revision.saturating_add(1);
    insert_revision(
        transaction,
        id,
        revision,
        correction.statement.contents(),
        &correction.changed,
    )?;
    Ok(id)
}

pub(crate) fn find_statement(
    connection: &Connection,
    key: &StatementKey,
) -> Result<i64, StoreProblem> {
    connection
        .query_row(
            "SELECT id FROM statements
            WHERE account_digits = ?1 AND currency = ?2 AND first_day = ?3 AND last_day = ?4",
            params![
                key.account.last_digits(),
                key.currency.code(),
                key.period.first().to_string(),
                key.period.last().to_string(),
            ],
            |row| row.get(0),
        )
        .optional()
        .map_err(store_problem)?
        .ok_or(StoreProblem::ChangedMeanwhile)
}

fn insert_revision(
    transaction: &Transaction<'_>,
    statement: i64,
    revision: u32,
    contents: &StatementContents,
    changed: &BTreeSet<usize>,
) -> Result<(), StoreProblem> {
    transaction
        .execute(
            "INSERT INTO statement_revisions
            (statement, revision, opening_cents, closing_cents, balance_date)
            VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                statement,
                revision,
                contents.opening_balance.cents(),
                contents.closing_balance.cents(),
                contents.balance_date.to_string(),
            ],
        )
        .map_err(store_problem)?;
    let mut insert = transaction
        .prepare_cached(
            "INSERT INTO transaction_revisions
            (statement, position, revision, posted, transacted, cents, description, bank_id)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )
        .map_err(store_problem)?;
    let changed = contents
        .transactions
        .iter()
        .enumerate()
        .filter(|(position, _)| changed.contains(position));
    for (position, posted) in changed {
        insert
            .execute(params![
                statement,
                position,
                revision,
                posted.posted.to_string(),
                posted.transacted.map(|date| date.to_string()),
                posted.amount.cents(),
                posted.description,
                posted.bank_id,
            ])
            .map_err(store_problem)?;
    }
    Ok(())
}

fn insert_export(
    transaction: &Transaction<'_>,
    exported: &StatementRevision,
    positions: &BTreeSet<usize>,
    file: &PublishedFile,
) -> Result<(), StoreProblem> {
    let statement = find_statement(transaction, &exported.key)?;
    transaction
        .execute(
            "INSERT INTO exports (statement, revision, file_name, file_sha256)
            VALUES (?1, ?2, ?3, ?4)",
            params![
                statement,
                exported.revision,
                file.name,
                file.fingerprint.sha256().as_slice(),
            ],
        )
        .map_err(store_problem)?;
    let export = transaction.last_insert_rowid();
    let mut insert = transaction
        .prepare_cached(
            "INSERT INTO exported_transactions (export, statement, position, revision)
            SELECT ?1, statement, position, max(revision) FROM transaction_revisions
            WHERE statement = ?2 AND position = ?3 AND revision <= ?4
            GROUP BY statement, position",
        )
        .map_err(store_problem)?;
    for position in positions {
        let inserted = insert
            .execute(params![export, statement, position, exported.revision])
            .map_err(store_problem)?;
        if inserted != 1 {
            return Err(StoreProblem::ChangedMeanwhile);
        }
    }
    Ok(())
}
