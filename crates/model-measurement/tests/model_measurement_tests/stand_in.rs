use statementproof_application::{
    AiProblem, AiReaders, ColumnMatch, ColumnMatcher, PrintedPage, ProposedTransaction,
    TransactionProposer,
};
use statementproof_model_measurement::{
    Contents, Line, MADE_UP_STATEMENTS, MadeUpStatement, Measurement, MeasuringProblem, measure,
};

pub(crate) struct StandIn<'a> {
    pub(crate) statement: &'a MadeUpStatement,
    pub(crate) mistake: &'a (dyn Fn(&mut Answer) + 'a),
}

pub(crate) enum Answer {
    Page(usize, Vec<ProposedTransaction>),
    Columns(ColumnMatch),
    Nothing(AiProblem),
}

pub(crate) fn statement(name: &str) -> &'static MadeUpStatement {
    MADE_UP_STATEMENTS
        .iter()
        .find(|statement| statement.name == name)
        .unwrap()
}

pub(crate) fn measure_with(
    statement: &MadeUpStatement,
    mistake: impl Fn(&mut Answer),
) -> Result<Measurement, MeasuringProblem> {
    let model = StandIn {
        statement,
        mistake: &mistake,
    };
    let readers = AiReaders {
        pages: &model,
        columns: &model,
    };
    measure(statement, readers)
}

impl TransactionProposer for StandIn<'_> {
    fn propose(&self, page: &PrintedPage) -> Result<Vec<ProposedTransaction>, AiProblem> {
        let Contents::Pdf(pages) = self.statement.contents else {
            panic!("a CSV is never sent to a model");
        };
        let known = (1..).zip(pages[page.number - 1]);
        let answer = known.filter_map(|(number, line)| right_answer(number, line));
        let mut answer = Answer::Page(page.number, answer.collect());
        (self.mistake)(&mut answer);
        match answer {
            Answer::Page(_, transactions) => Ok(transactions),
            Answer::Nothing(problem) => Err(problem),
            Answer::Columns(_) => unreachable!(),
        }
    }
}

impl ColumnMatcher for StandIn<'_> {
    fn match_columns(&self, names: &[String]) -> Result<ColumnMatch, AiProblem> {
        let Contents::Csv { columns, .. } = self.statement.contents else {
            panic!("a PDF has no column names");
        };
        assert!(columns.iter().map(|(name, _)| *name).eq(names));
        let mut answer = Answer::Columns(columns.iter().map(|(_, field)| *field).collect());
        (self.mistake)(&mut answer);
        match answer {
            Answer::Columns(columns) => Ok(columns),
            Answer::Nothing(problem) => Err(problem),
            Answer::Page(..) => unreachable!(),
        }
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
