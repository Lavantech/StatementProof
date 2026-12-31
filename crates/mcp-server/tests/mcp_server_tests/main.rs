mod assistant;
mod assistant_key_tests;
mod assistant_over_http_tests;
#[path = "../../../local-processor/tests/support/bank_files.rs"]
mod bank_files;
mod export_formats_tests;
mod export_questions_tests;
#[path = "../../../local-processor/tests/support/file_names.rs"]
mod file_names;
mod folder_permission_tests;
mod form_text_tests;
#[path = "../../../local-processor/tests/support/full_disk.rs"]
mod full_disk;
#[path = "../../../local-processor/tests/support/mood.rs"]
mod mood;
mod passed_answers_tests;
#[path = "../../../local-processor/tests/support/printed_rows.rs"]
mod printed_rows;
mod private_data_tests;
mod read_pages_tests;
mod refused_calls_tests;
mod shown_forms;
mod statement_gaps_tests;
mod statement_questions_tests;
#[path = "../../../local-processor/tests/support/synthetic_statement.rs"]
mod synthetic_statement;
mod tool_contract_tests;
mod tool_results_tests;
#[path = "../../../local-processor/tests/support/without_statements.rs"]
mod without_statements;
#[path = "../support/written_reading.rs"]
mod written_reading;
