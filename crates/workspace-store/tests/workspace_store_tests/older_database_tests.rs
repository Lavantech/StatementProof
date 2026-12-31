use std::collections::BTreeSet;

use rusqlite::Connection;
use statementproof_application::ExportFormat::{Csv, Ofx};
use statementproof_application::{
    ConfirmedStatement, DecisionStore, OwnerDecisions, ProposalStore, StatementHistory,
};
use statementproof_domain::{AmountOwed, StatementPeriod};
use statementproof_workspace_store::Retention::Hybrid;

use crate::exports::{exported, not_exported};
use crate::state::{State, cafe, day, key, pdf, refund, statement};

const MIGRATIONS: [&str; 7] = [
    include_str!("../../src/migrations/0001_initial.sql"),
    include_str!("../../src/migrations/0002_review.sql"),
    include_str!("../../src/migrations/0003_ai_readings.sql"),
    include_str!("../../src/migrations/0004_column_matches.sql"),
    include_str!("../../src/migrations/0005_confirmations.sql"),
    include_str!("../../src/migrations/0006_export_formats.sql"),
    include_str!("../../src/migrations/0007_pdf_statements_only.sql"),
];
const ONE_STATEMENT: &str = "
    INSERT INTO statements (id, account_digits, currency, first_day, last_day)
    VALUES (1, '1234', 'CAD', '2026-03-01', '2026-03-28');
    INSERT INTO statement_revisions (statement, revision, opening_cents, closing_cents, balance_date)
    VALUES (1, 1, 10000, 10443, '2026-03-28');
    INSERT INTO transaction_revisions
        (statement, position, revision, posted, transacted, cents, description, bank_id)
    VALUES
        (1, 0, 1, '2026-03-05', '2026-03-04', -450, 'SYNTHETIC CAFÉ ''NORTH''', 'bank-1'),
        (1, 1, 1, '2026-03-09', NULL, 7, 'SYNTHETIC REFUND', NULL);";
const ONE_EXPORT: &str = "
    INSERT INTO exports (id, statement, revision, file_name, file_sha256)
    VALUES (1, 1, 1, 'card-1234.ofx', zeroblob(32));
    INSERT INTO exported_transactions (export, statement, position, revision)
    VALUES (1, 1, 0, 1);";

fn older(state: &State, version: usize) -> Connection {
    let connection = state.raw();
    for migration in &MIGRATIONS[..version] {
        connection.execute_batch(migration).unwrap();
    }
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    connection
}

fn hex(number: u8) -> String {
    pdf(number).to_string()
}

#[test]
fn a_database_without_the_review_tables_is_extended() {
    let state = State::new();
    older(&state, 1).execute_batch(ONE_STATEMENT).unwrap();

    let store = state.open();

    assert_eq!(store.statements().unwrap().len(), 1);
    assert_eq!(store.decisions().unwrap(), OwnerDecisions::default());
}

#[test]
fn an_export_from_before_there_were_formats_counts_as_ofx() {
    let state = State::new();
    let database = older(&state, 5);
    database.execute_batch(ONE_STATEMENT).unwrap();
    database.execute_batch(ONE_EXPORT).unwrap();

    assert_eq!(exported(&state.open()), [(Ofx, BTreeSet::from([0]))]);
}

#[test]
fn statements_and_exports_from_the_time_of_csv_files_are_kept() {
    let state = State::new();
    let database = older(&state, 6);
    database.execute_batch(ONE_STATEMENT).unwrap();
    database.execute_batch(ONE_EXPORT).unwrap();
    database
        .execute_batch(
            "UPDATE exports SET format = 'csv';
            INSERT INTO transaction_categories (statement, position, revision, category)
            VALUES (1, 0, 1, 'Dining');
            INSERT INTO ai_column_matches (id, names) VALUES (1, 'Datum');
            INSERT INTO ai_matched_columns (column_match, position, field)
            VALUES (1, 0, 'posting_date');",
        )
        .unwrap();

    let store = state.open();

    let recorded = statement(key("1234", 3), vec![cafe(), refund()]);
    assert_eq!(store.statements().unwrap()[0].details, Some(recorded));
    assert_eq!(exported(&store), [(Csv, BTreeSet::from([0]))]);
    assert_eq!(not_exported(&store), [1]);
}

