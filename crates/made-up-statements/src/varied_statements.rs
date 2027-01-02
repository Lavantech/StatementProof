use std::mem::take;
use std::ops::RangeInclusive;

use fastrand::Rng;
use statementproof_domain::TransactionKind;
use statementproof_domain::TransactionKind::{
    CashAdvance, Fee, Interest, Payment, Purchase, Refund,
};

use crate::made_up_statement::{Line, MadeUpStatement, entry, foreign_purchase, text};

const MONTHS: [(&str, u32); 12] = [
    ("Jan", 31),
    ("Feb", 28),
    ("Mar", 31),
    ("Apr", 30),
    ("May", 31),
    ("Jun", 30),
    ("Jul", 31),
    ("Aug", 31),
    ("Sep", 30),
    ("Oct", 31),
    ("Nov", 30),
    ("Dec", 31),
];
const ACCOUNTS: RangeInclusive<u32> = 1_000..=4_000;
const LINES_ON_A_PAGE: usize = 40;
const SHOPS: [&str; 16] = [
    "CORNER CAFE",
    "TOWN GROCER 17",
    "HARDWARE STORE",
    "BOOKS AND TEA",
    "CITY PARKING 0042",
    "CITY TRANSIT",
    "GARDEN CENTRE",
    "SHOE STORE #218",
    "HARBOUR HOTEL",
    "SOFTWARE*MONTHLY",
    "PHARMACY ON MAIN ST",
    "SOUP & BREAD BAR",
    "FUEL STOP 9",
    "MUSIC LESSONS",
    "PET SUPPLIES",
    "WINTER TIRES LTD",
];
const CURRENCIES: [&str; 4] = ["EUR", "USD", "GBP", "JPY"];

struct Row {
    day: u32,
    kind: TransactionKind,
    cents: i64,
}

struct Style {
    has_two_dates: bool,
    has_sections: bool,
    writes_credits_with_letters: bool,
}

pub(crate) fn varied_statements() -> impl Iterator<Item = MadeUpStatement> {
    let mut random = Rng::with_seed(0);
    ACCOUNTS.flat_map(move |account| {
        let mut owed = random.i64(5_000..300_000);
        MONTHS.map(|month| {
            let opening = owed;
            let rows = transactions(&mut random, opening, month.1);
            owed = rows
                .iter()
                .fold(opening, |sum, row| sum.saturating_add(row.cents));
            statement(&mut random, account, month, [opening, owed], rows)
        })
    })
}

fn statement(
    random: &mut Rng,
    account: u32,
    (month, last_day): (&str, u32),
    [opening, closing]: [i64; 2],
    rows: Vec<Row>,
) -> MadeUpStatement {
    let style = Style {
        has_two_dates: random.bool(),
        has_sections: random.u8(..4) == 0,
        writes_credits_with_letters: random.bool(),
    };
    let heading = vec![
        text(format!(
            "Statement period: {month} 1, 2026 – {month} {last_day}, 2026"
        )),
        text(format!("Account number: **** **** **** {account}")),
        text("Previous balance|New balance|Minimum payment"),
        text(format!(
            "{}|{}|$10.00",
            with_a_minus(opening),
            with_a_minus(closing)
        )),
    ];
    let mut blocks = vec![heading];
    if style.has_sections {
        let (credits, charges): (Vec<Row>, Vec<Row>) =
            rows.into_iter().partition(|row| row.cents.is_negative());
        for (title, rows) in [("Payments and credits", credits), ("Purchases", charges)] {
            blocks.push(vec![text(title)]);
            blocks.extend(table(&rows, month, &style, random));
        }
    } else {
        blocks.extend(table(&rows, month, &style, random));
    }
    MadeUpStatement {
        name: format!("Card {account}, {month}"),
        pages: pages_of(blocks),
    }
}

