use statementproof_domain::TransactionKind::{Fee, Interest, Payment, Refund};

use crate::made_up_statement::{MadeUpStatement, entry, foreign_purchase, purchase, text};

const ACCOUNT: &str = "Account number: **** **** **** 4821";
const BALANCES: &str = "Previous balance|New balance|Minimum payment";
const TWO_DATES: &str = "Trans date|Post date|Description|Amount (CAD)";

pub(crate) fn common_cases() -> Vec<MadeUpStatement> {
    vec![
        MadeUpStatement {
            name: "One printed date".to_owned(),
            pages: vec![vec![
                text("Statement period: Mar 1, 2026 – Mar 31, 2026"),
                text(ACCOUNT),
                text(BALANCES),
                text("$410.25|$588.90|$10.00"),
                text("Date|Description|Amount (CAD)"),
                purchase(&["Mar 3"], "CORNER CAFE", "$12.40"),
                purchase(&["Mar 9"], "TOWN GROCER 17", "$86.15"),
                purchase(&["Mar 14"], "HARDWARE STORE", "$42.99"),
                purchase(&["Mar 22"], "BOOKS AND TEA", "$31.50"),
                purchase(&["Mar 28"], "CITY PARKING", "$5.61"),
                text("Total of new purchases||$178.65"),
            ]],
        },
        MadeUpStatement {
            name: "Two printed dates".to_owned(),
            pages: vec![vec![
                text("Statement period: Apr 1, 2026 – Apr 30, 2026"),
                text(ACCOUNT),
                text(BALANCES),
                text("$588.90|$815.00|$10.00"),
                text(TWO_DATES),
                purchase(&["Apr 2", "Apr 3"], "CORNER CAFE", "$9.75"),
                purchase(&["Apr 5", "Apr 7"], "TOWN GROCER 17", "$112.38"),
                purchase(&["Apr 11", "Apr 13"], "CITY TRANSIT", "$3.35"),
                purchase(&["Apr 18", "Apr 20"], "GARDEN CENTRE", "$64.20"),
                entry(Fee, &["Apr 24", "Apr 24"], "ANNUAL FEE", "$29.00"),
                entry(Interest, &["Apr 30", "Apr 30"], "INTEREST CHARGE", "$7.42"),
                text("Total of new activity|||$226.10"),
            ]],
        },
        MadeUpStatement {
            name: "Payments with a sign".to_owned(),
            pages: vec![vec![
                text("Statement period: May 1, 2026 – May 31, 2026"),
                text(ACCOUNT),
                text(BALANCES),
                text("$815.00|$43.02|$10.00"),
                text(TWO_DATES),
                entry(
                    Payment,
                    &["May 2", "May 4"],
                    "PAYMENT THANK YOU",
                    "-$815.00",
                ),
                purchase(&["May 6", "May 7"], "SHOE STORE", "$129.95"),
                purchase(&["May 10", "May 12"], "TOWN GROCER 17", "$58.07"),
                entry(
                    Refund,
                    &["May 15", "May 16"],
                    "SHOE STORE REFUND",
                    "-$129.95",
                ),
                purchase(&["May 19", "May 20"], "CITY TRANSIT", "$3.35"),
                entry(Refund, &["May 27", "May 28"], "GARDEN CENTRE", "$18.40 CR"),
            ]],
        },
        MadeUpStatement {
            name: "Payments without a sign".to_owned(),
            pages: vec![vec![
                text("Statement period: Jun 1, 2026 – Jun 30, 2026"),
                text(ACCOUNT),
                text(BALANCES),
                text("$43.02|$34.84|$10.00"),
                text("Payments and credits"),
                text(TWO_DATES),
                entry(Payment, &["Jun 3", "Jun 4"], "PAYMENT THANK YOU", "$43.02"),
                entry(Refund, &["Jun 12", "Jun 13"], "SHOE STORE", "$75.00"),
                text("Total payments and credits|||$118.02"),
                text("Purchases"),
                text(TWO_DATES),
                purchase(&["Jun 5", "Jun 8"], "SHOE STORE", "$75.00"),
                purchase(&["Jun 9", "Jun 10"], "HARDWARE STORE", "$23.64"),
                purchase(&["Jun 21", "Jun 22"], "CORNER CAFE", "$11.20"),
                text("Total purchases|||$109.84"),
            ]],
        },
        MadeUpStatement {
            name: "Foreign amounts".to_owned(),
            pages: vec![vec![
                text("Statement period: Jul 1, 2026 – Jul 31, 2026"),
                text(ACCOUNT),
                text(BALANCES),
                text("$34.84|$255.37|$10.00"),
                text(TWO_DATES),
                foreign_purchase(
                    &["Jul 4", "Jul 6"],
                    "HARBOUR HOTEL",
                    "$167.38",
                    ("111.26", "EUR", Some("1.50442")),
                ),
                text("||EUR 111.26 at 1.50442"),
                foreign_purchase(
                    &["Jul 5", "Jul 6"],
                    "TRAM TICKETS",
                    "$4.51",
                    ("3.00", "EUR", Some("1.50333")),
                ),
                text("||EUR 3.00 at 1.50333"),
                foreign_purchase(
                    &["Jul 17", "Jul 18"],
                    "SOFTWARE SHOP",
                    "$27.39",
                    ("20.00", "USD", Some("1.36950")),
                ),
                text("||USD 20.00 at 1.36950"),
                foreign_purchase(
                    &["Jul 19", "Jul 20"],
                    "NIGHT MARKET",
                    "$13.15",
                    ("250,000.00", "DONG", None),
                ),
                purchase(&["Jul 23", "Jul 24"], "CORNER CAFE", "$8.10"),
            ]],
        },
        MadeUpStatement {
            name: "Several pages".to_owned(),
            pages: vec![
                vec![
                    text("Statement period: Aug 1, 2026 – Aug 31, 2026"),
                    text(ACCOUNT),
                    text(BALANCES),
                    text("$255.37|$304.36|$10.00"),
                    text(TWO_DATES),
                    purchase(&["Aug 1", "Aug 3"], "CITY TRANSIT", "$6.70"),
                    purchase(&["Aug 4", "Aug 5"], "TOWN GROCER 17", "$94.12"),
                    purchase(&["Aug 8", "Aug 10"], "CORNER CAFE", "$14.25"),
                    purchase(&["Aug 9", "Aug 10"], "BOOKS AND TEA", "$22.80"),
                    text("Subtotal of this page|||$137.87"),
                    text("Page 1 of 3"),
                ],
                vec![
                    text(TWO_DATES),
                    entry(
                        Payment,
                        &["Aug 14", "Aug 14"],
                        "PAYMENT THANK YOU",
                        "-$255.37",
                    ),
                    purchase(&["Aug 15", "Aug 17"], "HARDWARE STORE", "$61.04"),
                    purchase(&["Aug 19", "Aug 20"], "CITY PARKING", "$8.00"),
                    text("Subtotal of this page|||-$186.33"),
                    text("Page 2 of 3"),
                ],
                vec![
                    text(TWO_DATES),
                    purchase(&["Aug 22", "Aug 24"], "GARDEN CENTRE", "$47.95"),
                    purchase(&["Aug 28", "Aug 31"], "HARBOUR HOTEL", "$49.50"),
                    text("Page 3 of 3"),
                ],
            ],
        },
        MadeUpStatement {
            name: "Page without transactions".to_owned(),
            pages: vec![
                vec![
                    text("Statement period: Sep 1, 2026 – Sep 30, 2026"),
                    text(ACCOUNT),
                    text(BALANCES),
                    text("$304.36|$379.26|$10.00"),
                    text(TWO_DATES),
                    purchase(&["Sep 3", "Sep 4"], "SOFTWARE SHOP", "$27.65"),
                    purchase(&["Sep 16", "Sep 17"], "TOWN GROCER 17", "$47.25"),
                ],
                vec![
                    text("Interest rates and fees"),
                    text("Cash advance fee|$5.00"),
                    text("Fee for a missed payment|$35.00"),
                    text("Example: a purchase of $100.00 on Sep 1 costs $1.64 after 30 days"),
                    text("Rewards earned this month|$4.75"),
                    text("Paying only $10.00 each month takes 4 years"),
                ],
            ],
        },
    ]
}
