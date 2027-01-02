use std::io::Cursor;

use calamine::{Reader, Xlsx};
use proptest::prelude::{Strategy, prop_assert, prop_assert_eq};
use proptest::proptest;
use proptest::sample::select;
use statementproof_application::ExportFormat::{Csv, Ofx, Xlsx as XlsxFormat};
use statementproof_application::ExportScope::Everything;
use statementproof_application::{ItemResult, ProposedTransaction};
use statementproof_domain::{ForeignDetails, TransactionKind};

use crate::made_up_statement::{printed, same_statements_every_time};
use crate::processor::Processor;

const OPENING: i64 = 10_000;
const CAFE: i64 = 450;
const FIRST_ROW: usize = 6;
const FOREIGN_COLUMNS: [usize; 3] = [7, 8, 9];

#[derive(Debug, Clone)]
struct Abroad {
    charged: i64,
    amount: i64,
    currency: &'static str,
    rate: String,
    is_rate_first: bool,
}

#[derive(Debug, Clone, Copy)]
enum Slip {
    RateChanged,
    AmountChanged,
    CurrencyChanged,
    ChargeAsForeignAmount,
    LineLeftOut,
}

const SLIPS: [Slip; 5] = [
    Slip::RateChanged,
    Slip::AmountChanged,
    Slip::CurrencyChanged,
    Slip::ChargeAsForeignAmount,
    Slip::LineLeftOut,
];

fn abroad() -> impl Strategy<Value = Abroad> {
    let currency = select(&["USD", "EUR", "GBP", "JPY"][..]);
    let amounts = (500_000..900_000_i64, 1..400_000_i64);
    (amounts, currency, "[0-9]\\.[0-9]{3,6}", proptest::bool::ANY).prop_map(
        |((charged, amount), currency, rate, is_rate_first)| Abroad {
            charged,
            amount,
            currency,
            rate,
            is_rate_first,
        },
    )
}

impl Abroad {
    fn pdf(&self) -> String {
        let (amount, currency, rate) = (printed(self.amount), self.currency, &self.rate);
        let details = if self.is_rate_first {
            format!("Exchange rate {rate} • {amount} {currency}")
        } else {
            format!("{amount} {currency} • {rate} exchange rate")
        };
        format!(
            "Statement period: May 1, 2026 – May 28, 2026\n\
            Account number: **** **** **** 1234\n\
            Previous balance|New balance|Minimum payment\n\
            {}|{}|$10.00\n\
            Trans date|Post date|Description|Amount (CAD)\n\
            May 2|May 3|SYNTHETIC SOFTWARE|{}\n\
            ||{details}\n\
            May 5|May 5|SYNTHETIC CAFE|{}",
            printed(OPENING),
            printed(OPENING + self.charged + CAFE),
            printed(self.charged),
            printed(CAFE),
        )
    }

    fn right_answer(&self) -> Vec<ProposedTransaction> {
        let software = ProposedTransaction {
            last_line: FIRST_ROW + 1,
            foreign: ForeignDetails {
                amount: Some(printed(self.amount)),
                currency: Some(self.currency.to_owned()),
                exchange_rate: Some(self.rate.clone()),
            },
            ..purchase(
                FIRST_ROW,
                ["May 2", "May 3"],
                "SYNTHETIC SOFTWARE",
                self.charged,
            )
        };
        let cafe = purchase(FIRST_ROW + 2, ["May 5", "May 5"], "SYNTHETIC CAFE", CAFE);
        vec![software, cafe]
    }

    fn exported(&self) -> [String; 3] {
        [
            printed(self.amount).replace('$', ""),
            self.currency.to_owned(),
            self.rate.clone(),
        ]
    }
}

fn purchase(line: usize, dates: [&str; 2], description: &str, cents: i64) -> ProposedTransaction {
    let [transaction_date, posting_date] = dates.map(|date| Some(date.to_owned()));
    ProposedTransaction {
        category: None,
        first_line: line,
        last_line: line,
        transaction_date,
        posting_date,
        description: description.to_owned(),
        amount: printed(cents),
        kind: TransactionKind::Purchase,
        foreign: ForeignDetails::default(),
    }
}

