use statementproof_application::{
    Candidate, Evidence, EvidenceProblem, EvidenceReader, PrintedDates, StatementEvidence,
};
use statementproof_domain::{AmountOwed, Currency, Date, MaskedAccount, StatementPeriod};
use statementproof_pdf_statements::PdfStatementReader;

use statementproof_made_up_statements::draw_pages;

const STATEMENT: &str = "\
SYNTHETIC credit card statement
Statement period: Nov 15, 2026 – Dec 14, 2026
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
$100.00|$1,184.75|$10.00
Trans date|Post date|Description|Amount (CAD)
Nov 16|Nov 17|SYNTHETIC GROCER|$84.75
Dec 1|Dec 2|SYNTHETIC HOTEL|$1,000.05
||USD 730.00 @ 1.3699
Dec 3|Dec 3|Payment – thank you|–$100.05
Dec 13|Dec 14|SYNTHETIC SHOP|$100.00";

fn read(pages: &[&str]) -> StatementEvidence {
    PdfStatementReader
        .read_evidence(&draw_pages(pages))
        .unwrap()
}

fn read_with(line: &str) -> StatementEvidence {
    read(&[&format!("Credit limit|$5,000.00\n{line}")])
}

fn date(year: i16, month: i8, day: i8) -> Date {
    Date::new(year, month, day).unwrap()
}

fn period(first: Date, last: Date) -> StatementPeriod {
    StatementPeriod::new(first, last).unwrap()
}

fn november_to_december() -> StatementPeriod {
    period(date(2026, 11, 15), date(2026, 12, 14))
}

fn conflicting<T>(candidates: [(T, usize); 2]) -> Evidence<T> {
    Evidence::Conflicting {
        candidates: Vec::from(candidates.map(|(value, page)| Candidate { value, page })),
    }
}

fn owed(evidence: &StatementEvidence) -> [Option<i64>; 2] {
    [&evidence.opening_balance, &evidence.closing_balance]
        .map(|balance| balance.found().map(|amount| amount.cents()))
}

fn last_digits(evidence: &StatementEvidence) -> Option<&str> {
    evidence
        .account
        .found()
        .map(|account| account.last_digits())
}

fn entries(evidence: &StatementEvidence) -> Vec<(PrintedDates, i64)> {
    evidence
        .entries
        .iter()
        .map(|entry| (entry.dates, entry.printed_cents))
        .collect()
}

fn amounts(evidence: &StatementEvidence) -> Vec<i64> {
    evidence
        .entries
        .iter()
        .map(|entry| entry.printed_cents)
        .collect()
}

#[test]
fn a_pdf_is_read_when_other_bytes_come_first() {
    let pdf = [b"\r\n\r\n".as_slice(), &draw_pages(&[STATEMENT])].concat();

    let evidence = PdfStatementReader.read_evidence(&pdf).unwrap();

    assert_eq!(evidence, read(&[STATEMENT]));
}

#[test]
fn every_fact_and_entry_is_read_from_a_statement() {
    let evidence = read(&[STATEMENT]);

    assert_eq!(last_digits(&evidence), Some("1234"));
    assert_eq!(evidence.period.found(), Some(&november_to_december()));
    assert_eq!(owed(&evidence), [Some(100_00), Some(1_184_75)]);
    assert_eq!(evidence.balance_date.found(), Some(&date(2026, 12, 14)));
    assert_eq!(evidence.currency.found(), Some(&Currency::Cad));
    let two = |transacted: (i8, i8), posted: (i8, i8)| {
        PrintedDates::Two(
            date(2026, transacted.0, transacted.1),
            date(2026, posted.0, posted.1),
        )
    };
    assert_eq!(
        entries(&evidence),
        [
            (two((11, 16), (11, 17)), 84_75),
            (two((12, 1), (12, 2)), 1_000_05),
            (two((12, 3), (12, 3)), -100_05),
            (two((12, 13), (12, 14)), 100_00),
        ]
    );
    assert_eq!((evidence.entries[1].page, evidence.entries[1].line), (1, 8));
}

