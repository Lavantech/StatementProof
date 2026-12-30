use statementproof_application::{
    Confirmation, FileProblem, NeededColumn, ReviewCause, StatementField,
};

const CENTS_IN_A_UNIT: u64 = 100;
const DIGITS_IN_A_GROUP: usize = 3;

pub(super) fn amount(cents: i64) -> String {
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

pub(super) fn confirm(confirmation: Confirmation) -> &'static str {
    match confirmation {
        Confirmation::Direction => "Purchases and payments are the right way round",
        Confirmation::NoBankIds => "Export this statement without the bank's IDs",
        Confirmation::AnotherAccount => {
            "Record it under this account number too. \
            I will not import the file with the other number, or I will delete its transactions"
        }
    }
}

pub(super) fn name_needed(column: NeededColumn) -> &'static str {
    match column {
        NeededColumn::Date => "the date",
        NeededColumn::Description => "the description",
        NeededColumn::Amount => "the amount",
        NeededColumn::Currency => "the currency",
    }
}

pub(super) fn name_field(field: StatementField) -> &'static str {
    match field {
        StatementField::TransactionId => "Transaction ID of the bank",
        StatementField::TransactionDate => "Transaction date",
        StatementField::PostingDate => "Posting date",
        StatementField::Description => "Description",
        StatementField::Type => "Type of transaction",
        StatementField::Amount => "Amount",
        StatementField::Debit => "Debit, what you spent",
        StatementField::Credit => "Credit, what was paid back",
        StatementField::Currency => "Currency",
    }
}

pub(super) fn explain_refusal(problem: FileProblem) -> &'static str {
    match problem {
        FileProblem::UndeclaredFolder | FileProblem::OutsideFolder => {
            "This leads outside the statement folders, so StatementProof does not open it."
        }
        FileProblem::NotAFile => "This is not a file.",
        FileProblem::TooLarge => "The file is too large.",
        FileProblem::Unreadable => "StatementProof cannot open the file. Check who may read it.",
    }
}

pub(super) fn explain(cause: ReviewCause) -> &'static str {
    match cause {
        ReviewCause::SourceMissing => "There is nothing to read.",
        ReviewCause::SourceFormatUnsupported => {
            "StatementProof cannot read this file format. Download the statement as CSV or PDF."
        }
        ReviewCause::SourcesAmbiguous => {
            "It is unclear which of these files belong together. \
            Keep one CSV and one PDF for each statement."
        }
        ReviewCause::SourceUnreadable => {
            "StatementProof cannot read this file. Download it from your bank again."
        }
        ReviewCause::ColumnsUnknown => {
            "The CSV names its columns in a way StatementProof does not know. \
            Choose what each column holds."
        }
        ReviewCause::CsvPossiblyNotRead => {
            "Another file could not be read, and it may be the CSV of this PDF. \
            Resolve or remove that file first."
        }
        ReviewCause::SourcesChanged => "The files changed. Export the statements again.",
        ReviewCause::PdfMissing => {
            "There is no PDF to check this CSV. Copy a few values from your statement, \
            or skip this and add the PDF to the folder."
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
        ReviewCause::AiDeclined => {
            "The AI model declined to read a page of this file. Try again, choose another model, \
            or add the CSV."
        }
        ReviewCause::AiAnswerUnusable => {
            "The AI model gave an answer that does not fit the file. \
            Try again or choose another model."
        }
        ReviewCause::AiRowUnread => {
            "The date or the amount of a transaction read by AI is not clear."
        }
        ReviewCause::AiRowNotOnPdf => {
            "AI read transactions that cancel each other out, and StatementProof cannot find them \
            on the PDF."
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
            "The transactions do not add up to the change between the two balances. \
            Compare the balances and the days with your statement."
        }
        ReviewCause::PostingDateMissing => {
            "A transaction has no posting date. \
            The setting missing_posting_dates can allow the transaction date instead."
        }
        ReviewCause::NoRowInPeriod => {
            "The CSV has transactions, but none in the statement period you wrote. \
            Check the period."
        }
        ReviewCause::DirectionUnproven => {
            "The two balances do not prove which amounts are purchases and which are payments. \
            Check the amounts."
        }
        ReviewCause::BankIdsRepeat => {
            "The bank gave the same ID to different transactions. \
            A finance app may skip all but one of them."
        }
        ReviewCause::RecordedForAnotherAccount => {
            "The same CSV was recorded before under another account number. \
            A second statement would repeat all its transactions."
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
