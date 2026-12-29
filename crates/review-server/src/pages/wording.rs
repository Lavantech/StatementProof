use syncengine_application::{ReviewCause, StatementKey};

const CENTS_IN_A_UNIT: u64 = 100;
const DIGITS_IN_A_GROUP: usize = 3;

pub(crate) fn amount(cents: i64) -> String {
    let sign = if cents.is_negative() { "-" } else { "" };
    let units = (cents.unsigned_abs() / CENTS_IN_A_UNIT).to_string();
    let grouped: Vec<String> = units
        .as_bytes()
        .rchunks(DIGITS_IN_A_GROUP)
        .rev()
        .map(|group| String::from_utf8_lossy(group).into_owned())
        .collect();
    let rest = cents.unsigned_abs() % CENTS_IN_A_UNIT;
    format!("{sign}{}.{rest:02}", grouped.join(","))
}

pub(crate) fn statement_name(key: &StatementKey) -> String {
    format!(
        "{} •••• {}, {} to {}",
        key.currency.code(),
        key.account.last_digits(),
        key.period.first(),
        key.period.last()
    )
}

pub(crate) fn explain(cause: ReviewCause) -> &'static str {
    match cause {
        ReviewCause::SourceMissing => "There is nothing to read.",
        ReviewCause::SourceFormatUnsupported => {
            "SyncEngine cannot read this file format. Download the statement as CSV or PDF."
        }
        ReviewCause::SourcesAmbiguous => {
            "It is unclear which of these files belong together. \
            Keep one CSV and one PDF for each statement."
        }
        ReviewCause::SourceUnreadable => {
            "A file cannot be read as it is. Answer the questions about it, or download it again."
        }
        ReviewCause::ColumnsUnknown => {
            "The CSV names its columns in a way SyncEngine does not know. \
            Choose what each column holds."
        }
        ReviewCause::CsvPossiblyNotRead => {
            "Another file could not be read, and it may be the CSV of this PDF. \
            Resolve or remove that file first."
        }
        ReviewCause::SourcesChanged => "The files changed. Process the statements again.",
        ReviewCause::PdfMissing => {
            "There is no PDF to check this CSV. \
            Add the PDF, or copy a few values from your statement."
        }
        ReviewCause::AiNeeded => {
            "There is no CSV, and only AI can read the transactions of a PDF. \
            Choose an AI model in the configuration, or add the CSV."
        }
        ReviewCause::AiReadingUnfinished => "AI has not finished reading this file yet.",
        ReviewCause::AiUnavailable => {
            "The AI model could not be reached or was too busy. Pages it already read are kept."
        }
        ReviewCause::AiRefused => {
            "The AI model refused to read this file. \
            Check the model, the address and the key in the configuration."
        }
        ReviewCause::AiAnswerUnusable => {
            "The AI model gave an answer that does not fit the file. \
            Try again or choose another model."
        }
        ReviewCause::AiRowUnread => {
            "The date or the amount of a transaction read by AI is not clear."
        }
        ReviewCause::PdfEntryNotReadByAi => "The PDF shows a transaction that AI left out.",
        ReviewCause::AccountNotFound => "The PDF does not show the account number.",
        ReviewCause::AccountConflicting => "The PDF shows several account numbers.",
        ReviewCause::PeriodNotFound => "The PDF does not show the statement period.",
        ReviewCause::PeriodConflicting => "The PDF shows several statement periods.",
        ReviewCause::OpeningBalanceNotFound => "The PDF does not show the opening balance.",
        ReviewCause::OpeningBalanceConflicting => "The PDF shows several opening balances.",
        ReviewCause::ClosingBalanceNotFound => "The PDF does not show the closing balance.",
        ReviewCause::ClosingBalanceConflicting => "The PDF shows several closing balances.",
        ReviewCause::BalanceDateNotFound => "The PDF does not show the date of the balance.",
        ReviewCause::BalanceDateConflicting => "The PDF shows several dates for the balance.",
        ReviewCause::BalanceDateOutsidePeriod => {
            "The date of the balance is outside the statement period."
        }
        ReviewCause::CurrencyNotFound => "No file names the currency.",
        ReviewCause::CurrencyConflicting => "The PDF names several currencies.",
        ReviewCause::CurrencyDiffers => "The CSV and the PDF name different currencies.",
        ReviewCause::CsvRowUnread => "A row of the CSV cannot be read as a transaction.",
        ReviewCause::CsvRowNotOnPdf => "The CSV has a transaction that the PDF does not show.",
        ReviewCause::PdfEntryNotInCsv => {
            "The PDF shows a transaction that the CSV does not have. Download the CSV again."
        }
        ReviewCause::BalanceChangeDiffers => {
            "The transactions do not add up to the change between the two balances."
        }
        ReviewCause::PostingDateMissing => {
            "A transaction has no posting date. \
            The setting missing_posting_dates can allow the transaction date instead."
        }
        ReviewCause::OverlapsAnotherStatement => {
            "The statement shares days with another recorded statement of this account."
        }
        ReviewCause::DiffersFromRecorded => {
            "The statement was recorded before with transactions that are too different to update."
        }
        ReviewCause::DetailsForgotten => {
            "The recorded transactions were forgotten, so a change cannot be compared."
        }
    }
}
