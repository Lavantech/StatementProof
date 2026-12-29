mod ai_reading_tests;
#[path = "../support/assistant.rs"]
mod assistant;
mod assistant_tests;
mod backup_guide_tests;
#[path = "../../../local-processor/tests/support/bank_files.rs"]
mod bank_files;
mod command_line_tests;
#[path = "../../../local-processor/tests/support/fake_ollama.rs"]
mod fake_ollama;
#[path = "../../../language-models/tests/support/fake_server.rs"]
mod fake_server;
#[path = "../../../local-processor/tests/support/file_names.rs"]
mod file_names;
mod home_server_tests;
#[path = "../support/http_assistant.rs"]
mod http_assistant;
#[path = "../../../pdf-statements/tests/support/mod.rs"]
mod pdf;
mod program;
mod review_page_tests;
#[path = "../../../local-processor/tests/support/synthetic_statement.rs"]
mod synthetic_statement;
