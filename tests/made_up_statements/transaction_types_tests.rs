use std::io::Cursor;

use calamine::{Reader, Xlsx};
use proptest::collection::vec;
use proptest::prelude::{Strategy, any, prop_assert, prop_assert_eq};
use proptest::proptest;
use proptest::sample::select;
use statementproof_application::ExportFormat::{Csv, Ofx, Xlsx as XlsxFormat};
use statementproof_application::ExportScope::Everything;
use statementproof_application::{ItemResult, ProposedTransaction};
use statementproof_domain::ForeignDetails;
use statementproof_domain::TransactionKind::{
    self, CashAdvance, Fee, Interest, OtherCharge, OtherCredit, Payment, Purchase, Refund,
};

use crate::made_up_statement::{printed, same_statements_every_time};
use crate::processor::Processor;

const OPENING: i64 = 1_000_000;
const FIRST_ROW: usize = 6;
const TYPES: [(TransactionKind, &str, &str); 8] = [
    (Purchase, "Purchase", "DEBIT"),
    (CashAdvance, "Cash advance", "CASH"),
    (Interest, "Interest", "INT"),
    (Fee, "Fee", "FEE"),
    (OtherCharge, "Other charge", "DEBIT"),
    (Payment, "Payment", "PAYMENT"),
    (Refund, "Refund", "CREDIT"),
    (OtherCredit, "Other credit", "CREDIT"),
];
const CATEGORIES: [&str; 3] = ["Restaurants", "Travel, Hotels and Fun", "Home & Office"];

#[derive(Debug, Clone)]
struct Entry {
    kind: TransactionKind,
    guess: TransactionKind,
    category: &'static str,
    cents: i64,
}

fn entry() -> impl Strategy<Value = Entry> {
    let kinds = TYPES.map(|(kind, _, _)| kind);
    let kind = (select(kinds.to_vec()), any::<proptest::sample::Index>());
    (kind, select(&CATEGORIES[..]), 1..90_000_i64).prop_map(
        move |((kind, guess), category, cents)| {
            let alike: Vec<TransactionKind> = kinds
                .into_iter()
                .filter(|other| other.increases_debt() == kind.increases_debt())
                .collect();
            Entry {
                kind,
                guess: *guess.get(&alike),
                category,
                cents,
            }
        },
    )
}

fn names_of(kind: TransactionKind) -> (&'static str, &'static str) {
    let named = TYPES.iter().find(|(named, _, _)| *named == kind);
    named.map(|(_, name, ofx)| (*name, *ofx)).unwrap()
}

impl Entry {
    fn printed_amount(&self) -> String {
        printed(if self.kind.increases_debt() {
            self.cents
        } else {
            -self.cents
        })
    }
}

fn pdf(entries: &[Entry], prints_types: bool) -> String {
    let change: i64 = entries
        .iter()
        .map(|entry| {
            if entry.kind.increases_debt() {
                entry.cents
            } else {
                -entry.cents
            }
        })
        .sum();
    let with_a_type = |kind: &str| {
        if prints_types {
            format!("{kind}|")
        } else {
            String::new()
        }
    };
    let rows: Vec<String> = entries
        .iter()
        .map(|entry| {
            let kind = with_a_type(&names_of(entry.kind).0.to_uppercase());
            let (category, amount) = (entry.category, entry.printed_amount());
            format!(
                "May 2|May 3|{kind}SYNTHETIC SHOP|{amount}\n||{}{category}",
                with_a_type("")
            )
        })
        .collect();
    format!(
        "Statement period: May 1, 2026 – May 28, 2026\n\
        Account number: **** **** **** 1234\n\
        Previous balance|New balance|Minimum payment\n\
        {}|{}|$10.00\n\
        Trans. date|Posted date|{}Details|Amount ($CAD)\n\
        {}",
        printed(OPENING),
        printed(OPENING + change),
        with_a_type("Type"),
        rows.join("\n"),
    )
}

