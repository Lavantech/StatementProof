use statementproof_application::{
    Evidence, ParsedRow, ParsedStatement, PrintedDates, PrintedText, StatementEntry,
    StatementEvidence,
};
use statementproof_domain::{
    AmountOwed, Currency, Date, EntryDates, MaskedAccount, Money, SourceSign, StatementPeriod,
    Transaction,
};

const OPENING_BALANCE: i64 = 10_000;

pub(crate) struct Entry {
    pub(crate) id: Option<&'static str>,
    pub(crate) dates: EntryDates,
    pub(crate) description: &'static str,
    pub(crate) cents: i64,
}

pub(crate) fn march(day: i8) -> Date {
    Date::new(2026, 3, day).unwrap()
}

pub(crate) fn agreeing_pair(entries: &[Entry]) -> (ParsedStatement, StatementEvidence) {
    let rows = entries.iter().zip(2..).map(|(entry, line)| {
        let transaction = Transaction::new(
            entry.id.map(str::to_owned),
            entry.dates,
            entry.description.to_owned(),
            None,
            Money::from_cents(entry.cents, Currency::Cad),
            SourceSign::PurchasesNegative,
        );
        ParsedRow {
            line,
            outcome: Ok(transaction.unwrap()),
        }
    });
    let printed = entries.iter().zip(1..).map(|(entry, line)| StatementEntry {
        page: 1,
        line,
        dates: match entry.dates {
            EntryDates::Posted(date) | EntryDates::Transacted(date) => PrintedDates::One(date),
            EntryDates::Both { transacted, posted } => PrintedDates::Two(transacted, posted),
        },
        printed_cents: -entry.cents,
    });
    let change: i64 = entries.iter().map(|entry| entry.cents).sum();
    let statement = ParsedStatement {
        header_line: Some(1),
        unused_columns: Vec::new(),
        rows: rows.collect(),
    };
    let evidence = StatementEvidence {
        account: found(MaskedAccount::from_printed("1234").unwrap()),
        period: found(StatementPeriod::new(march(1), march(31)).unwrap()),
        opening_balance: found(AmountOwed::from_cents(OPENING_BALANCE)),
        closing_balance: found(AmountOwed::from_cents(OPENING_BALANCE - change)),
        balance_date: found(march(31)),
        currency: found(Currency::Cad),
        entries: printed.collect(),
        text: PrintedText::default(),
    };
    (statement, evidence)
}

fn found<T>(value: T) -> Evidence<T> {
    Evidence::Found { value, page: 1 }
}
