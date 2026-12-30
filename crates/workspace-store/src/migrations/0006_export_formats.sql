ALTER TABLE exports ADD COLUMN format TEXT NOT NULL DEFAULT 'ofx'
    CHECK (format IN ('ofx', 'csv', 'xlsx'));

DROP VIEW current_transactions;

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
