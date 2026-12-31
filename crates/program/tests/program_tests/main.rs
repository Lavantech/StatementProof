#[path = "../support/assistant.rs"]
mod assistant;
mod assistant_settings_tests;
mod assistant_tests;
mod backup_guide_tests;
#[path = "../../../local-workspace/tests/support/bank_files.rs"]
mod bank_files;
mod command_line_tests;
mod fake_claude_code;
#[path = "../../../local-workspace/tests/support/file_names.rs"]
mod file_names;
mod git;
mod home;
mod home_server_tests;
mod homebrew_formula_tests;
#[path = "../support/http_assistant.rs"]
mod http_assistant;
mod installer_tests;
mod measure_model_tests;
mod permitted_folders_tests;
#[path = "../../../local-workspace/tests/support/printed_rows.rs"]
mod printed_rows;
mod program;
mod reading_assistant;
mod ready_made_program_tests;
mod release_check_tests;
mod right_reading;
mod setup_tests;
mod sign_off_check_tests;
#[path = "../../../local-workspace/tests/support/synthetic_statement.rs"]
mod synthetic_statement;
#[path = "../../../mcp-server/tests/support/written_reading.rs"]
mod written_reading;
