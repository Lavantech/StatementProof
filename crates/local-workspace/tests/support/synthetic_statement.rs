use statementproof_made_up_statements::draw_pages;

const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const OPENING_CENTS: usize = 80_00;
const SPENT_CENTS: usize = 619_75;

pub(crate) fn pdf_of(month: usize) -> Vec<u8> {
    draw_pages(&[&text_of(month)])
}

pub(crate) fn text_of(month: usize) -> String {
    let (year, name) = (2020 + month / 12, MONTH_NAMES[month % 12]);
    let opening = printed(OPENING_CENTS + month * SPENT_CENTS);
    let closing = printed(OPENING_CENTS + (month + 1) * SPENT_CENTS);
    format!(
        "\
Statement period: {name} 1, {year} – {name} 28, {year}
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
{opening}|{closing}|$10.00
Trans date|Post date|Description|Amount (CAD)
{name} 3|{name} 4|SYNTHETIC CAFE|$4.25
{name} 15|{name} 16|SYNTHETIC SHOP|$615.50"
    )
}

fn printed(cents: usize) -> String {
    let (thousands, rest) = (cents / 100_000, cents % 100_000);
    let (units, cents) = (rest / 100, rest % 100);
    if thousands == 0 {
        format!("${units}.{cents:02}")
    } else {
        format!("${thousands},{units:03}.{cents:02}")
    }
}
