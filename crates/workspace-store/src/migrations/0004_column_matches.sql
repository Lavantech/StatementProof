ALTER TABLE owner_decision_columns ADD COLUMN field TEXT CHECK (
    field IS NULL OR field IN (
        'transaction_id', 'transaction_date', 'posting_date', 'description', 'type',
        'amount', 'debit', 'credit', 'currency', 'not_used'
    )
);

CREATE TABLE ai_column_matches (
    id INTEGER PRIMARY KEY,
    names TEXT NOT NULL UNIQUE,
    matched_at INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;

CREATE TABLE ai_matched_columns (
    column_match INTEGER NOT NULL REFERENCES ai_column_matches (id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK (position >= 0),
    field TEXT CHECK (field IN (
        'transaction_date', 'posting_date', 'description', 'type',
        'amount', 'debit', 'credit', 'currency'
    )),
    PRIMARY KEY (column_match, position),
    UNIQUE (column_match, field)
) STRICT, WITHOUT ROWID;
