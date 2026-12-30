use statementproof_application::{ProposedPages, ProposedTransaction, StatementField};

use crate::{KnownTransaction, Line};

const FIELDS_THAT_CAN_AGREE: usize = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Score {
    pub found: usize,
    pub missed: usize,
    pub added: usize,
    pub wrong_dates: usize,
    pub wrong_amounts: usize,
    pub wrong_directions: usize,
    pub wrong_descriptions: usize,
}

struct Comparison {
    same_dates: bool,
    same_amount: bool,
    same_direction: bool,
    same_description: bool,
}

impl Score {
    #[must_use]
    pub fn is_right(&self) -> bool {
        let only_found = Self {
            found: self.found,
            ..Self::default()
        };
        *self == only_found
    }

    pub(crate) fn of_pages(pages: &[&[Line]], proposed: &ProposedPages) -> Self {
        let mut score = Self::default();
        for (number, lines) in (1..).zip(pages) {
            let known = lines.iter().filter_map(|line| match line {
                Line::Entry(known) => Some(known),
                Line::Text(_) => None,
            });
            let proposed = proposed.get(&number).map_or(&[][..], Vec::as_slice);
            score.add_page(known.collect(), proposed.iter().collect());
        }
        score
    }

    pub(crate) fn of_columns(
        known: impl Iterator<Item = Option<StatementField>>,
        proposed: &[Option<StatementField>],
    ) -> Self {
        let mut score = Self::default();
        let proposed = proposed.iter().copied().chain(std::iter::repeat(None));
        for (known, proposed) in known.zip(proposed) {
            let is_found = known.is_some() && known == proposed;
            count(&mut score.found, is_found);
            count(&mut score.missed, known.is_some() && !is_found);
            count(&mut score.added, proposed.is_some() && !is_found);
        }
        score
    }

    fn add_page(
        &mut self,
        mut known: Vec<&KnownTransaction>,
        mut proposed: Vec<&ProposedTransaction>,
    ) {
        for agreeing in (1..=FIELDS_THAT_CAN_AGREE).rev() {
            known.retain(|known| {
                let partner = proposed.iter().position(|proposed| {
                    Comparison::of(known, proposed).agreeing_fields() == agreeing
                });
                let Some(partner) = partner else {
                    return true;
                };
                self.add_pair(&Comparison::of(known, proposed.remove(partner)));
                false
            });
        }
        self.missed = self.missed.saturating_add(known.len());
        self.added = self.added.saturating_add(proposed.len());
    }

    fn add_pair(&mut self, comparison: &Comparison) {
        count(&mut self.found, true);
        count(&mut self.wrong_dates, !comparison.same_dates);
        count(&mut self.wrong_amounts, !comparison.same_amount);
        count(&mut self.wrong_directions, !comparison.same_direction);
        count(&mut self.wrong_descriptions, !comparison.same_description);
    }
}

impl Comparison {
    fn of(known: &KnownTransaction, proposed: &ProposedTransaction) -> Self {
        Self {
            same_dates: known.dates.iter().eq(dates_of(proposed)),
            same_amount: known.amount == proposed.amount,
            same_direction: known.direction == proposed.direction,
            same_description: proposed.description.contains(known.description),
        }
    }

    fn agreeing_fields(&self) -> usize {
        [self.same_dates, self.same_amount, self.same_description]
            .into_iter()
            .filter(|agrees| *agrees)
            .count()
    }
}

fn dates_of(transaction: &ProposedTransaction) -> impl Iterator<Item = &String> {
    [&transaction.transaction_date, &transaction.posting_date]
        .into_iter()
        .flatten()
}

fn count(counter: &mut usize, is_counted: bool) {
    *counter = counter.saturating_add(is_counted.into());
}
