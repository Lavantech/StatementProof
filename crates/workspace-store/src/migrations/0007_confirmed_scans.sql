CREATE TABLE new_owner_confirmations (
    decision INTEGER NOT NULL REFERENCES owner_decisions (id),
    confirmation TEXT NOT NULL CHECK (confirmation IN ('direction', 'no_bank_ids', 'scan')),
    PRIMARY KEY (decision, confirmation)
) STRICT, WITHOUT ROWID;

INSERT INTO new_owner_confirmations SELECT decision, confirmation FROM owner_confirmations;

DROP TABLE owner_confirmations;

ALTER TABLE new_owner_confirmations RENAME TO owner_confirmations;
