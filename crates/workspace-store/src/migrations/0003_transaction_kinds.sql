DELETE FROM owner_confirmations
WHERE confirmation = 'direction' AND decision IN (
    SELECT owner_decisions.id
    FROM owner_decisions
    JOIN ai_page_readings ON ai_page_readings.pdf_sha256 = owner_decisions.pdf_sha256
    WHERE ai_page_readings.statement IS NULL
);
DELETE FROM ai_proposals
WHERE reading IN (SELECT id FROM ai_page_readings WHERE statement IS NULL);
DELETE FROM ai_page_readings WHERE statement IS NULL;

ALTER TABLE ai_proposals ADD COLUMN kind TEXT NOT NULL DEFAULT 'other_charge' CHECK (
    kind IN (
        'purchase', 'cash_advance', 'interest', 'fee', 'other_charge',
        'payment', 'refund', 'other_credit'
    )
);
UPDATE ai_proposals SET kind = 'other_credit' WHERE direction = 'reduces_debt';
ALTER TABLE ai_proposals DROP COLUMN direction;
ALTER TABLE ai_proposals ADD COLUMN category TEXT;

ALTER TABLE transaction_revisions ADD COLUMN kind TEXT CHECK (
    kind IN (
        'purchase', 'cash_advance', 'interest', 'fee', 'other_charge',
        'payment', 'refund', 'other_credit'
    )
);
ALTER TABLE transaction_revisions ADD COLUMN category TEXT;
