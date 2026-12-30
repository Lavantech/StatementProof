use statementproof_application::{
    Evidence, ParsedRow, ParsedStatement, PrintedDates, PrintedText, StatementEntry,
    StatementEvidence,
};
use statementproof_domain::{
    Currency, Date, EntryDates, Money, SourceSign, StatementPeriod, Transaction,
};

pub(crate) type Purchase = (i8, i64);

pub(crate) fn march(day: i8) -> Date {
    Date::new(2026, 3, day).unwrap()
}

pub(crate) fn csv_with(purchases: &[Purchase]) -> ParsedStatement {
    csv_writing(purchases, SourceSign::PurchasesPositive)
}

pub(crate) fn csv_writing(purchases: &[Purchase], sign: SourceSign) -> ParsedStatement {
    let rows = purchases.iter().zip(2..).map(|((day, cents), line)| {
        let transaction = Transaction::new(
            None,
            EntryDates::Posted(march(*day)),
            "SYNTHETIC".to_owned(),
            None,
            Money::from_cents(*cents, Currency::Cad),
            sign,
        );
        ParsedRow {
            line,
            outcome: Ok(transaction.unwrap()),
        }
    });
    ParsedStatement {
        header_line: Some(1),
        unused_columns: Vec::new(),
        rows: rows.collect(),
    }
}

pub(crate) fn pdf_with(purchases: &[Purchase]) -> StatementEvidence {
    pdf_between(1, 31, purchases)
}

pub(crate) fn pdf_between(first: i8, last: i8, purchases: &[Purchase]) -> StatementEvidence {
    let entries = purchases
        .iter()
        .zip(1..)
        .map(|((day, cents), line)| StatementEntry {
            page: 1,
            line,
            dates: PrintedDates::One(march(*day)),
            printed_cents: *cents,
        });
    StatementEvidence {
        account: Evidence::NotFound,
        period: Evidence::Found {
            value: StatementPeriod::new(march(first), march(last)).unwrap(),
            page: 1,
        },
        opening_balance: Evidence::NotFound,
        closing_balance: Evidence::NotFound,
        balance_date: Evidence::NotFound,
        currency: Evidence::NotFound,
        entries: entries.collect(),
        text: PrintedText::default(),
    }
}
