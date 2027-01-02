use std::fmt::Write;

use proptest::collection::vec;
use proptest::option::of;
use proptest::prelude::{Just, ProptestConfig, Strategy, any, prop_oneof};
use proptest::sample::select;
use proptest::test_runner::RngSeed;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const LAST_DAY: u32 = 28;
const NAMES: [&str; 5] = [
    "SYNTHETIC CAFE",
    "SYNTHETIC HOTEL",
    "SYNTHETIC GROCER 24",
    "SYNTHETIC TRAVEL",
    "SYNTHETIC BOOKS & TEA",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MadeUpStatement {
    pub(crate) month: usize,
    pub(crate) opening: i64,
    pub(crate) rows: Vec<Row>,
    pub(crate) are_rows_numbered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Row {
    pub(crate) made: u32,
    pub(crate) posted: u32,
    pub(crate) name: &'static str,
    pub(crate) spent: i64,
    pub(crate) id: Option<u64>,
}

pub(crate) fn same_statements_every_time() -> ProptestConfig {
    ProptestConfig {
        failure_persistence: None,
        rng_seed: RngSeed::Fixed(2026),
        ..ProptestConfig::with_cases(32)
    }
}

pub(crate) fn statement(month: usize) -> impl Strategy<Value = MadeUpStatement> {
    let (has_ids, are_rows_numbered) = (any::<bool>(), any::<bool>());
    (
        0..500_000_i64,
        vec(row(), 1..12),
        has_ids,
        are_rows_numbered,
    )
        .prop_map(move |(opening, mut rows, has_ids, are_rows_numbered)| {
            rows.sort_by_key(|row| row.posted);
            for row in &mut rows {
                row.id = row.id.filter(|_| has_ids);
            }
            MadeUpStatement {
                month,
                opening,
                rows,
                are_rows_numbered,
            }
        })
}

fn row() -> impl Strategy<Value = Row> {
    let spent = prop_oneof![
        4 => 1..300_000_i64,
        2 => Just(425),
        1 => -300_000..0_i64,
    ];
    let id = of(100_000..100_000_000_000_u64);
    (1..=LAST_DAY, 0..4_u32, select(&NAMES[..]), spent, id).prop_map(
        |(made, wait, name, spent, id)| Row {
            made,
            posted: (made + wait).min(LAST_DAY),
            name,
            spent,
            id,
        },
    )
}

impl Row {
    fn printed_id(&self) -> String {
        self.id.map_or_else(String::new, |id| id.to_string())
    }
}

impl MadeUpStatement {
    pub(crate) fn closing(&self) -> i64 {
        self.opening + self.rows.iter().map(|row| row.spent).sum::<i64>()
    }

    pub(crate) fn pdf(&self) -> String {
        let month = MONTHS[self.month % 12];
        let has_ids = self.rows.iter().any(|row| row.id.is_some());
        let in_id_column = |text: &str| {
            if has_ids {
                format!("{text}|")
            } else {
                String::new()
            }
        };
        let mut pdf = format!(
            "Statement period: {month} 1, 2026 – {month} {LAST_DAY}, 2026\n\
            Account number: **** **** **** 1234\n\
            Previous balance|New balance|Minimum payment\n\
            {}|{}|$10.00\n\
            {}Trans date|Post date|{}Description|Amount (CAD)\n",
            printed(self.opening),
            printed(self.closing()),
            if self.are_rows_numbered { "No.|" } else { "" },
            in_id_column("Reference no."),
        );
        for (number, row) in (1..).zip(&self.rows) {
            if self.are_rows_numbered {
                write!(pdf, "{number:03}|").unwrap();
            }
            let (made, posted, name) = (row.made, row.posted, row.name);
            let amount = printed(row.spent);
            let id = in_id_column(&row.printed_id());
            writeln!(pdf, "{month} {made}|{month} {posted}|{id}{name}|{amount}").unwrap();
        }
        pdf
    }

    pub(crate) fn pdf_without_signs(&self) -> String {
        let pdf = self.pdf();
        let (facts, rows) = pdf.split_once("Trans date").unwrap();
        format!("{facts}Trans date{}", rows.replace("|-$", "|$"))
    }

    pub(crate) fn expected(&self) -> Vec<Exported> {
        let mut expected: Vec<Exported> = self
            .rows
            .iter()
            .map(|row| Exported {
                id: row.printed_id(),
                posted: format!("2026{:02}{:02}", self.month + 1, row.posted),
                amount: units(-row.spent),
                name: row.name.to_owned(),
            })
            .collect();
        expected.sort();
        expected
    }

    pub(crate) fn printed_day(&self, day: u32) -> String {
        format!("{} {day}", MONTHS[self.month % 12])
    }
}

fn units(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let cents = cents.abs();
    format!("{sign}{}.{:02}", cents / 100, cents % 100)
}

pub(crate) fn printed(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let (units, rest) = (cents.abs() / 100, cents.abs() % 100);
    if units < 1_000 {
        format!("{sign}${units}.{rest:02}")
    } else {
        format!("{sign}${},{:03}.{rest:02}", units / 1_000, units % 1_000)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Exported {
    pub(crate) id: String,
    pub(crate) posted: String,
    pub(crate) amount: String,
    pub(crate) name: String,
}

pub(crate) fn exported_in(files: &[String]) -> Vec<Exported> {
    let mut found: Vec<Exported> = files
        .iter()
        .flat_map(|file| file.split("<STMTTRN>").skip(1))
        .map(|transaction| {
            let value = |name: &str| {
                let (_, rest) = transaction
                    .split_once(&format!("<{name}>"))
                    .unwrap_or_default();
                rest.split('<').next().unwrap().trim().to_owned()
            };
            Exported {
                id: value("FITID"),
                posted: value("DTPOSTED").chars().take(8).collect(),
                amount: value("TRNAMT"),
                name: value("NAME").replace("&amp;", "&"),
            }
        })
        .collect();
    found.sort();
    found
}