fn answer(entries: &[Entry]) -> Vec<ProposedTransaction> {
    let entries = (FIRST_ROW..).step_by(2).zip(entries);
    entries
        .map(|(line, entry)| ProposedTransaction {
            first_line: line,
            last_line: line + 1,
            transaction_date: Some("May 2".to_owned()),
            posting_date: Some("May 3".to_owned()),
            kind: entry.guess,
            description: "SYNTHETIC SHOP".to_owned(),
            category: Some(entry.category.to_owned()),
            amount: entry.printed_amount(),
            foreign: ForeignDetails::default(),
        })
        .collect()
}

fn in_csv(file: &[u8]) -> Vec<[String; 2]> {
    let mut reader = csv::Reader::from_reader(file);
    let rows = reader.records().map(Result::unwrap);
    rows.map(|cells| [2, 4].map(|column| cells[column].to_owned()))
        .collect()
}

fn in_xlsx(file: &[u8]) -> Vec<[String; 2]> {
    let mut workbook = Xlsx::new(Cursor::new(file)).unwrap();
    let sheet = workbook.worksheet_range("Transactions").unwrap();
    let rows = sheet.rows().skip(1);
    rows.map(|cells| [2, 4].map(|column| cells[column].to_string()))
        .collect()
}

fn in_ofx(file: Vec<u8>) -> Vec<[String; 2]> {
    let file = String::from_utf8(file).unwrap().replace("&amp;", "&");
    let texts_in = |start: &str, end: &str| -> Vec<String> {
        let lines = file.lines().filter_map(|line| line.strip_prefix(start));
        lines
            .map(|text| text.strip_suffix(end).unwrap().to_owned())
            .collect()
    };
    let types = texts_in("<TRNTYPE>", "</TRNTYPE>").into_iter();
    let memos = texts_in("<MEMO>", "</MEMO>").into_iter();
    types.zip(memos).map(Into::into).collect()
}

proptest! {
    #![proptest_config(same_statements_every_time())]

    #[test]
    fn types_and_categories_reach_every_format(
        entries in vec(entry(), 1..6),
        prints_types in any::<bool>(),
    ) {
        let exported_as = |format| {
            let root = tempfile::tempdir().unwrap();
            let processor = Processor::in_folder(root.path());
            processor.add("may", &[&pdf(&entries, prints_types)]);
            let results = processor.process_with(&|_| answer(&entries));
            assert!(matches!(results[..], [ItemResult::New(_)]), "{results:?}");
            processor.export_as(format, Everything);
            let [file] = processor.outbox_files().try_into().unwrap();
            file
        };
        let expected = entries.iter().map(|entry| {
            let kind = if prints_types { entry.kind } else { entry.guess };
            (names_of(kind), entry.category)
        });
        let columns: Vec<[String; 2]> = expected
            .clone()
            .map(|((name, _), category)| [name, category].map(str::to_owned))
            .collect();
        let types_and_memos: Vec<[String; 2]> = expected
            .map(|((name, ofx_type), category)| {
                [ofx_type.to_owned(), format!("{name} | Category {category}")]
            })
            .collect();

        prop_assert_eq!(in_csv(&exported_as(Csv)), &columns[..]);
        prop_assert_eq!(in_xlsx(&exported_as(XlsxFormat)), &columns[..]);
        prop_assert_eq!(in_ofx(exported_as(Ofx)), types_and_memos);
    }

    #[test]
    fn a_category_that_is_not_printed_is_never_exported(entries in vec(entry(), 1..6)) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add("may", &[&pdf(&entries, true)]);
        let mut answer = answer(&entries);
        answer[0].category = Some("Groceries".to_owned());

        let results = processor.process_with(&|_| answer.clone());
        processor.export(Everything);

        prop_assert!(matches!(results[..], [ItemResult::NeedsReview(_)]), "{results:?}");
        prop_assert_eq!(processor.outbox(), Vec::<String>::new());
    }
}
