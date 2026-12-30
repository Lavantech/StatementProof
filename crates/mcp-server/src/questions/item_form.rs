use statementproof_application::{ReviewCause, ReviewItem};

use super::form::{Form, Question};
use super::open_item::{OpenItem, Problem, Refusal, Showing, causes_of, form_id, open_causes};
use super::statement_questions::asks_for_facts;
use super::transactions::evidence_in;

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
        let mut questions = self.about_the_csv();
        let is_csv_alone = evidence_in(&self.item.group).is_none()
            && (!questions.is_empty() || self.causes.contains(&ReviewCause::PdfMissing));
        let waits_for_the_csv = !questions.is_empty() && self.showing.asks_about_the_csv_first;
        if !waits_for_the_csv && (is_csv_alone || asks_for_facts(&self.causes)) {
            questions.extend(self.about_the_statement());
        }
        questions.extend(self.about_the_direction());
        questions.extend(self.to_confirm());
        questions.extend(self.to_start_over());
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
