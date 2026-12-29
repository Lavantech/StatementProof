CREATE TABLE owner_decisions (
    id INTEGER PRIMARY KEY,
    sources TEXT NOT NULL CHECK (length(sources) > 0),
    revision INTEGER NOT NULL CHECK (revision >= 1),
    csv_currency TEXT CHECK (length(csv_currency) = 3),
    csv_date_order TEXT CHECK (csv_date_order IN ('month_first', 'day_first')),
    csv_source_sign TEXT CHECK (csv_source_sign IN ('purchases_positive', 'purchases_negative')),
    has_csv_columns INTEGER NOT NULL CHECK (has_csv_columns IN (0, 1)),
    account_digits TEXT CHECK (length(account_digits) = 4),
    first_day TEXT,
    last_day TEXT,
    opening_cents INTEGER,
    closing_cents INTEGER,
    balance_date TEXT,
    currency TEXT CHECK (length(currency) = 3),
    decided_at INTEGER NOT NULL DEFAULT (unixepoch()),
    CHECK ((first_day IS NULL) = (last_day IS NULL)),
    CHECK (first_day <= last_day),
    UNIQUE (sources, revision)
) STRICT;

CREATE TABLE owner_decision_columns (
    decision INTEGER NOT NULL REFERENCES owner_decisions (id),
    position INTEGER NOT NULL CHECK (position >= 0),
    name TEXT NOT NULL,
    PRIMARY KEY (decision, position)
) STRICT, WITHOUT ROWID;

CREATE VIEW current_decisions AS
SELECT * FROM owner_decisions AS latest
WHERE NOT EXISTS (
    SELECT 1 FROM owner_decisions AS later
    WHERE later.sources = latest.sources AND later.revision > latest.revision
);

CREATE TRIGGER owner_decisions_never_change
BEFORE UPDATE ON owner_decisions
BEGIN
    SELECT RAISE(ABORT, 'an owner decision never changes');
END;

CREATE TABLE transaction_categories (
    statement INTEGER NOT NULL,
    position INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    category TEXT NOT NULL CHECK (length(category) > 0),
    PRIMARY KEY (statement, position, revision),
    FOREIGN KEY (statement, position, revision)
        REFERENCES transaction_revisions (statement, position, revision) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;
