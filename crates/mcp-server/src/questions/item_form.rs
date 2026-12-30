use statementproof_application::{ReviewCause, ReviewItem};

use super::form::{Form, Question};
use super::open_item::{OpenItem, Problem, Refusal, Showing, causes_of, form_id, open_causes};
use super::statement_questions::asks_for_facts;

pub(crate) fn item_form(
    item: &ReviewItem,
    refusal: Option<&Refusal>,
    showing: Showing,
) -> Option<Form> {
    let mut causes = open_causes(item);
    if causes.is_empty() || causes.contains(&ReviewCause::AiReadingUnfinished) {
        return None;
    }
    let problem = refusal.and_then(|refusal| refusal.problem.as_ref());
    if let Some(Problem::StillBlocked(blocked)) = problem {
        causes.extend(causes_of(&blocked.assessment.result));
    }
    let open = OpenItem {
        item,
        typed: refusal
            .map(|refusal| refusal.answers.clone())
            .unwrap_or_default(),
        problem,
        causes,
        showing,
    };
    let questions: Vec<Question> = open
        .questions()
        .into_iter()
        .map(|question| open.suggest_what_was_typed(question))
        .collect();
    (!questions.is_empty()).then(|| Form {
        id: form_id(item),
        message: open.message(),
        questions,
    })
}

impl OpenItem<'_> {
    fn questions(&self) -> Vec<Question> {
        let mut questions = if asks_for_facts(&self.causes) {
            self.about_the_statement()
        } else {
            Vec::new()
        };
        questions.extend(self.to_confirm());
        questions.extend(self.to_read_again());
        questions
    }

    fn suggest_what_was_typed(&self, question: Question) -> Question {
        if !self.typed.has(&question.name) {
            return question;
        }
        Question {
            suggested: self.typed.get(&question.name).to_owned(),
            ..question
        }
    }
}
