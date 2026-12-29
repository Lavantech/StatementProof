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

CREATE TABLE jobs (
    number INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    started_at INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;

CREATE TABLE job_items (
    job INTEGER NOT NULL REFERENCES jobs (number),
    position INTEGER NOT NULL CHECK (position >= 0),
    outcome TEXT CHECK (outcome IN ('recorded', 'unchanged', 'corrected', 'needs_review')),
    statement INTEGER REFERENCES statements (id),
    CHECK ((statement IS NOT NULL) = (outcome IS NOT NULL AND outcome <> 'needs_review')),
    PRIMARY KEY (job, position)
) STRICT, WITHOUT ROWID;

CREATE TABLE job_item_sources (
    job INTEGER NOT NULL,
    position INTEGER NOT NULL,
    sha256 BLOB NOT NULL CHECK (length(sha256) = 32),
    PRIMARY KEY (job, position, sha256),
    FOREIGN KEY (job, position) REFERENCES job_items (job, position)
) STRICT, WITHOUT ROWID;

CREATE TABLE job_item_causes (
    job INTEGER NOT NULL,
    position INTEGER NOT NULL,
    cause TEXT NOT NULL,
    PRIMARY KEY (job, position, cause),
    FOREIGN KEY (job, position) REFERENCES job_items (job, position)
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
SELECT
    latest.*,
    EXISTS (
        SELECT 1 FROM exported_transactions AS exported
        WHERE exported.statement = latest.statement
            AND exported.position = latest.position
            AND exported.revision = latest.revision
    ) AS is_exported
FROM transaction_revisions AS latest
WHERE NOT EXISTS (
    SELECT 1 FROM transaction_revisions AS later
    WHERE later.statement = latest.statement
        AND later.position = latest.position
        AND later.revision > latest.revision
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

CREATE TRIGGER a_finished_item_stays_finished
BEFORE UPDATE ON job_items
WHEN OLD.outcome IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'a finished item stays finished');
END;
