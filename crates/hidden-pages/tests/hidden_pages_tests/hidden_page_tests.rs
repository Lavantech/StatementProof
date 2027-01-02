use statementproof_application::{PrintedPage, ProposedTransaction};
use statementproof_domain::{ForeignDetails, TransactionKind};
use statementproof_hidden_pages::HiddenPage;

const README: &str = include_str!("../../../../README.md");
const LINES: [&str; 3] = [
    "Purchases",
    "Mar 4  Mar 5  SYNTHETIC CAFE  $4.50",
    "Mar 6  Mar 7  Payment – thank you  –$1,100.00",
];

fn page(lines: &[&str]) -> HiddenPage {
    HiddenPage::of(&PrintedPage {
        number: 3,
        lines: lines.iter().copied().map(str::to_owned).collect(),
    })
}

fn hidden(line: &str) -> String {
    let lines = page(&[line]).into_lines();
    lines[0].strip_prefix("1| ").unwrap().to_owned()
}

fn read(dates: [Option<&str>; 2], description: &str, amount: &str) -> ProposedTransaction {
    let [transaction_date, posting_date] = dates.map(|date| date.map(str::to_owned));
    ProposedTransaction {
        category: None,
        first_line: 2,
        last_line: 3,
        transaction_date,
        posting_date,
        description: description.to_owned(),
        amount: amount.to_owned(),
        kind: TransactionKind::Payment,
        foreign: ForeignDetails::default(),
    }
}

#[test]
fn a_page_has_line_numbers_and_codes() {
    assert_eq!(
        page(&LINES).into_lines(),
        [
            "1| Purchases",
            "2| Mar 4  Mar 5  W1 W2  A3",
            "3| Mar 6  Mar 7  Payment – thank you  -A4",
        ]
    );
}

#[test]
fn the_readme_shows_what_the_assistant_really_gets() {
    let example = |title: &str| {
        let line = README.lines().find_map(|line| line.strip_prefix(title));
        line.unwrap().trim_start()
    };

    assert_eq!(
        hidden(example("Printed on your statement")),
        example("What your assistant gets")
    );
}

#[test]
fn hidden_words_come_back_as_they_were_printed() {
    let page = page(&LINES);
    for (answered, printed) in [
        (
            read([Some("Mar 4"), Some("Mar 5")], "W1 W2", "A3"),
            read([Some("Mar 4"), Some("Mar 5")], "SYNTHETIC CAFE", "$4.50"),
        ),
        (
            read([None, Some("Mar 7")], "Payment – thank you", "-A4"),
            read([None, Some("Mar 7")], "Payment – thank you", "–$1,100.00"),
        ),
        (
            read([Some("W1"), None], "W9 W1", "A4"),
            read([Some("SYNTHETIC"), None], "W9 SYNTHETIC", "–$1,100.00"),
        ),
        (
            read([None, Some("W2")], "W1", "A3"),
            read([None, Some("CAFE")], "SYNTHETIC", "$4.50"),
        ),
    ] {
        assert!(page.reveal(answered) == printed);
    }
}

#[test]
fn hidden_foreign_details_come_back_as_they_were_printed() {
    let page = page(&["$20.00 EUR • 1.36950 exchange rate"]);
    let details = |texts: [&str; 3]| {
        let [amount, currency, exchange_rate] = texts.map(|text| Some(text.to_owned()));
        ForeignDetails {
            amount,
            currency,
            exchange_rate,
        }
    };
    let answered = ProposedTransaction {
        foreign: details(["A1", "W2", "W3"]),
        ..read([None, None], "", "")
    };

    assert!(page.reveal(answered).foreign == details(["$20.00", "EUR", "1.36950"]));
}

#[test]
fn a_hidden_category_comes_back_as_it_was_printed() {
    let page = page(&["Type  Category", "Cash advance  Home & Office"]);
    let answered = ProposedTransaction {
        category: Some("W1 & W2".to_owned()),
        ..read([None, None], "", "")
    };

    assert_eq!(
        page.reveal(answered).category.as_deref(),
        Some("Home & Office")
    );
    assert_eq!(
        page.into_lines(),
        ["1| Type  Category", "2| Cash advance  W1 & W2"]
    );
}

#[test]
fn only_words_of_every_statement_and_dates_stay_readable() {
    for readable in [
        "Trans date  Post date  Description  Amount (CAD)",
        "PURCHASES: Total interest charges",
        "Opening/closing dates",
        "Dec 2026 15 Dec, 2026 Dec 15 2026",
        "Statement for December 2026",
        "Page of  Total  15 Dec 16 Dec",
        "Dec 2026  4  Mar",
        "31/12/26 12/31/2026 2026.12.31 26-12-31 31-12  2026 Dec",
        "Mar. 4, 2026 2026-03-04 03/04/26 3/4 03-04 4.3.2026",
        "$ – * | CR DR USD AUD",
    ] {
        assert_eq!(hidden(readable), readable);
    }
    for (private, sent) in [
        ("JANE SAMPLE", "W1 W2"),
        ("12 SAMPLE STREET 7", "W1 W2 W3 W4"),
        ("Page 1 of 3", "Page W1 of W2"),
        ("JO 20AB 3-4-JANE JANE-2026-X", "W1 W2 W3 W4"),
        (
            "Account number: **** **** **** 1234",
            "Account number: **** **** **** W1",
        ),
        ("1111-1111-1111-1111", "W1"),
        ("555-123-4567", "W1"),
        ("12-3456 1/2/3/4 1.5", "W1 W2 W3"),
        ("3012 1812 123 012345", "W1 W2 W3 W4"),
        (
            "2011 1987 number 2034 15 2034 15, 1999",
            "W1 W2 number W3 W4 W5 W6 W7",
        ),
        ("2034", "W1"),
        ("4 5 0 0 number 12 3456", "W1 W2 W3 W4 number W5 W6"),
        ("Mar JANE 2034", "W1 W2 W3"),
        ("APRIL MAY  JUNE SAMPLE", "W1 W2  W3 W4"),
        ("4  5   0  0", "W1  W2   W3  W4"),
        ("number  12  34", "number  W1  W2"),
        ("1 of 3  15 Dec", "W1 of W2  15 Dec"),
        ("XXXX 2034 Nov 15", "W1 W2 Nov 15"),
        ("12-34-56 13/13 32-12 0/4", "W1 W2 W3 W4"),
        ("2026-13-13 04-03-1234 04-2026-03", "W1 W2 W3"),
        ("sample@example.com", "W1"),
        ("Ref/JANE", "W1"),
        ("MARKET", "W1"),
        ("$1,234.56 1.234,56 0.05", "A1 A2 A3"),
        (
            "-$4.50 –$4.50 −4.50 $4.50- ($4.50) 4.50CR",
            "-A1 -A2 -A3 -A4 -A5 -A6",
        ),
        ("USD 730.00 @ 1.3699", "USD A1 @ W2"),
        ("4.5O 12a.50 1:2.50", "W1 W2 W3"),
    ] {
        assert_eq!(hidden(private), sent);
    }
}
