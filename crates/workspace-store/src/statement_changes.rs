use std::collections::BTreeSet;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use statementproof_application::{
    Correction, StatementContents, StatementKey, StoreProblem, VerifiedStatement,
};
use statementproof_domain::TransactionKind;

use crate::workspace_store::store_problem;

const FIRST_REVISION: u32 = 1;
const INSERT_STATEMENT: &str = "
    INSERT INTO statements (account_digits, currency, first_day, last_day)
    VALUES (?1, ?2, ?3, ?4)";
const FIND_STATEMENT: &str = "
    SELECT id FROM statements
    WHERE account_digits = ?1 AND currency = ?2 AND first_day = ?3 AND last_day = ?4";
const INSERT_REVISION: &str = "
    INSERT INTO statement_revisions
        (statement, revision, opening_cents, closing_cents, balance_date)
    VALUES (?1, ?2, ?3, ?4, ?5)";
const INSERT_TRANSACTION: &str = "
    INSERT INTO transaction_revisions
        (statement, position, revision, posted, transacted, cents, description, bank_id,
            foreign_amount, foreign_currency, exchange_rate, kind, category)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)";

pub(crate) fn insert_statement(
    transaction: &Transaction<'_>,
    statement: &VerifiedStatement,
) -> Result<i64, StoreProblem> {
    let contents = statement.contents();
    let id = transaction
        .prepare_cached(INSERT_STATEMENT)
        .and_then(|mut insert| insert.insert(key_values(&contents.key)))
        .map_err(store_problem)?;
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

pub(crate) fn key_values(key: &StatementKey) -> [String; 4] {
    [
        key.account.last_digits().to_owned(),
        key.currency.code().to_owned(),
        key.period.first().to_string(),
        key.period.last().to_string(),
    ]
}

pub(crate) fn find_statement(
    connection: &Connection,
    key: &StatementKey,
) -> Result<i64, StoreProblem> {
    connection
        .prepare_cached(FIND_STATEMENT)
        .and_then(|mut query| {
            query
                .query_row(key_values(key), |row| row.get(0))
                .optional()
        })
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
        .prepare_cached(INSERT_REVISION)
        .and_then(|mut insert| {
            insert.execute(params![
                statement,
                revision,
                contents.opening_balance.cents(),
                contents.closing_balance.cents(),
                contents.balance_date.to_string(),
            ])
        })
        .map_err(store_problem)?;
    let mut insert = transaction
        .prepare_cached(INSERT_TRANSACTION)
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
                posted.foreign.amount,
                posted.foreign.currency,
                posted.foreign.exchange_rate,
                posted.kind.map(TransactionKind::code),
                posted.category,
            ])
            .map_err(store_problem)?;
    }
    Ok(())
}