fn pages_of(blocks: Vec<Vec<Line>>) -> Vec<Vec<Line>> {
    let mut pages = Vec::new();
    let mut page = Vec::new();
    for block in blocks {
        if page.len().saturating_add(block.len()) > LINES_ON_A_PAGE {
            pages.push(take(&mut page));
        }
        page.extend(block);
    }
    pages.push(page);
    pages
}

fn transactions(random: &mut Rng, opening: i64, last_day: u32) -> Vec<Row> {
    let mut rows: Vec<Row> = (0..random.usize(4..60))
        .map(|_| {
            let kind = match random.u8(..20) {
                0 => Refund,
                1 => Fee,
                2 => CashAdvance,
                _ => Purchase,
            };
            let cents = random.i64(150..40_000);
            Row {
                day: random.u32(1..last_day),
                kind,
                cents: if kind == Refund {
                    cents.saturating_neg()
                } else {
                    cents
                },
            }
        })
        .collect();
    if opening.is_positive() {
        rows.push(Row {
            day: random.u32(1..last_day),
            kind: Payment,
            cents: opening.saturating_neg(),
        });
    }
    rows.push(Row {
        day: last_day.saturating_sub(1),
        kind: Interest,
        cents: random.i64(100..5_000),
    });
    rows.sort_by_key(|row| row.day);
    rows
}

fn table(rows: &[Row], month: &str, style: &Style, random: &mut Rng) -> Vec<Vec<Line>> {
    let heading = if style.has_two_dates {
        "Trans date|Post date|Description|Amount (CAD)"
    } else {
        "Date|Description|Amount (CAD)"
    };
    let rows = rows
        .iter()
        .map(|row| printed_row(row, month, style, random));
    [vec![text(heading)]].into_iter().chain(rows).collect()
}

fn printed_row(row: &Row, month: &str, style: &Style, random: &mut Rng) -> Vec<Line> {
    let transacted = format!("{month} {}", row.day);
    let posted = format!("{month} {}", row.day.saturating_add(1));
    let dates = [transacted.as_str(), posted.as_str()];
    let dates = if style.has_two_dates {
        &dates[..]
    } else {
        &dates[..1]
    };
    let amount = printed_amount(row.cents, style);
    let shop = random.choice(SHOPS).unwrap_or_default();
    let description = match row.kind {
        Payment => "PAYMENT THANK YOU",
        Interest => "INTEREST CHARGE",
        Fee => "ANNUAL FEE",
        CashAdvance => "CASH ADVANCE",
        _ => shop,
    };
    if row.kind != Purchase || random.u8(..10) > 0 {
        return vec![entry(row.kind, dates, description, &amount)];
    }
    let currency = random.choice(CURRENCIES).unwrap_or_default();
    let foreign_cents = random.i64(100..30_000);
    let foreign_amount = plain(foreign_cents);
    let exchange_rate = format!("{}.{:05}", random.u8(..3), random.u32(1..100_000));
    vec![
        foreign_purchase(
            dates,
            description,
            &amount,
            (&foreign_amount, currency, Some(&exchange_rate)),
        ),
        text(format!("||{currency} {foreign_amount} at {exchange_rate}")),
    ]
}

fn printed_amount(cents: i64, style: &Style) -> String {
    let amount = dollars(cents);
    let is_marked = cents.is_negative() && !style.has_sections;
    match (is_marked, style.writes_credits_with_letters) {
        (true, true) => format!("{amount} CR"),
        (true, false) => with_a_minus(cents),
        (false, _) => amount,
    }
}

fn with_a_minus(cents: i64) -> String {
    let sign = if cents.is_negative() { "-" } else { "" };
    format!("{sign}{}", dollars(cents))
}

fn dollars(cents: i64) -> String {
    format!("${}", plain(cents))
}

fn plain(cents: i64) -> String {
    let cents = cents.unsigned_abs();
    let (units, rest) = (cents / 100, cents % 100);
    match (units / 1_000, units % 1_000) {
        (0, units) => format!("{units}.{rest:02}"),
        (thousands, units) => format!("{thousands},{units:03}.{rest:02}"),
    }
}
