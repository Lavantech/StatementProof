ALTER TABLE exports ADD COLUMN folder BLOB;

UPDATE exports SET folder = (SELECT real_path FROM export_folder);

DROP VIEW current_exports;

CREATE VIEW current_exports AS
SELECT
    exports.id AS export,
    exports.format,
    exports.folder,
    exports.file_name,
    exported.statement,
    exported.position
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
