ALTER TABLE ai_proposals ADD COLUMN foreign_amount TEXT;
ALTER TABLE ai_proposals ADD COLUMN foreign_currency TEXT;
ALTER TABLE ai_proposals ADD COLUMN exchange_rate TEXT;

ALTER TABLE transaction_revisions ADD COLUMN foreign_amount TEXT;
ALTER TABLE transaction_revisions ADD COLUMN foreign_currency TEXT;
ALTER TABLE transaction_revisions ADD COLUMN exchange_rate TEXT;
