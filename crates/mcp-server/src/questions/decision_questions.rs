use std::collections::BTreeSet;

use statementproof_application::{Confirmation, ReviewCause};

use super::form::{Kind, Question};
use super::open_item::OpenItem;
use super::question_names::{READ_AGAIN, confirmation_question};
use super::wording::confirm;

impl OpenItem<'_> {
    pub(super) fn to_confirm(&self) -> Vec<Question> {
        Confirmation::ALL
            .into_iter()
            .filter(|confirmation| {
                self.causes.contains(&confirmation.resolves())
                    || self.typed.is_yes(&confirmation_question(*confirmation))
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

    pub(super) fn to_read_again(&self) -> Option<Question> {
        let can_be_read_wrong = self.showing.uses_ai && is_about_the_reading(&self.causes);
        can_be_read_wrong.then(|| {
            Question::new(READ_AGAIN, "Let AI read the PDF again", Kind::Yes)
                .with_hint("Another model in the configuration may read it better.")
        })
    }
}

fn is_about_the_reading(causes: &BTreeSet<ReviewCause>) -> bool {
    use ReviewCause::{
        AiRowNotOnPdf, AiRowUnread, BalanceChangeDiffers, DirectionUnproven, PdfEntryNotReadByAi,
        PostingDateMissing,
    };
    causes.iter().any(|cause| {
        matches!(
            cause,
            AiRowNotOnPdf
                | AiRowUnread
                | BalanceChangeDiffers
                | DirectionUnproven
                | PdfEntryNotReadByAi
                | PostingDateMissing
        )
    })
}
