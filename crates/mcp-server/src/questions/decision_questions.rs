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
        is_about_the_reading(&self.causes).then(|| {
            Question::new(
                READ_AGAIN,
                "Let the assistant read the PDF again",
                Kind::Yes,
            )
            .with_hint("Another model may read it better.")
        })
    }
}

fn is_about_the_reading(causes: &BTreeSet<ReviewCause>) -> bool {
    use ReviewCause::{
        AiRowNotOnPdf, AiRowUnread, BalanceChangeDiffers, DirectionUnproven, PagesNotRead,
        PdfEntryNotReadByAi, PostingDateMissing, ScanNotConfirmed,
    };
    causes.iter().any(|cause| {
        matches!(
            cause,
            AiRowNotOnPdf
                | AiRowUnread
                | BalanceChangeDiffers
                | DirectionUnproven
                | PagesNotRead
                | PdfEntryNotReadByAi
                | PostingDateMissing
                | ScanNotConfirmed
        )
    })
}
