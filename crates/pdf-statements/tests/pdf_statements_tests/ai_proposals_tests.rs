use statementproof_application::{
    EvidenceReader, PrintedPage, ProposalReader, ProposedPages, ProposedTransaction, RowProblem,
    StatementEvidence,
};
use statementproof_domain::TransactionKind::{
    self, CashAdvance, Fee, Interest, OtherCharge, OtherCredit, Payment, Purchase, Refund,
};
use statementproof_domain::{Date, DateOrder, ForeignDetails, Transaction};
use statementproof_pdf_statements::PdfStatementReader;

use statementproof_made_up_statements::draw_pages;

const TITLE: &str = "Your credit limit is unchanged";
const SUMMARY: &str = "\
Statement period: Nov 15, 2026 – Dec 14, 2026
Account number: **** 1234";
const PURCHASES: &str = "\
Trans date|Post date|Description|Amount (CAD)
Nov 16|Nov 17|SYNTHETIC GROCER|$84.75";
const NUMBERED_MONTHS: &str = "Statement period: 01/02/2026 to 03/04/2026";

type Row = Result<Transaction, RowProblem>;

fn evidence(pages: &[&str]) -> StatementEvidence {
    PdfStatementReader
        .read_evidence(&draw_pages(&[&[TITLE], pages].concat()))
        .unwrap()
}

fn proposed(dates: [Option<&str>; 2], amount: &str, kind: TransactionKind) -> ProposedTransaction {
    let [transaction_date, posting_date] = dates.map(|date| date.map(str::to_owned));
    ProposedTransaction {
        category: None,
        first_line: 1,
        last_line: 1,
        transaction_date,
        posting_date,
        description: "SYNTHETIC GROCER".to_owned(),
        amount: amount.to_owned(),
        kind,
        foreign: ForeignDetails::default(),
    }
}

fn posted_on(date: &str) -> ProposedTransaction {
    proposed([None, Some(date)], "1.00", Purchase)
}

fn read(evidence: &StatementEvidence, proposals: &[ProposedTransaction]) -> Vec<Row> {
    let pages = ProposedPages::from([(2, proposals.to_vec())]);
    let rows = PdfStatementReader.read_proposals(evidence, &pages);
    let numbers: Vec<usize> = rows.iter().map(|row| row.number).collect();
    assert_eq!(numbers, (1..=proposals.len()).collect::<Vec<usize>>());
    rows.into_iter().map(|row| row.outcome).collect()
}

fn read_one(proposal: ProposedTransaction) -> Row {
    read(&evidence(&[SUMMARY]), &[proposal]).remove(0)
}

type Days = Result<[Option<Date>; 2], RowProblem>;

fn days(rows: &[Row]) -> Vec<Days> {
    rows.iter()
        .map(|row| match row {
            Ok(row) => Ok([row.transaction_date(), row.posting_date()]),
            Err(problem) => Err(*problem),
        })
        .collect()
}

fn posted(date: Date) -> Days {
    Ok([None, Some(date)])
}

fn date(year: i16, month: i8, day: i8) -> Date {
    Date::new(year, month, day).unwrap()
}

#[test]
fn a_page_with_amounts_is_kept_as_it_is_printed() {
    let text = evidence(&[SUMMARY, PURCHASES, "Contact us for help"]).text;

    let lines = [
        "Trans date  Post date  Description  Amount (CAD)",
        "Nov 16  Nov 17  SYNTHETIC GROCER  $84.75",
    ];
    assert_eq!(
        text.pages,
        [PrintedPage {
            number: 3,
            lines: lines.map(str::to_owned).into(),
        }]
    );
}

#[test]
fn the_date_order_follows_the_period_of_the_statement() {
    let orders = |text| evidence(&[text]).text.date_orders;

    assert_eq!(
        orders(NUMBERED_MONTHS),
        [DateOrder::MonthFirst, DateOrder::DayFirst]
    );
    assert_eq!(
        orders("Statement period: 13/02/2026 to 12/03/2026"),
        [DateOrder::DayFirst]
    );
}

#[test]
fn printed_dates_are_completed_from_the_statement_period() {
    let both = proposed([Some("Nov 16"), Some("Nov 17")], "$84.75", Purchase);
    let transacted = proposed([Some("Dec 1"), None], "$84.75", Purchase);

    let rows = read(
        &evidence(&[SUMMARY]),
        &[both, transacted, posted_on("December 2, 2026")],
    );

    assert_eq!(
        days(&rows),
        [
            Ok([Some(date(2026, 11, 16)), Some(date(2026, 11, 17))]),
            Ok([Some(date(2026, 12, 1)), None]),
            posted(date(2026, 12, 2)),
        ]
    );
    let transaction = rows[0].as_ref().unwrap();
    assert_eq!(transaction.description, "SYNTHETIC GROCER");
    assert_eq!(transaction.bank_id, None);
}

#[test]
fn a_date_that_is_not_a_date_is_refused() {
    for text in ["SYNTHETIC", "Nov 16 Nov 17", "Nov 31", "Jul 1"] {
        assert_eq!(
            read_one(posted_on(text)),
            Err(RowProblem::InvalidPostingDate),
            "{text}"
        );
        let transacted = proposed([Some(text), None], "1.00", Purchase);
        assert_eq!(
            read_one(transacted),
            Err(RowProblem::InvalidTransactionDate),
            "{text}"
        );
    }
    assert_eq!(
        read_one(proposed([None, None], "1.00", Purchase)),
        Err(RowProblem::InvalidTransactionDate)
    );
}

