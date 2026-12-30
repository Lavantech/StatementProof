use statementproof_application::{
    AiProblem, PrintedPage, ProposedTransaction, TransactionProposer,
};
use statementproof_model_measurement::{
    Line, MADE_UP_STATEMENTS, MadeUpStatement, Measurement, MeasuringProblem, measure,
};

pub(crate) type Answer = Result<Vec<ProposedTransaction>, AiProblem>;

struct StandIn<'a> {
    statement: &'a MadeUpStatement,
    mistake: &'a dyn Fn(usize, &mut Answer),
}

pub(crate) fn statement(name: &str) -> &'static MadeUpStatement {
    MADE_UP_STATEMENTS
        .iter()
        .find(|statement| statement.name == name)
        .unwrap()
}

pub(crate) fn measure_with(
    statement: &MadeUpStatement,
    mistake: impl Fn(usize, &mut Answer),
) -> Result<Measurement, MeasuringProblem> {
    let model = StandIn {
        statement,
        mistake: &mistake,
    };
    measure(statement, &model)
}

impl TransactionProposer for StandIn<'_> {
    fn propose(&self, page: &PrintedPage) -> Answer {
        let known = (1..).zip(self.statement.pages[page.number - 1]);
        let mut answer = Ok(known
            .filter_map(|(number, line)| right_answer(number, line))
            .collect());
        (self.mistake)(page.number, &mut answer);
        answer
    }
}

fn right_answer(number: usize, line: &Line) -> Option<ProposedTransaction> {
    let Line::Entry(known) = line else {
        return None;
    };
    let date = |position: usize| known.dates.get(position).map(ToString::to_string);
    Some(ProposedTransaction {
        first_line: number,
        last_line: number,
        transaction_date: date(0),
        posting_date: date(1),
        description: known.description.to_owned(),
        amount: known.amount.to_owned(),
        direction: known.direction,
    })
}
