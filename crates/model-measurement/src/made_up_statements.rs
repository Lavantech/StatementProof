use statementproof_application::StatementField::{
    Amount, Credit, Currency, Debit, Description, PostingDate, TransactionDate,
};

use crate::made_up_statement::Contents::{Csv, Pdf};
use crate::made_up_statement::Line::Text;
use crate::made_up_statement::{Line, MadeUpStatement, charge, credit};

const ACCOUNT: Line = Text("Account number: **** **** **** 4821");
const BALANCES: Line = Text("Previous balance|New balance|Minimum payment");
const TWO_DATES: Line = Text("Trans date|Post date|Description|Amount (CAD)");

pub const MADE_UP_STATEMENTS: &[MadeUpStatement] = &[
    MadeUpStatement {
        name: "One printed date",
        contents: Pdf(&[&[
            Text("Statement period: Mar 1, 2026 – Mar 31, 2026"),
            ACCOUNT,
            BALANCES,
            Text("$410.25|$588.90|$10.00"),
            Text("Date|Description|Amount (CAD)"),
            charge(&["Mar 3"], "CORNER CAFE", "$12.40"),
            charge(&["Mar 9"], "TOWN GROCER 17", "$86.15"),
            charge(&["Mar 14"], "HARDWARE STORE", "$42.99"),
            charge(&["Mar 22"], "BOOKS AND TEA", "$31.50"),
            charge(&["Mar 28"], "CITY PARKING", "$5.61"),
            Text("Total of new purchases||$178.65"),
        ]]),
    },
    MadeUpStatement {
        name: "Two printed dates",
        contents: Pdf(&[&[
            Text("Statement period: Apr 1, 2026 – Apr 30, 2026"),
            ACCOUNT,
            BALANCES,
            Text("$588.90|$815.00|$10.00"),
            TWO_DATES,
            charge(&["Apr 2", "Apr 3"], "CORNER CAFE", "$9.75"),
            charge(&["Apr 5", "Apr 7"], "TOWN GROCER 17", "$112.38"),
            charge(&["Apr 11", "Apr 13"], "CITY TRANSIT", "$3.35"),
            charge(&["Apr 18", "Apr 20"], "GARDEN CENTRE", "$64.20"),
            charge(&["Apr 24", "Apr 24"], "ANNUAL FEE", "$29.00"),
            charge(&["Apr 30", "Apr 30"], "INTEREST CHARGE", "$7.42"),
            Text("Total of new activity|||$226.10"),
        ]]),
    },
    MadeUpStatement {
        name: "Payments with a sign",
        contents: Pdf(&[&[
            Text("Statement period: May 1, 2026 – May 31, 2026"),
            ACCOUNT,
            BALANCES,
            Text("$815.00|$43.02|$10.00"),
            TWO_DATES,
            credit(&["May 2", "May 4"], "PAYMENT THANK YOU", "-$815.00"),
            charge(&["May 6", "May 7"], "SHOE STORE", "$129.95"),
            charge(&["May 10", "May 12"], "TOWN GROCER 17", "$58.07"),
            credit(&["May 15", "May 16"], "SHOE STORE REFUND", "-$129.95"),
            charge(&["May 19", "May 20"], "CITY TRANSIT", "$3.35"),
            credit(&["May 27", "May 28"], "GARDEN CENTRE", "$18.40 CR"),
        ]]),
    },
    MadeUpStatement {
        name: "Payments without a sign",
        contents: Pdf(&[&[
            Text("Statement period: Jun 1, 2026 – Jun 30, 2026"),
            ACCOUNT,
            BALANCES,
            Text("$43.02|$34.84|$10.00"),
            Text("Payments and credits"),
            TWO_DATES,
            credit(&["Jun 3", "Jun 4"], "PAYMENT THANK YOU", "$43.02"),
            credit(&["Jun 12", "Jun 13"], "SHOE STORE", "$75.00"),
            Text("Total payments and credits|||$118.02"),
            Text("Purchases"),
            TWO_DATES,
            charge(&["Jun 5", "Jun 8"], "SHOE STORE", "$75.00"),
            charge(&["Jun 9", "Jun 10"], "HARDWARE STORE", "$23.64"),
            charge(&["Jun 21", "Jun 22"], "CORNER CAFE", "$11.20"),
            Text("Total purchases|||$109.84"),
        ]]),
    },
    MadeUpStatement {
        name: "Foreign amounts",
        contents: Pdf(&[&[
            Text("Statement period: Jul 1, 2026 – Jul 31, 2026"),
            ACCOUNT,
            BALANCES,
            Text("$34.84|$255.37|$10.00"),
            TWO_DATES,
            charge(&["Jul 4", "Jul 6"], "HARBOUR HOTEL", "$180.53"),
            Text("||EUR 120.00 at 1.50442"),
            charge(&["Jul 5", "Jul 6"], "TRAM TICKETS", "$4.51"),
            Text("||EUR 3.00 at 1.50333"),
            charge(&["Jul 17", "Jul 18"], "SOFTWARE SHOP", "$27.39"),
            Text("||USD 20.00 at 1.36950"),
            charge(&["Jul 23", "Jul 24"], "CORNER CAFE", "$8.10"),
        ]]),
    },
    MadeUpStatement {
        name: "Several pages",
        contents: Pdf(&[
            &[
                Text("Statement period: Aug 1, 2026 – Aug 31, 2026"),
                ACCOUNT,
                BALANCES,
                Text("$255.37|$304.36|$10.00"),
                TWO_DATES,
                charge(&["Aug 1", "Aug 3"], "CITY TRANSIT", "$6.70"),
                charge(&["Aug 4", "Aug 5"], "TOWN GROCER 17", "$94.12"),
                charge(&["Aug 8", "Aug 10"], "CORNER CAFE", "$14.25"),
                charge(&["Aug 9", "Aug 10"], "BOOKS AND TEA", "$22.80"),
                Text("Subtotal of this page|||$137.87"),
                Text("Page 1 of 3"),
            ],
            &[
                TWO_DATES,
                credit(&["Aug 14", "Aug 14"], "PAYMENT THANK YOU", "-$255.37"),
                charge(&["Aug 15", "Aug 17"], "HARDWARE STORE", "$61.04"),
                charge(&["Aug 19", "Aug 20"], "CITY PARKING", "$8.00"),
                Text("Subtotal of this page|||-$186.33"),
                Text("Page 2 of 3"),
            ],
            &[
                TWO_DATES,
                charge(&["Aug 22", "Aug 24"], "GARDEN CENTRE", "$47.95"),
                charge(&["Aug 28", "Aug 31"], "HARBOUR HOTEL", "$49.50"),
                Text("Page 3 of 3"),
            ],
        ]),
    },
    MadeUpStatement {
        name: "Page without transactions",
        contents: Pdf(&[
            &[
                Text("Statement period: Sep 1, 2026 – Sep 30, 2026"),
                ACCOUNT,
                BALANCES,
                Text("$304.36|$379.26|$10.00"),
                TWO_DATES,
                charge(&["Sep 3", "Sep 4"], "SOFTWARE SHOP", "$27.65"),
                charge(&["Sep 16", "Sep 17"], "TOWN GROCER 17", "$47.25"),
            ],
            &[
                Text("Interest rates and fees"),
                Text("Cash advance fee|$5.00"),
                Text("Fee for a missed payment|$35.00"),
                Text("Example: a purchase of $100.00 on Sep 1 costs $1.64 after 30 days"),
                Text("Rewards earned this month|$4.75"),
                Text("Paying only $10.00 each month takes 4 years"),
            ],
        ]),
    },
    MadeUpStatement {
        name: "Dutch column names",
        contents: Csv {
            columns: &[
                ("Transactiedatum", Some(TransactionDate)),
                ("Boekdatum", Some(PostingDate)),
                ("Omschrijving", Some(Description)),
                ("Af", Some(Debit)),
                ("Bij", Some(Credit)),
                ("Saldo", None),
            ],
            rows: "2026-10-02,2026-10-03,CORNER CAFE,11.10,,390.36\n\
                2026-10-09,2026-10-09,PAYMENT THANK YOU,,379.26,11.10\n",
        },
    },
    MadeUpStatement {
        name: "German column names",
        contents: Csv {
            columns: &[
                ("Kartennummer", None),
                ("Belegdatum", Some(TransactionDate)),
                ("Buchungsdatum", Some(PostingDate)),
                ("Verwendungszweck", Some(Description)),
                ("Betrag", Some(Amount)),
                ("Währung", Some(Currency)),
            ],
            rows: "**** 4821,2026-11-04,2026-11-05,CORNER CAFE,9.80,CAD\n\
                **** 4821,2026-11-12,2026-11-13,PAYMENT THANK YOU,-11.10,CAD\n",
        },
    },
];