#[test]
fn a_posting_date_cannot_be_before_the_transaction_date() {
    let from_to =
        |transacted, posted| read_one(proposed([Some(transacted), Some(posted)], "1.00", Purchase));

    assert!(from_to("Nov 16", "Nov 16").is_ok());
    assert_eq!(
        from_to("Nov 17", "Nov 16"),
        Err(RowProblem::PostedBeforeTransacted)
    );
}

#[test]
fn the_kind_decides_what_an_amount_means() {
    let read = |amount, kind| {
        read_one(proposed([None, Some("Nov 16")], amount, kind)).map(|row| row.amount.cents())
    };

    for charge in [Purchase, CashAdvance, Interest, Fee, OtherCharge] {
        assert_eq!(read("$84.75", charge), Ok(-84_75));
        assert_eq!(read("$0.00", charge), Ok(0));
        assert_eq!(read("$84", charge), Err(RowProblem::InvalidAmount));
        for amount in ["–$84.75", "$84.75 CR"] {
            assert_eq!(
                read(amount, charge),
                Err(RowProblem::SignContradictsDirection)
            );
        }
    }
    for credit in [Payment, Refund, OtherCredit] {
        for amount in ["$84.75", "–$84.75", "$84.75 CR"] {
            assert_eq!(read(amount, credit), Ok(84_75));
        }
        assert_eq!(read("$84", credit), Err(RowProblem::InvalidAmount));
    }
}

#[test]
fn foreign_details_are_kept_as_printed_or_refused() {
    let read = |details: [Option<&str>; 3]| {
        let [amount, currency, exchange_rate] = details.map(|text| text.map(str::to_owned));
        let foreign = ForeignDetails {
            amount,
            currency,
            exchange_rate,
        };
        let row = read_one(ProposedTransaction {
            foreign,
            ..posted_on("Nov 16")
        });
        let kept = row.map(|row| row.foreign);
        kept.map(|kept| [kept.amount, kept.currency, kept.exchange_rate])
    };
    let kept = |details: [&str; 3]| Ok(details.map(|text| Some(text.to_owned())));

    assert_eq!(
        read([Some("$20.00"), Some("(USD)"), Some("@1.36950")]),
        kept(["20.00", "USD", "1.36950"])
    );
    assert_eq!(
        read([Some("EUR120.00"), Some("EUR120.00"), Some(".73250")]),
        kept(["120.00", "EUR", ".73250"])
    );
    assert_eq!(read([None; 3]), Ok([None, None, None]));
    for wrong in [
        [Some("USD"), Some("USD"), None],
        [Some("20.00"), Some("20.00"), None],
        [None, Some("USD"), Some("exchange")],
    ] {
        assert_eq!(read(wrong), Err(RowProblem::InvalidForeignDetails));
    }
}

#[test]
fn the_currency_of_the_statement_is_never_a_foreign_one() {
    let in_cad = || ProposedTransaction {
        foreign: ForeignDetails {
            amount: Some("20.00".to_owned()),
            currency: Some("CAD".to_owned()),
            exchange_rate: Some("1.0".to_owned()),
        },
        ..posted_on("Nov 16")
    };
    let known = evidence(&[&format!("{SUMMARY}\nDescription|Amount (CAD)")]);
    let unknown = evidence(&[SUMMARY]);

    assert_eq!(
        read(&known, &[in_cad()]),
        [Err(RowProblem::InvalidForeignDetails)]
    );
    assert!(read(&unknown, &[in_cad()]).remove(0).is_ok());
}

#[test]
fn a_date_order_is_chosen_only_when_the_rows_prove_it() {
    let evidence = evidence(&[NUMBERED_MONTHS]);
    let day_first = [posted_on("13/02/2026"), posted_on("02/03/2026")];
    let month_first = [posted_on("02/13/2026"), posted_on("02/03/2026")];
    let either = [posted_on("02/03/2026"), posted_on("03/03/2026")];

    assert_eq!(
        days(&read(&evidence, &day_first)),
        [posted(date(2026, 2, 13)), posted(date(2026, 3, 2)),]
    );
    assert_eq!(
        days(&read(&evidence, &month_first)),
        [posted(date(2026, 2, 13)), posted(date(2026, 2, 3)),]
    );
    assert_eq!(
        days(&read(&evidence, &either)),
        [
            Err(RowProblem::InvalidTransactionDate),
            posted(date(2026, 3, 3)),
        ]
    );
}

#[test]
fn only_a_full_date_is_read_without_a_statement_period() {
    let evidence = evidence(&[]);

    assert_eq!(
        days(&read(
            &evidence,
            &[posted_on("December 2, 2026"), posted_on("Dec 2")]
        )),
        [
            posted(date(2026, 12, 2)),
            Err(RowProblem::InvalidPostingDate),
        ]
    );
}

#[test]
fn no_proposals_make_a_statement_without_rows() {
    assert_eq!(read(&evidence(&[SUMMARY]), &[]), []);
}
