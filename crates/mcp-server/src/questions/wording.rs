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
        Confirmation::Scan => "All of this is the same on the paper",
    }
}

pub(super) fn explain_refusal(problem: FileProblem) -> &'static str {
    match problem {
        FileProblem::OutsideFolder => {
            "This leads out of the folder, so StatementProof does not open it."
        }
        FileProblem::NotAFile => "This is not a file.",
        FileProblem::TooLarge => "The file is too large.",
        FileProblem::Unreadable => "StatementProof cannot open this. Check who may read it.",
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
            "This PDF shows neither text nor a scanned page. Download it from your bank again."
        }
        ReviewCause::ScanNeedsTesseract => {
            "This PDF is a scan. StatementProof needs the free program Tesseract to read it on \
            your computer. Install it with \"brew install tesseract\" on a Mac, or with \
            \"sudo apt install tesseract-ocr\" on Debian and Ubuntu."
        }
        ReviewCause::ScanWaiting => "StatementProof is still reading this scan.",
        ReviewCause::ScanUnclear => {
            "This PDF is a scan that StatementProof cannot read. Download the original PDF from \
            your bank, or scan each whole page again, upright and with at least 300 dpi."
        }
        ReviewCause::PdfTooLarge => {
            "This PDF is too large or too complex to read safely. \
            Download one PDF for each statement."
        }
        ReviewCause::PdfNotAStatement => {
            "This PDF does not look like a credit card statement. \
            StatementProof reads only credit card statements."
        }
        ReviewCause::PagesNotRead => "The assistant could not read every page of this PDF.",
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
        ReviewCause::ScanNotConfirmed => {
            "This PDF is a scan, and a program can misread a scan. Compare the answers below and \
            every transaction with the paper, and correct what is different."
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
