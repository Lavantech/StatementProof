CREATE TABLE export_folder (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    real_path BLOB NOT NULL
) STRICT;
