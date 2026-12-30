use statementproof_application::{Confirmation, FileProblem, ReviewCause};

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
        ReviewCause::PdfUnreadable => {
            "StatementProof cannot read this PDF. Download it from your bank again."
        }
        ReviewCause::PdfNeedsPassword => {
            "This PDF needs a password. Save a copy without one and put it in the folder."
        }
        ReviewCause::PdfWithoutText => {
            "This PDF has only pictures and no text, like a scan. Download the original PDF \
            from your bank."
        }
        ReviewCause::PdfTooLarge => {
            "This PDF is too large or too complex to read safely. \
            Download one PDF for each statement."
        }
        ReviewCause::PdfNotAStatement => {
            "This PDF does not look like a credit card statement. \
            StatementProof reads only credit card statements."
        }
        ReviewCause::PdfChanged => "The files changed. Export the statements again.",
        ReviewCause::AiNeeded => {
            "Only AI can read the transactions of a PDF, and no AI model is chosen. \
            Choose one in the configuration."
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
            "The AI model declined to read a page of this file. Try again or choose another model."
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
        ReviewCause::CurrencyNotFound => "The PDF does not name the currency.",
        ReviewCause::CurrencyConflicting => "The PDF names several currencies.",
        ReviewCause::BalanceChangeDiffers => {
            "The transactions do not add up to the change between the two balances. \
            Compare the balances and the days with your statement."
        }
        ReviewCause::PostingDateMissing => {
            "A transaction has no posting date. \
            The setting missing_posting_dates can allow the transaction date instead."
        }
        ReviewCause::DirectionUnproven => {
            "The PDF does not mark payments, and some amounts cancel each other out. The balances \
            do not prove which of them are payments. Compare them with your statement."
        }
        ReviewCause::BankIdsRepeat => {
            "The bank gave the same ID to different transactions. \
            A finance app may skip all but one of them."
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
