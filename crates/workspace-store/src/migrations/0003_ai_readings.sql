CREATE TABLE ai_page_readings (
    id INTEGER PRIMARY KEY,
    pdf_sha256 BLOB NOT NULL CHECK (length(pdf_sha256) = 32),
    page INTEGER NOT NULL CHECK (page >= 1),
    read_at INTEGER NOT NULL DEFAULT (unixepoch()),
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
