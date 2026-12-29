use statementproof_domain::{StatementPeriod, Transaction};

use crate::StatementEvidence;
use crate::entry_matching::Row;

const DAYS_A_BANK_MAY_TAKE_TO_POST: i64 = 7;

pub(crate) struct Coverage<'a> {
    pub(crate) inside: Vec<Row<'a>>,
    pub(crate) near_the_edge: Vec<Row<'a>>,
    pub(crate) outside: Vec<Row<'a>>,
}

enum Position {
    Inside,
    NearTheEdge,
    Outside,
}

impl<'a> Coverage<'a> {
    pub(crate) fn of(rows: &[Row<'a>], evidence: &StatementEvidence) -> Self {
        let mut coverage = Self {
            inside: Vec::new(),
            near_the_edge: Vec::new(),
            outside: Vec::new(),
        };
        let period = evidence.period.found().copied();
        for row in rows {
            let position =
                period.map_or(Position::Inside, |period| locate(row.transaction, period));
            match position {
                Position::Inside => coverage.inside.push(*row),
                Position::NearTheEdge => coverage.near_the_edge.push(*row),
                Position::Outside => coverage.outside.push(*row),
            }
        }
        coverage
    }

    pub(crate) fn may_be_inside(&self) -> Vec<Row<'a>> {
        [self.inside.as_slice(), self.near_the_edge.as_slice()].concat()
    }
}

fn locate(transaction: &Transaction, period: StatementPeriod) -> Position {
    match (transaction.posting_date(), transaction.transaction_date()) {
        (Some(posted), _) if period.contains(posted) => Position::Inside,
        (Some(_), _) => Position::Outside,
        (None, Some(transacted)) if transacted > period.last() => Position::Outside,
        (None, Some(transacted))
            if transacted < period.first()
                || period.days_left_after(transacted) < DAYS_A_BANK_MAY_TAKE_TO_POST =>
        {
            Position::NearTheEdge
        }
        (None, _) => Position::Inside,
    }
}