fn slip_up(answer: &mut ProposedTransaction, slip: Slip) {
    let foreign = &mut answer.foreign;
    match slip {
        Slip::RateChanged => foreign.exchange_rate = Some("1.2".to_owned()),
        Slip::AmountChanged => foreign.amount = Some("$4,000.01".to_owned()),
        Slip::CurrencyChanged => foreign.currency = Some("CHF".to_owned()),
        Slip::ChargeAsForeignAmount => foreign.amount = Some(answer.amount.clone()),
        Slip::LineLeftOut => answer.last_line = answer.first_line,
    }
}

fn in_csv(file: &[u8]) -> Vec<Vec<String>> {
    let mut reader = csv::Reader::from_reader(file);
    let rows = reader.records().map(Result::unwrap);
    rows.map(|cells| {
        FOREIGN_COLUMNS
            .map(|column| cells[column].to_owned())
            .into()
    })
    .collect()
}

fn in_xlsx(file: &[u8]) -> Vec<Vec<String>> {
    let mut workbook = Xlsx::new(Cursor::new(file)).unwrap();
    let sheet = workbook.worksheet_range("Transactions").unwrap();
    let rows = sheet.rows().skip(1);
    rows.map(|cells| {
        FOREIGN_COLUMNS
            .map(|column| cells[column].to_string())
            .into()
    })
    .collect()
}

proptest! {
    #![proptest_config(same_statements_every_time())]

    #[test]
    fn foreign_details_reach_every_format_as_they_are_printed(made_up in abroad()) {
        let exported_as = |format| {
            let root = tempfile::tempdir().unwrap();
            let processor = Processor::in_folder(root.path());
            processor.add("may", &[&made_up.pdf()]);
            let results = processor.process_with(&|_| made_up.right_answer());
            assert!(matches!(results[..], [ItemResult::New(_)]), "{results:?}");
            processor.export_as(format, Everything);
            let [file] = processor.outbox_files().try_into().unwrap();
            file
        };
        let [amount, currency, rate] = made_up.exported();
        let expected = [made_up.exported().to_vec(), vec![String::new(); 3]];

        prop_assert_eq!(in_csv(&exported_as(Csv)), &expected);
        prop_assert_eq!(in_xlsx(&exported_as(XlsxFormat)), &expected);
        let ofx = String::from_utf8(exported_as(Ofx)).unwrap();
        let memo =
            format!("<MEMO>Purchase | Foreign amount {amount} {currency}, exchange rate {rate}</MEMO>");
        prop_assert_eq!(ofx.matches("Foreign").count(), 1);
        prop_assert!(ofx.contains(&memo), "{ofx}");
    }

    #[test]
    fn a_rate_that_the_assistant_left_out_is_exported_as_it_is_printed(made_up in abroad()) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add("may", &[&made_up.pdf()]);
        let mut answer = made_up.right_answer();
        answer[0].foreign.exchange_rate = None;

        processor.process_with(&|_| answer.clone());
        processor.export_as(Csv, Everything);

        let [file] = processor.outbox_files().try_into().unwrap();
        prop_assert_eq!(in_csv(&file), [made_up.exported().to_vec(), vec![String::new(); 3]]);
    }

    #[test]
    fn foreign_details_with_one_slip_are_never_exported(
        made_up in abroad(),
        slip in select(&SLIPS[..]),
    ) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add("may", &[&made_up.pdf()]);
        let mut answer = made_up.right_answer();
        slip_up(&mut answer[0], slip);

        let results = processor.process_with(&|_| answer.clone());
        processor.export(Everything);

        prop_assert!(matches!(results[..], [ItemResult::NeedsReview(_)]), "{results:?}");
        prop_assert_eq!(processor.outbox(), Vec::<String>::new());
    }
}