#[test]
fn a_balance_is_read_beside_or_below_its_label() {
    for text in [
        "Opening balance|$100.00\nClosing balance|$184.75",
        "Previous Balance: $100.00\nNew Balance: $184.75",
        "Previous balance ........ $100.00\nNew balance ........ $184.75",
        "Balance brought forward|100.00\nStatement balance|184.75",
        "Opening balance|Closing balance\n$100.00|$184.75",
        "Previous balance|CAD 100.00\nNew balance|CAD $184.75",
        "Previous balance, Nov 14/26|$100.00\nNew balance|=|$184.75",
        "Previous balance†|$100.00\nNew Balance‡|=|$184.75",
        "Previous balance¹|$100.00\nNew balance²|$184.75",
        "Previous Balance $100.00 Credit Limit $9,000.00\nEquals New Balance $184.75",
    ] {
        assert_eq!(
            owed(&read_with(text)),
            [Some(100_00), Some(184_75)],
            "{text}"
        );
    }
}

#[test]
fn a_balance_in_the_customers_favour_is_negative() {
    for text in ["$25.00 CR", "–$25.00", "-$25.00", "$25.00-", "($25.00)"] {
        let evidence = read_with(&format!("New balance|{text}"));

        assert_eq!(owed(&evidence)[1], Some(-25_00), "{text}");
    }
}

#[test]
fn a_mark_between_a_balance_and_the_next_label_is_read_or_refused() {
    for (text, closing) in [
        ("New balance|=|$25.00 CR", Some(-25_00)),
        ("New Balance $25.00 CR Credit Limit $9,000.00", Some(-25_00)),
        ("New balance $25.00 - Credit limit $9,000.00", None),
        ("New balance $25.00 - $5.00", None),
        ("New balance $25.00 5.00", None),
    ] {
        assert_eq!(owed(&read_with(text))[1], closing, "{text}");
    }
}

#[test]
fn a_missing_balance_is_reported_as_not_found() {
    let evidence = read(&[&STATEMENT.replace("New balance", "Rewards")]);

    assert_eq!(evidence.opening_balance.found().unwrap().cents(), 100_00);
    assert_eq!(evidence.closing_balance, Evidence::NotFound);
}

#[test]
fn a_balance_without_cents_is_not_read() {
    assert_eq!(
        read_with("New balance|$184").closing_balance,
        Evidence::NotFound
    );
}

#[test]
fn a_fact_repeated_with_the_same_value_is_not_a_conflict() {
    let evidence = read(&[STATEMENT, "New balance|$1,184.75"]);

    assert_eq!(owed(&evidence)[1], Some(1_184_75));
}

#[test]
fn facts_that_differ_between_pages_are_conflicting() {
    let evidence = read(&[
        STATEMENT,
        "Page 2",
        "New balance|$1,184.57\nAccount number: **** **** **** 9876\n\
         Statement period: Nov 15, 2026 – Dec 15, 2026",
    ]);

    let account = |digits| MaskedAccount::from_printed(digits).unwrap();
    let a_day_longer = period(date(2026, 11, 15), date(2026, 12, 15));
    assert_eq!(
        evidence.closing_balance,
        conflicting([
            (AmountOwed::from_cents(1_184_75), 1),
            (AmountOwed::from_cents(1_184_57), 3)
        ])
    );
    assert_eq!(
        evidence.account,
        conflicting([(account("1234"), 1), (account("9876"), 3)])
    );
    assert_eq!(
        evidence.period,
        conflicting([(november_to_december(), 1), (a_day_longer, 3)])
    );
    assert_eq!(owed(&evidence)[0], Some(100_00));
}

