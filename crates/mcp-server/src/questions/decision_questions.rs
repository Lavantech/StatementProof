use std::collections::BTreeSet;

use statementproof_application::{Confirmation, ReviewCause, SourceContent, StatementGroup};

use super::form::{Choice, Kind, Question};
use super::open_item::OpenItem;
use super::question_names::{
    ANSWER_AGAIN, PURCHASES_NEGATIVE, PURCHASES_POSITIVE, READ_AGAIN, SOURCE_SIGN,
    confirmation_question,
};
use super::wording::confirm;

impl OpenItem<'_> {
    pub(super) fn about_the_direction(&self) -> Option<Question> {
        let can_be_chosen = self.typed.has(SOURCE_SIGN)
            || (self.causes.contains(&ReviewCause::DirectionUnproven)
                && self.groups().any(can_be_read_both_ways));
        can_be_chosen.then(|| {
            Question::new(
                SOURCE_SIGN,
                "How the CSV writes a purchase",
                Kind::Choice(vec![
                    Choice::new(PURCHASES_POSITIVE, "A purchase is a positive number"),
                    Choice::new(PURCHASES_NEGATIVE, "A purchase is a negative number"),
                ]),
            )
            .with_hint("Look for a purchase you remember.")
        })
    }

    pub(super) fn to_confirm(&self) -> Vec<Question> {
        let is_direction_chosen = self.about_the_direction().is_some();
        Confirmation::ALL
            .into_iter()
            .filter(|confirmation| {
                let is_asked_otherwise =
                    *confirmation == Confirmation::Direction && is_direction_chosen;
                let is_open = self.causes.contains(&confirmation.resolves())
                    || self.typed.is_yes(&confirmation_question(*confirmation));
                is_open && !is_asked_otherwise
            })
            .map(|confirmation| {
                Question::new(
                    confirmation_question(confirmation),
                    confirm(confirmation),
                    Kind::Yes,
                )
            })
            .collect()
    }

    pub(super) fn to_start_over(&self) -> Vec<Question> {
        let is_read_wrong =
            self.item.assessment.proposed.is_some() && is_about_transactions(&self.causes);
        let read_again = (self.showing.uses_ai && is_read_wrong).then(|| {
            Question::new(READ_AGAIN, "Let AI read the PDF again", Kind::Yes)
                .with_hint("Another model in the configuration may read it better.")
        });
        let answer_again = self.item.has_csv_answers.then(|| {
            Question::new(
                ANSWER_AGAIN,
                "Take my earlier answers about the CSV back",
                Kind::Yes,
            )
            .with_hint("Choose this if one of them was wrong. You can answer again right after.")
        });
        read_again.into_iter().chain(answer_again).collect()
    }
}

fn can_be_read_both_ways(group: &StatementGroup) -> bool {
    group
        .sources
        .iter()
        .any(|source| matches!(source.content, SourceContent::CsvInEitherDirection { .. }))
}

fn is_about_transactions(causes: &BTreeSet<ReviewCause>) -> bool {
    use ReviewCause::{
        AiRowNotOnPdf, AiRowUnread, BalanceChangeDiffers, NoRowInPeriod, PdfEntryNotReadByAi,
        PostingDateMissing,
    };
    causes.iter().any(|cause| {
        matches!(
            cause,
            AiRowNotOnPdf
                | AiRowUnread
                | BalanceChangeDiffers
                | NoRowInPeriod
                | PdfEntryNotReadByAi
                | PostingDateMissing
        )
    })
}
