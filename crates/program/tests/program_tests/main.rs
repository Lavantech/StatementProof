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
mod git;
mod home_server_tests;
#[path = "../support/http_assistant.rs"]
mod http_assistant;
mod measure_model_tests;
#[path = "../../../local-processor/tests/support/ollama_server.rs"]
mod ollama_server;
mod perfect_ollama;
#[path = "../../../local-processor/tests/support/printed_rows.rs"]
mod printed_rows;
mod program;
mod release_check_tests;
mod setup_tests;
mod sign_off_check_tests;
#[path = "../../../local-processor/tests/support/synthetic_statement.rs"]
mod synthetic_statement;
