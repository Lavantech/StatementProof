use rusqlite::types::FromSqlError;
use rusqlite::{Connection, Row};
use statementproof_application::{
    PostedTransaction, StatementContents, StatementKey, StatementRevision, StoreProblem,
    VerifiedStatement,
};
use statementproof_domain::{
    AmountOwed, Date, ForeignDetails, Money, StatementPeriod, TransactionKind,
};

use crate::stored_values::Stored;
use crate::workspace_store::store_problem;

const TRANSACTIONS: &str = "
    SELECT posted, transacted, cents, description, bank_id, foreign_amount, foreign_currency,
        exchange_rate, kind, category
    FROM current_transactions
    WHERE statement = ?1
    ORDER BY position";

pub(crate) struct StatementRow {
    pub(crate) id: i64,
    pub(crate) revision: StatementRevision,
    pub(crate) opening_balance: AmountOwed,
    pub(crate) closing_balance: AmountOwed,
    pub(crate) balance_date: Date,
    pub(crate) is_forgotten: bool,
}

pub(crate) fn statement_key(row: &Row<'_>) -> rusqlite::Result<StatementKey> {
    let Stored(first): Stored<Date> = row.get("first_day")?;
    let Stored(last): Stored<Date> = row.get("last_day")?;
    let Stored(account) = row.get("account_digits")?;
    let Stored(currency) = row.get("currency")?;
    let period = StatementPeriod::new(first, last).ok_or(FromSqlError::InvalidType)?;
    Ok(StatementKey {
        account,
        currency,
        period,
    })
}

pub(crate) fn statement_row(row: &Row<'_>) -> rusqlite::Result<StatementRow> {
    let Stored(balance_date) = row.get("balance_date")?;
    Ok(StatementRow {
        id: row.get("id")?,
        revision: StatementRevision {
            key: statement_key(row)?,
            revision: row.get("revision")?,
        },
        opening_balance: AmountOwed::from_cents(row.get("opening_cents")?),
        closing_balance: AmountOwed::from_cents(row.get("closing_cents")?),
        balance_date,
        is_forgotten: row.get("details_forgotten")?,
    })
}

pub(crate) fn read_statement(
    connection: &Connection,
    statement: &StatementRow,
) -> Result<VerifiedStatement, StoreProblem> {
    let currency = statement.revision.key.currency;
    let mut query = connection
        .prepare_cached(TRANSACTIONS)
        .map_err(store_problem)?;
    let transactions = query
        .query_map([statement.id], |row| {
            let (
                Stored(posted),
                transacted,
                cents,
                description,
                bank_id,
                foreign_amount,
                foreign_currency,
                exchange_rate,
                kind,
                category,
            ) = row.try_into()?;
            let transacted: Option<Stored<Date>> = transacted;
            let kind: Option<Stored<TransactionKind>> = kind;
            Ok(PostedTransaction {
                posted,
                transacted: transacted.map(|Stored(date)| date),
                kind: kind.map(|Stored(kind)| kind),
                amount: Money::from_cents(cents, currency),
                description,
                category,
                foreign: ForeignDetails {
                    amount: foreign_amount,
                    currency: foreign_currency,
                    exchange_rate,
                },
                bank_id,
            })
        })
        .and_then(Iterator::collect)
        .map_err(store_problem)?;
    let contents = StatementContents {
        key: statement.revision.key.clone(),
        opening_balance: statement.opening_balance,
        closing_balance: statement.closing_balance,
        balance_date: statement.balance_date,
        transactions,
    };
    VerifiedStatement::from_record(contents).map_err(|_| StoreProblem::Damaged)
}
