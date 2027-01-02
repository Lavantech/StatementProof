use std::collections::{BTreeMap, BTreeSet};

use statementproof_application::ProposedTransaction;
use statementproof_domain::Fingerprint;

const MOST_TRIES_OF_A_PAGE: usize = 3;
const MOST_OTHER_READINGS: usize = 3;

type PageOfPdf = (Fingerprint, usize);

#[derive(Debug, Default)]
pub(crate) struct ReadingTries {
    of_pages: BTreeMap<PageOfPdf, usize>,
    nearly_right: BTreeMap<PageOfPdf, Vec<ProposedTransaction>>,
    corrected: BTreeSet<Fingerprint>,
    other_readings: BTreeMap<Fingerprint, usize>,
}

impl ReadingTries {
    pub(crate) fn count_wrong_answer(&mut self, page: PageOfPdf) {
        let tries = self.of_pages.entry(page).or_default();
        *tries = tries.saturating_add(1);
    }

    pub(crate) fn is_the_last_of(&self, page: PageOfPdf) -> bool {
        let wrong = self.of_pages.get(&page).copied().unwrap_or_default();
        wrong.saturating_add(1) >= MOST_TRIES_OF_A_PAGE
    }

    pub(crate) fn keep_nearly_right(&mut self, page: PageOfPdf, read: Vec<ProposedTransaction>) {
        self.nearly_right.insert(page, read);
    }

    pub(crate) fn take_nearly_right(
        &mut self,
        page: PageOfPdf,
    ) -> Option<Vec<ProposedTransaction>> {
        self.nearly_right.remove(&page)
    }

    pub(crate) fn give_up(&mut self, page: PageOfPdf) {
        self.of_pages.insert(page, MOST_TRIES_OF_A_PAGE);
    }

    pub(crate) fn gives_up_on(&self, pdf: Fingerprint) -> bool {
        self.of_pages
            .iter()
            .any(|((other, _), tries)| *other == pdf && *tries >= MOST_TRIES_OF_A_PAGE)
    }

    pub(crate) fn may_correct_itself(&mut self, pdf: Fingerprint) -> bool {
        self.corrected.insert(pdf)
    }

    pub(crate) fn may_read_again(&self, pdf: Fingerprint) -> bool {
        self.other_readings
            .get(&pdf)
            .is_none_or(|readings| *readings < MOST_OTHER_READINGS)
    }

    pub(crate) fn start_another_reading(&mut self, pdf: Fingerprint) {
        let readings = self.other_readings.entry(pdf).or_default();
        *readings = readings.saturating_add(1);
        self.of_pages.retain(|(other, _), _| *other != pdf);
        self.corrected.remove(&pdf);
    }
}