#[test]
fn a_reading_from_the_time_of_jobs_is_forgotten_with_its_statement() {
    let state = State::new();
    let database = older(&state, 7);
    database.execute_batch(ONE_STATEMENT).unwrap();
    database.execute_batch(ONE_EXPORT).unwrap();
    database
        .execute_batch(&format!(
            "INSERT INTO exported_transactions (export, statement, position, revision)
            VALUES (1, 1, 1, 1);
            INSERT INTO jobs (number) VALUES (1), (2);
            INSERT INTO job_items (job, position, pdf_sha256, outcome, statement)
            VALUES (1, 0, x'{recorded}', 'needs_review', NULL), (2, 0, x'{recorded}', 'recorded', 1),
                (2, 1, x'{waiting}', 'needs_review', NULL);
            INSERT INTO job_item_causes (job, position, cause) VALUES (2, 1, 'ai_unavailable');
            INSERT INTO ai_page_readings (pdf_sha256, page)
            VALUES (x'{recorded}', 1), (x'{waiting}', 1);",
            recorded = hex(1),
            waiting = hex(2),
        ))
        .unwrap();
    let kept = |store: &dyn ProposalStore| {
        [1, 2].map(|number| store.proposals(&pdf(number)).unwrap().len())
    };

    assert_eq!(kept(&state.open()), [1, 1]);
    let right_after_export = Hybrid {
        days_after_export: 0,
    };
    assert_eq!(kept(&state.open_with(right_after_export)), [0, 1]);
}

#[test]
fn an_ai_reading_is_kept_until_its_statement_is_recorded() {
    let state = State::new();
    let database = older(&state, 6);
    database.execute_batch(ONE_STATEMENT).unwrap();
    database
        .execute_batch(&format!(
            "INSERT INTO ai_page_readings (id, pdf_sha256, page)
            VALUES (1, x'{recorded}', 1), (2, x'{waiting}', 1), (3, x'{never_processed}', 1);
            INSERT INTO ai_proposals
                (reading, position, first_line, last_line, description, amount, direction)
            SELECT id, 0, 1, 1, 'SYNTHETIC CAFE', '4.50', 'increases_debt' FROM ai_page_readings;
            INSERT INTO jobs (number) VALUES (1);
            INSERT INTO job_items (job, position, outcome, statement)
            VALUES (1, 0, 'recorded', 1), (1, 1, 'needs_review', NULL);
            INSERT INTO job_item_sources (job, position, sha256)
            VALUES (1, 0, x'{recorded}'), (1, 1, x'{waiting}');",
            recorded = hex(1),
            waiting = hex(2),
            never_processed = hex(3),
        ))
        .unwrap();

    let store = state.open();

    let pages = [1, 2, 3].map(|number| store.proposals(&pdf(number)).unwrap().len());
    assert_eq!(pages, [0, 1, 1]);
    assert_eq!(state.count("ai_proposals"), 2);
}

#[test]
fn answers_about_a_group_of_files_count_for_each_of_them() {
    let state = State::new();
    let database = older(&state, 6);
    let insert = |sources: &str, revision: u32, closing: i64, has_columns: bool| {
        database
            .execute(
                "INSERT INTO owner_decisions
                    (sources, revision, csv_currency, has_csv_columns, first_day, last_day,
                        closing_cents)
                VALUES (?1, ?2, 'CAD', ?4, '2026-03-01', '2026-03-28', ?3)",
                (sources, revision, closing, has_columns),
            )
            .unwrap();
    };
    insert(&hex(1), 1, 100, false);
    insert(&format!("{},{},{}", hex(1), hex(2), hex(3)), 1, 200, true);
    insert(&hex(2), 1, 300, false);
    insert(&hex(4), 1, 400, false);
    insert(&hex(4), 2, 500, false);
    database
        .execute_batch(
            "INSERT INTO owner_decision_columns (decision, position, name) VALUES (2, 0, 'Datum');
            INSERT INTO owner_confirmations (decision, confirmation)
            VALUES (1, 'direction'), (2, 'no_bank_ids'), (3, 'another_account');",
        )
        .unwrap();

    let decisions = state.open().decisions().unwrap();

    let next: Vec<(u32, ConfirmedStatement)> = [1, 2, 3, 4, 5]
        .iter()
        .map(|number| decisions.next(&pdf(*number)))
        .map(|next| (next.revision, next.statement))
        .collect();
    let answered = |cents| ConfirmedStatement {
        period: StatementPeriod::new(day(3, 1), day(3, 28)),
        closing_balance: Some(AmountOwed::from_cents(cents)),
        ..ConfirmedStatement::default()
    };
    assert_eq!(
        next,
        [
            (3, answered(200)),
            (3, answered(300)),
            (2, answered(200)),
            (3, answered(500)),
            (1, ConfirmedStatement::default()),
        ]
    );
}
