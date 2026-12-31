ALTER TABLE ai_page_readings ADD COLUMN statement INTEGER REFERENCES statements (id);

UPDATE ai_page_readings SET statement = (
    SELECT max(statement) FROM job_items WHERE job_items.pdf_sha256 = ai_page_readings.pdf_sha256
);

DROP TABLE job_item_causes;
DROP TABLE job_items;
DROP TABLE jobs;
