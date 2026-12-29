use crate::pdf::statement_pdf;

const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub(crate) fn csv_of(month: usize) -> String {
    let (year, number) = (2020 + month / 12, month % 12 + 1);
    format!(
        "Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)\n\
        {year}-{number:02}-03,{year}-{number:02}-04,SYNTHETIC CAFE,4.25,\n\
        {year}-{number:02}-15,{year}-{number:02}-16,SYNTHETIC SHOP,615.50,\n"
    )
}

pub(crate) fn pdf_of(month: usize) -> Vec<u8> {
    let (year, name) = (2020 + month / 12, MONTH_NAMES[month % 12]);
    statement_pdf(&[&format!(
        "\
Statement period: {name} 1, {year} – {name} 28, {year}
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
$80.00|$699.75|$10.00
Trans date|Post date|Description|Amount (CAD)
{name} 3|{name} 4|SYNTHETIC CAFE|$4.25
{name} 15|{name} 16|SYNTHETIC SHOP|$615.50"
    )])
}
