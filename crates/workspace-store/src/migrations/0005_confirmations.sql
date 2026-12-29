CREATE TABLE owner_confirmations (
    decision INTEGER NOT NULL REFERENCES owner_decisions (id),
    confirmation TEXT NOT NULL CHECK (
        confirmation IN ('direction', 'no_bank_ids', 'another_account')
    ),
    PRIMARY KEY (decision, confirmation)
) STRICT, WITHOUT ROWID;

CREATE INDEX job_items_of_a_file ON job_item_sources (sha256);
