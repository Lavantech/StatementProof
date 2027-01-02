use statementproof_application::{
    Evidence, PrintedDates, PrintedText, ProposedRow, StatementEntry, StatementEvidence,
};
use statementproof_domain::{
    AmountOwed, Currency, Date, EntryDates, ForeignDetails, MaskedAccount, Money, StatementPeriod,
    Transaction, TransactionKind,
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

pub(crate) fn agreeing_statement(entries: &[Entry]) -> (Vec<ProposedRow>, StatementEvidence) {
    let rows = entries.iter().zip(1..).map(|(entry, number)| ProposedRow {
        number,
        outcome: Ok(Transaction {
            kind: if entry.cents < 0 {
                TransactionKind::Purchase
            } else {
                TransactionKind::Payment
            },
            category: None,
            bank_id: entry.id.map(str::to_owned),
            dates: entry.dates,
            description: entry.description.to_owned(),
            amount: Money::from_cents(entry.cents, Currency::Cad),
            foreign: ForeignDetails::default(),
        }),
    });
    let printed = entries.iter().zip(1..).map(|(entry, line)| StatementEntry {
        page: 1,
        line,
        dates: match entry.dates {
            EntryDates::Posted(date) => PrintedDates::Two(date, date),
            EntryDates::Transacted(date) => PrintedDates::One(date),
            EntryDates::Both { transacted, posted } => PrintedDates::Two(transacted, posted),
        },
        printed_cents: -entry.cents,
    });
    let change: i64 = entries.iter().map(|entry| entry.cents).sum();
    let evidence = StatementEvidence {
        account: found(MaskedAccount::from_printed("1234").unwrap()),
        period: found(StatementPeriod::new(march(1), march(31)).unwrap()),
        opening_balance: found(AmountOwed::from_cents(OPENING_BALANCE)),
        closing_balance: found(AmountOwed::from_cents(OPENING_BALANCE - change)),
        balance_date: found(march(31)),
        currency: found(Currency::Cad),
        entries: printed.collect(),
        text: PrintedText::default(),
        is_scanned: false,
    };
    (rows.collect(), evidence)
}

fn found<T>(value: T) -> Evidence<T> {
    Evidence::Found { value, page: 1 }
}
