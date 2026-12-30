DELETE FROM ai_page_readings
WHERE pdf_sha256 IN (
    SELECT sha256
    FROM job_item_sources
    JOIN job_items USING (job, position)
    WHERE statement IS NOT NULL
);

DROP TABLE ai_matched_columns;
DROP TABLE ai_column_matches;
DROP TABLE transaction_categories;

DROP TABLE job_item_causes;
DROP TABLE job_item_sources;
DROP TABLE job_items;
DELETE FROM jobs;

CREATE TABLE job_items (
    job INTEGER NOT NULL REFERENCES jobs (number),
    position INTEGER NOT NULL CHECK (position >= 0),
    pdf_sha256 BLOB NOT NULL CHECK (length(pdf_sha256) = 32),
    outcome TEXT CHECK (outcome IN ('recorded', 'unchanged', 'corrected', 'needs_review')),
    statement INTEGER REFERENCES statements (id),
    CHECK ((statement IS NOT NULL) = (outcome IS NOT NULL AND outcome <> 'needs_review')),
    PRIMARY KEY (job, position)
) STRICT, WITHOUT ROWID;

CREATE TABLE job_item_causes (
    job INTEGER NOT NULL,
    position INTEGER NOT NULL,
    cause TEXT NOT NULL,
    PRIMARY KEY (job, position, cause),
    FOREIGN KEY (job, position) REFERENCES job_items (job, position)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER a_finished_item_stays_finished
BEFORE UPDATE ON job_items
WHEN OLD.outcome IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'a finished item stays finished');
END;

DROP VIEW current_decisions;

CREATE TABLE pdf_decisions (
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

WITH RECURSIVE decided_files (decision, sha256, others) AS (
    SELECT id, substr(sources, 1, 64), substr(sources, 66) FROM owner_decisions
    UNION ALL
    SELECT decision, substr(others, 1, 64), substr(others, 66) FROM decided_files WHERE others <> ''
)
INSERT INTO pdf_decisions (
    pdf_sha256, revision, account_digits, first_day, last_day, opening_cents, closing_cents,
    balance_date, currency, decided_at
)
SELECT
    unhex(sha256), row_number() OVER (PARTITION BY sha256 ORDER BY decision), account_digits,
    first_day, last_day, opening_cents, closing_cents, balance_date, currency, decided_at
FROM decided_files
JOIN owner_decisions ON owner_decisions.id = decision
ORDER BY decision;

DROP TABLE owner_confirmations;
DROP TABLE owner_decision_columns;
DROP TABLE owner_decisions;
ALTER TABLE pdf_decisions RENAME TO owner_decisions;

CREATE TABLE owner_confirmations (
    decision INTEGER NOT NULL REFERENCES owner_decisions (id),
    confirmation TEXT NOT NULL CHECK (confirmation IN ('direction', 'no_bank_ids')),
    PRIMARY KEY (decision, confirmation)
) STRICT, WITHOUT ROWID;

CREATE VIEW current_decisions AS
SELECT * FROM owner_decisions AS latest
WHERE NOT EXISTS (
    SELECT 1 FROM owner_decisions AS later
    WHERE later.pdf_sha256 = latest.pdf_sha256 AND later.revision > latest.revision
);

CREATE TRIGGER owner_decisions_never_change
BEFORE UPDATE ON owner_decisions
BEGIN
    SELECT RAISE(ABORT, 'an owner decision never changes');
END;
