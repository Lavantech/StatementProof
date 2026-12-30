use std::fmt::Write;

use proptest::collection::vec;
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
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Row {
    pub(crate) id: String,
    pub(crate) made: u32,
    pub(crate) posted: u32,
    pub(crate) name: &'static str,
    pub(crate) spent: i64,
}

pub(crate) fn same_statements_every_time() -> ProptestConfig {
    ProptestConfig {
        failure_persistence: None,
        rng_seed: RngSeed::Fixed(2026),
        ..ProptestConfig::with_cases(32)
    }
}

pub(crate) fn statement(month: usize) -> impl Strategy<Value = MadeUpStatement> {
    (0..500_000_i64, vec(row(), 1..12), any::<bool>()).prop_map(
        move |(opening, mut rows, has_ids)| {
            rows.sort_by_key(|row| row.posted);
            for (number, row) in rows.iter_mut().enumerate() {
                if has_ids {
                    row.id = format!("{month}-{number}");
                }
            }
            MadeUpStatement {
                month,
                opening,
                rows,
            }
        },
    )
}

fn row() -> impl Strategy<Value = Row> {
    let spent = prop_oneof![
        4 => 1..300_000_i64,
        2 => Just(425),
        1 => -300_000..0_i64,
    ];
    (1..=LAST_DAY, 0..4_u32, select(&NAMES[..]), spent).prop_map(|(made, wait, name, spent)| Row {
        id: String::new(),
        made,
        posted: (made + wait).min(LAST_DAY),
        name,
        spent,
    })
}

impl MadeUpStatement {
    pub(crate) fn closing(&self) -> i64 {
        self.opening + self.rows.iter().map(|row| row.spent).sum::<i64>()
    }

    pub(crate) fn csv(&self) -> String {
        csv_of([self])
    }

    pub(crate) fn french_csv(&self, space: char) -> String {
        let csv = self.csv();
        let rows = csv.lines().skip(1).map(|line| {
            let mut cells: Vec<String> = line.split(',').map(str::to_owned).collect();
            for amount in &mut cells[4..] {
                *amount = french(amount, space);
            }
            cells.join(";") + "\n"
        });
        let names = "Numéro de transaction;Date de la transaction;Date d'inscription;Libellé;Débit (CAD);Crédit (CAD)\n";
        [names.to_owned()].into_iter().chain(rows).collect()
    }

    pub(crate) fn pdf(&self) -> String {
        let month = MONTHS[self.month % 12];
        let mut pdf = format!(
            "Statement period: {month} 1, 2026 – {month} {LAST_DAY}, 2026\n\
            Account number: **** **** **** 1234\n\
            Previous balance|New balance|Minimum payment\n\
            {}|{}|$10.00\n\
            Trans date|Post date|Description|Amount (CAD)\n",
            printed(self.opening),
            printed(self.closing())
        );
        for row in &self.rows {
            let (made, posted, name) = (row.made, row.posted, row.name);
            let amount = printed(row.spent);
            writeln!(pdf, "{month} {made}|{month} {posted}|{name}|{amount}").unwrap();
        }
        pdf
    }

    pub(crate) fn expected(&self) -> Vec<Exported> {
        let mut expected: Vec<Exported> = self
            .rows
            .iter()
            .map(|row| Exported {
                id: row.id.clone(),
                posted: self.day(row.posted, ""),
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

    fn day(&self, day: u32, separator: &str) -> String {
        format!("2026{separator}{:02}{separator}{day:02}", self.month + 1)
    }
}

pub(crate) fn csv_of<'a>(statements: impl IntoIterator<Item = &'a MadeUpStatement>) -> String {
    let mut csv =
        "Transaction ID,Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)\n"
            .to_owned();
    for statement in statements {
        for row in &statement.rows {
            let amount = units(row.spent.abs());
            let (debit, credit) = if row.spent < 0 {
                ("", amount.as_str())
            } else {
                (amount.as_str(), "")
            };
            let (made, posted) = (statement.day(row.made, "-"), statement.day(row.posted, "-"));
            let (id, name) = (&row.id, row.name);
            writeln!(csv, "{id},{made},{posted},{name},{debit},{credit}").unwrap();
        }
    }
    csv
}

fn units(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let cents = cents.abs();
    format!("{sign}{}.{:02}", cents / 100, cents % 100)
}

fn french(amount: &str, space: char) -> String {
    let amount = amount.replace('.', ",");
    match amount.len().checked_sub("234,56".len()) {
        Some(thousands @ 1..) => {
            format!("{}{space}{}", &amount[..thousands], &amount[thousands..])
        }
        _ => amount,
    }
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
