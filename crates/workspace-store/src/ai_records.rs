use std::collections::BTreeSet;

use rusqlite::{Connection, Row, params};
use statementproof_application::{ProposalStore, ProposedPages, ProposedTransaction, StoreProblem};
use statementproof_domain::{Fingerprint, ForeignDetails};

use crate::WorkspaceStore;
use crate::stored_values::Stored;
use crate::workspace_store::store_problem;

impl ProposalStore for WorkspaceStore {
    fn proposals(&self, pdf: &Fingerprint) -> Result<ProposedPages, StoreProblem> {
        read_pages(&self.connection(), pdf).map_err(store_problem)
    }

    fn pages_read(&self, pdf: &Fingerprint) -> Result<BTreeSet<usize>, StoreProblem> {
        self.connection()
            .prepare_cached("SELECT page FROM ai_page_readings WHERE pdf_sha256 = ?1")
            .and_then(|mut query| {
                query
                    .query_map([pdf.sha256().as_slice()], |row| row.get("page"))?
                    .collect()
            })
            .map_err(store_problem)
    }

    fn record_proposals(
        &mut self,
        pdf: &Fingerprint,
        page: usize,
        proposals: &[ProposedTransaction],
    ) -> Result<(), StoreProblem> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(store_problem)?;
        transaction
            .execute(
                "INSERT INTO ai_page_readings (pdf_sha256, page) VALUES (?1, ?2)",
                params![pdf.sha256().as_slice(), page],
            )
            .map_err(store_problem)?;
        let reading = transaction.last_insert_rowid();
        for (position, proposal) in proposals.iter().enumerate() {
            transaction
                .execute(
                    "INSERT INTO ai_proposals
                    (reading, position, first_line, last_line, transaction_date, posting_date,
                        kind, description, category, amount, foreign_amount, foreign_currency,
                        exchange_rate)
                    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                    params![
                        reading,
                        position,
                        proposal.first_line,
                        proposal.last_line,
                        proposal.transaction_date,
                        proposal.posting_date,
                        proposal.kind.code(),
                        proposal.description,
                        proposal.category,
                        proposal.amount,
                        proposal.foreign.amount,
                        proposal.foreign.currency,
                        proposal.foreign.exchange_rate,
                    ],
                )
                .map_err(store_problem)?;
        }
        transaction.commit().map_err(store_problem)
    }

    fn discard_proposals(&mut self, pdf: &Fingerprint) -> Result<(), StoreProblem> {
        self.connection()
            .execute(
                "DELETE FROM ai_page_readings WHERE pdf_sha256 = ?1",
                [pdf.sha256().as_slice()],
            )
            .map(drop)
            .map_err(store_problem)
    }
}

fn read_pages(connection: &Connection, pdf: &Fingerprint) -> rusqlite::Result<ProposedPages> {
    connection
        .prepare_cached("SELECT page, id FROM ai_page_readings WHERE pdf_sha256 = ?1")?
        .query_map([pdf.sha256().as_slice()], |row| {
            Ok((row.get("page")?, read_page(connection, row.get("id")?)?))
        })?
        .collect()
}

fn read_page(connection: &Connection, reading: i64) -> rusqlite::Result<Vec<ProposedTransaction>> {
    connection
        .prepare_cached("SELECT * FROM ai_proposals WHERE reading = ?1 ORDER BY position")?
        .query_map([reading], read_proposal)?
        .collect()
}

fn read_proposal(row: &Row<'_>) -> rusqlite::Result<ProposedTransaction> {
    let Stored(kind) = row.get("kind")?;
    Ok(ProposedTransaction {
        first_line: row.get("first_line")?,
        last_line: row.get("last_line")?,
        transaction_date: row.get("transaction_date")?,
        posting_date: row.get("posting_date")?,
        kind,
        description: row.get("description")?,
        category: row.get("category")?,
        amount: row.get("amount")?,
        foreign: ForeignDetails {
            amount: row.get("foreign_amount")?,
            currency: row.get("foreign_currency")?,
            exchange_rate: row.get("exchange_rate")?,
        },
    })
}