#[test]
fn the_period_is_read_in_many_date_formats() {
    for text in [
        "Statement period|November 15 - December 14, 2026",
        "Statement period: 15 Nov 2026 to 14 Dec 2026",
        "Statement period from Nov. 15, 2026 through Dec. 14, 2026",
        "Statement period 2026-11-15 to 2026-12-14",
        "Statement period: Nov 15, 2026- Dec 14, 2026",
        "Statement period: Nov 15, 2026 -Dec 14, 2026",
        "Billing cycle: 11/15/2026 - 12/14/2026",
        "Billing period|15/11/2026-14/12/2026",
        "Opening/Closing Date 11/15/26 – 12/14/26",
        "November 15, 2026 to December 14, 2026",
        "Account|Opening date|Closing date\nSample|Nov 15, 2026|Dec 14, 2026",
        "Opening date: Nov 15, 2026\nClosing date: Dec 14, 2026",
    ] {
        assert_eq!(
            read_with(text).period.found(),
            Some(&november_to_december()),
            "{text}"
        );
    }
}

#[test]
fn a_period_that_reads_two_ways_is_conflicting() {
    let evidence = read_with("Statement period: 01/02/2026 to 03/04/2026\n03/02/2026|SHOP|$5.00");

    assert_eq!(
        evidence.period,
        conflicting([
            (period(date(2026, 1, 2), date(2026, 3, 4)), 1),
            (period(date(2026, 2, 1), date(2026, 4, 3)), 1)
        ])
    );
    assert_eq!(entries(&evidence), [(PrintedDates::Unclear, 5_00)]);
}

#[test]
fn a_missing_period_is_not_guessed_from_entries() {
    let evidence = read_with("Nov 16|SYNTHETIC GROCER|$84.75\nDec 3|SYNTHETIC SHOP|$5.00");

    assert_eq!(evidence.period, Evidence::NotFound);
    assert_eq!(evidence.balance_date, Evidence::NotFound);
    assert_eq!(
        entries(&evidence),
        [
            (PrintedDates::Unclear, 84_75),
            (PrintedDates::Unclear, 5_00)
        ]
    );
}

#[test]
fn entries_without_a_year_take_it_from_the_period() {
    let evidence = read_with(
        "Statement period: Dec 15, 2026 – Jan 14, 2027\n\
         Dec 20|SYNTHETIC GROCER|$84.75\n01/03|SYNTHETIC SHOP|$5.00",
    );

    assert_eq!(
        entries(&evidence),
        [
            (PrintedDates::One(date(2026, 12, 20)), 84_75),
            (PrintedDates::One(date(2027, 1, 3)), 5_00),
        ]
    );
}

#[test]
fn the_date_printed_with_the_closing_balance_is_the_balance_date() {
    let evidence = read_with(
        "Statement period: Nov 15, 2026 – Dec 14, 2026\n\
         New balance as of Dec 13, 2026||$184.75",
    );

    assert_eq!(owed(&evidence)[1], Some(184_75));
    assert_eq!(evidence.balance_date.found(), Some(&date(2026, 12, 13)));
}

#[test]
fn only_the_last_four_digits_of_an_account_are_kept() {
    for text in [
        "Account number: 1111 2222 3333 1234",
        "Account number|XXXX XXXX XXXX 1234",
        "Card number: ************1234",
        "Account ending in 1234",
        "SYNTHETIC CUSTOMER|•••• •••• •••• 1234",
    ] {
        assert_eq!(last_digits(&read_with(text)), Some("1234"), "{text}");
    }
}

#[test]
fn an_unmasked_reference_is_not_taken_for_an_account() {
    let evidence = read_with("Reference|1111 2222 3333 1234\nCall|555-010-1234");

    assert_eq!(evidence.account, Evidence::NotFound);
}

#[test]
fn the_currency_comes_from_the_statement_or_stays_unknown() {
    for (text, currency) in [
        ("Amount (USD)", Some(Currency::Usd)),
        ("AMOUNT ($CAD)", Some(Currency::Cad)),
        ("Amount (USD$)", Some(Currency::Usd)),
        ("All amounts are in Canadian dollars", Some(Currency::Cad)),
        ("New balance|AUD 184.75", Some(Currency::Aud)),
        ("Hotel|USD 730.00 @ 1.3699", None),
    ] {
        assert_eq!(
            read_with(text).currency.found().copied(),
            currency,
            "{text}"
        );
    }
}

