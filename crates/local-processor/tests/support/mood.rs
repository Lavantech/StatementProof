use statementproof_application::ProposedTransaction;

use crate::printed_rows::read_rows;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mood {
    Careful,
    LeavesOneOut,
    Invents,
}

impl Mood {
    pub(crate) fn read(self, lines: &[String]) -> Vec<ProposedTransaction> {
        let mut rows = read_rows(lines);
        match self {
            Self::Careful => {}
            Self::LeavesOneOut => drop(rows.pop()),
            Self::Invents => "$9,999.99".clone_into(&mut rows[0].amount),
        }
        rows
    }
}
