CREATE TABLE statements (
    id INTEGER PRIMARY KEY,
    account_digits TEXT NOT NULL CHECK (length(account_digits) = 4),
    currency TEXT NOT NULL CHECK (length(currency) = 3),
    first_day TEXT NOT NULL,
    last_day TEXT NOT NULL,
    details_forgotten INTEGER NOT NULL DEFAULT 0 CHECK (details_forgotten IN (0, 1)),
    CHECK (first_day <= last_day),
    UNIQUE (account_digits, currency, first_day, last_day)
) STRICT;

CREATE TABLE statement_revisions (
    statement INTEGER NOT NULL REFERENCES statements (id),
    revision INTEGER NOT NULL CHECK (revision >= 1),
    opening_cents INTEGER NOT NULL,
    closing_cents INTEGER NOT NULL,
    balance_date TEXT NOT NULL,
    recorded_at INTEGER NOT NULL DEFAULT (unixepoch()),
    PRIMARY KEY (statement, revision)
) STRICT, WITHOUT ROWID;

CREATE TABLE transaction_revisions (
    statement INTEGER NOT NULL,
    position INTEGER NOT NULL CHECK (position >= 0),
    revision INTEGER NOT NULL,
    posted TEXT NOT NULL,
    transacted TEXT,
    cents INTEGER NOT NULL,
    description TEXT NOT NULL,
    bank_id TEXT,
    PRIMARY KEY (statement, position, revision),
    FOREIGN KEY (statement, revision) REFERENCES statement_revisions (statement, revision)
) STRICT, WITHOUT ROWID;

CREATE TABLE exports (
    id INTEGER PRIMARY KEY,
    statement INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    format TEXT NOT NULL CHECK (format IN ('ofx', 'csv', 'xlsx')),
    file_name TEXT NOT NULL,
    file_sha256 BLOB NOT NULL CHECK (length(file_sha256) = 32),
    exported_at INTEGER NOT NULL DEFAULT (unixepoch()),
    FOREIGN KEY (statement, revision) REFERENCES statement_revisions (statement, revision)
) STRICT;

CREATE TABLE exported_transactions (
    export INTEGER NOT NULL REFERENCES exports (id),
    statement INTEGER NOT NULL,
    position INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    PRIMARY KEY (statement, position, revision, export)
) STRICT, WITHOUT ROWID;

CREATE TABLE ai_page_readings (
    id INTEGER PRIMARY KEY,
    pdf_sha256 BLOB NOT NULL CHECK (length(pdf_sha256) = 32),
    page INTEGER NOT NULL CHECK (page >= 1),
    read_at INTEGER NOT NULL DEFAULT (unixepoch()),
    statement INTEGER REFERENCES statements (id),
    UNIQUE (pdf_sha256, page)
) STRICT;

CREATE TABLE ai_proposals (
    reading INTEGER NOT NULL REFERENCES ai_page_readings (id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK (position >= 0),
    first_line INTEGER NOT NULL,
    last_line INTEGER NOT NULL,
    transaction_date TEXT,
    posting_date TEXT,
    description TEXT NOT NULL,
    amount TEXT NOT NULL,
    direction TEXT NOT NULL CHECK (direction IN ('increases_debt', 'reduces_debt')),
    PRIMARY KEY (reading, position)
) STRICT, WITHOUT ROWID;

CREATE TABLE owner_decisions (
    id INTEGER PRIMARY KEY,
    pdf_sha256 BLOB NOT NULL CHECK (length(pdf_sha256) = 32),
    revision INTEGER NOT NULL CHECK (revision >= 1),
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
    UNIQUE (pdf_sha256, revision)
) STRICT;

CREATE TABLE owner_confirmations (
    decision INTEGER NOT NULL REFERENCES owner_decisions (id),
    confirmation TEXT NOT NULL CHECK (confirmation IN ('direction', 'no_bank_ids')),
    PRIMARY KEY (decision, confirmation)
) STRICT, WITHOUT ROWID;

CREATE TABLE permitted_folders (
    real_path BLOB NOT NULL PRIMARY KEY
) STRICT, WITHOUT ROWID;

CREATE VIEW current_statements AS
SELECT
    statements.*,
    latest.revision,
    latest.opening_cents,
    latest.closing_cents,
    latest.balance_date
FROM statements
JOIN statement_revisions AS latest ON latest.statement = statements.id
WHERE NOT EXISTS (
    SELECT 1 FROM statement_revisions AS later
    WHERE later.statement = latest.statement AND later.revision > latest.revision
);

CREATE VIEW current_transactions AS
SELECT latest.*
FROM transaction_revisions AS latest
WHERE NOT EXISTS (
    SELECT 1 FROM transaction_revisions AS later
    WHERE later.statement = latest.statement
        AND later.position = latest.position
        AND later.revision > latest.revision
);

CREATE VIEW current_exports AS
SELECT DISTINCT exported.statement, exported.position, exports.format
FROM exported_transactions AS exported
JOIN exports ON exports.id = exported.export
WHERE NOT EXISTS (
        SELECT 1 FROM transaction_revisions AS later
        WHERE later.statement = exported.statement
            AND later.position = exported.position
            AND later.revision > exported.revision
    )
    AND NOT EXISTS (
        SELECT 1 FROM exported_transactions AS later
        WHERE later.statement = exported.statement
            AND later.position = exported.position
            AND later.revision > exported.revision
    );

CREATE VIEW current_decisions AS
SELECT * FROM owner_decisions AS latest
WHERE NOT EXISTS (
    SELECT 1 FROM owner_decisions AS later
    WHERE later.pdf_sha256 = latest.pdf_sha256 AND later.revision > latest.revision
);

CREATE TRIGGER statement_revisions_never_change
BEFORE UPDATE ON statement_revisions
BEGIN
    SELECT RAISE(ABORT, 'a statement revision never changes');
END;

CREATE TRIGGER statement_revisions_are_never_deleted
BEFORE DELETE ON statement_revisions
BEGIN
    SELECT RAISE(ABORT, 'a statement revision is never deleted');
END;

CREATE TRIGGER transaction_revisions_never_change
BEFORE UPDATE ON transaction_revisions
BEGIN
    SELECT RAISE(ABORT, 'a transaction revision never changes');
END;

CREATE TRIGGER transaction_revisions_are_only_deleted_when_forgotten
BEFORE DELETE ON transaction_revisions
WHEN (SELECT details_forgotten FROM statements WHERE id = OLD.statement) = 0
BEGIN
    SELECT RAISE(ABORT, 'a transaction revision is only deleted when its details are forgotten');
END;

CREATE TRIGGER owner_decisions_never_change
BEFORE UPDATE ON owner_decisions
BEGIN
    SELECT RAISE(ABORT, 'an owner decision never changes');
END;