#[test]
fn credits_are_negative_however_they_are_marked() {
    let evidence = read_with(
        "Statement period: Nov 15, 2026 – Dec 14, 2026\n\
         Nov 16|PAYMENT|$1.00 CR\nNov 17|PAYMENT|–$2.00\nNov 18|PAYMENT|3.00-\n\
         Nov 19|PAYMENT|($4.00)\nNov 20|PAYMENT|- $5.00",
    );

    assert_eq!(amounts(&evidence), [-1_00, -2_00, -3_00, -4_00, -5_00]);
}

#[test]
fn dated_lines_that_are_not_transactions_are_not_entries() {
    let evidence = read_with(
        "Statement period: Nov 15, 2026 – Dec 14, 2026\n\
         Nov 15|Previous balance|$100.00\n\
         Dec 14|New balance|$184.75\n\
         Jan 5, 2027|Payment due|$10.00\n\
         Mar 1, 2020|Customer since|$0.00\n\
         Nov 16|Interest rate 19.99%\n\
         Nov 17|SYNTHETIC GROCER|$84.75",
    );

    assert_eq!(amounts(&evidence), [84_75]);
}

#[test]
fn a_reference_before_two_dates_does_not_hide_an_entry() {
    let evidence = read_with(
        "Statement period: Nov 15, 2026 – Dec 14, 2026\n\
         001|Nov 16|Nov 17|SYNTHETIC GROCER|$84.75\n\
         A12345|Nov 18|Nov 19|7 SYNTHETIC SHOP|$5.00\n\
         1234|Nov 15, 2026|Dec 14, 2026|$184.75\n\
         $10.00|Nov 20|Nov 21|SYNTHETIC SHOP|$6.00\n\
         Nov 22|Nov 23|24 SYNTHETIC SHOP|$7.00",
    );

    let both = |first, second| PrintedDates::Two(date(2026, 11, first), date(2026, 11, second));
    assert_eq!(
        entries(&evidence),
        [
            (both(16, 17), 84_75),
            (both(18, 19), 5_00),
            (both(22, 23), 7_00)
        ]
    );
}

#[test]
fn a_number_at_the_start_of_a_description_is_not_taken_for_a_year() {
    let evidence = read_with(
        "Statement period: Nov 15, 2026 – Dec 14, 2026\n\
         Nov 16|Nov 17|1234 SYNTHETIC SHOP|$1.00\n\
         Nov 18|Nov 19|2015 SYNTHETIC SHOP|$2.00\n\
         Nov 20|1234 SYNTHETIC SHOP|$3.00\n\
         Nov 21, 2026|Nov 22, 2026|1234 SYNTHETIC SHOP|$4.00\n\
         Mar 1, 1998|Customer since|$0.00",
    );

    let both = |first, second| PrintedDates::Two(date(2026, 11, first), date(2026, 11, second));
    assert_eq!(
        entries(&evidence),
        [
            (both(16, 17), 1_00),
            (both(18, 19), 2_00),
            (PrintedDates::One(date(2026, 11, 20)), 3_00),
            (both(21, 22), 4_00)
        ]
    );
}

#[test]
fn a_pdf_that_is_not_a_credit_card_statement_is_refused() {
    let invoice = draw_pages(&["Invoice\nNew balance|$184.75"]);

    assert_eq!(
        PdfStatementReader.read_evidence(&invoice).err(),
        Some(EvidenceProblem::NotACreditCardStatement)
    );
}

#[test]
fn debug_output_hides_what_the_statement_says() {
    let evidence = read(&[STATEMENT]);
    let output = format!(
        "{evidence:?} {:?} {:?} {:?}",
        evidence.account, evidence.closing_balance, evidence.entries
    );

    for private in ["1234", "118475", "1,184", "8475", "GROCER", "2026"] {
        assert!(!output.contains(private), "{private}");
    }
}
