use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use statementproof_application::{
    AssessmentRules, Misreading, ProposedTransaction, ReadingProblem, StatementIntake,
    StatementPdf, StatementReview, StoreProblem, UnreadPage, discard_wrong_reading,
    find_misreadings, record_reading, unread_pages, unread_pages_of,
};
use statementproof_domain::Fingerprint;
use statementproof_hidden_pages::HiddenPage;
use statementproof_workspace_store::WorkspaceStore;

use crate::page_to_read::{PageReading, ReadingProgress, next_pages, page_id, pdf_id};
use crate::reading_tries::ReadingTries;

#[derive(Debug, Clone)]
pub(crate) struct AssistantReading {
    store: WorkspaceStore,
    tries: Arc<Mutex<ReadingTries>>,
}

impl AssistantReading {
    pub(crate) fn new(store: WorkspaceStore) -> Self {
        Self {
            store,
            tries: Arc::default(),
        }
    }

    pub(crate) fn go_on(
        &self,
        intake: &StatementIntake,
        rules: &AssessmentRules<'_>,
        readings: Vec<PageReading>,
        unreadable: Vec<String>,
    ) -> Result<ReadingProgress, StoreProblem> {
        let mut tries = self.tries();
        let answered: Vec<&str> = readings
            .iter()
            .map(|reading| reading.page.as_str())
            .chain(unreadable.iter().map(String::as_str))
            .collect();
        let is_answered = |statement: &&StatementPdf| {
            let pdf = pdf_id(statement.fingerprint);
            answered.iter().any(|page| page.starts_with(&pdf))
        };
        let unread = unread_pages(
            intake.statements.iter().filter(is_answered),
            rules,
            &self.store,
        )?;
        let find = |id: &str| unread.iter().find(|page| id_of(page) == id);
        let mut progress = ReadingProgress::default();
        let mut read = BTreeSet::new();
        for reading in readings {
            let Some(page) = find(&reading.page) else {
                progress.unknown_pages.push(reading.page);
                continue;
            };
            let place = (page.pdf, page.page.number);
            let is_last_try = tries.is_the_last_of(place);
            let transactions = with_real_words(page, reading.transactions);
            let misreadings = self.record(page, &transactions, is_last_try)?;
            let is_recorded = misreadings.is_empty()
                || is_last_try && self.record_nearly_right(page, &mut tries)?;
            if is_recorded {
                tries.take_nearly_right(place);
                progress.accepted = progress.accepted.saturating_add(1);
                read.insert(page.pdf);
            } else {
                if misreadings.iter().all(|one| one.mistake.may_remain()) {
                    tries.keep_nearly_right(place, transactions);
                }
                tries.count_wrong_answer(place);
                progress.add_mistakes(page.pdf, misreadings);
            }
        }
        for id in unreadable {
            match find(&id) {
                Some(page) if self.record_nearly_right(page, &mut tries)? => {
                    read.insert(page.pdf);
                }
                Some(page) => tries.give_up((page.pdf, page.page.number)),
                None => progress.unknown_pages.push(id),
            }
        }
        for pdf in read {
            let misreadings = self.correct(pdf, intake, rules, &mut tries)?;
            progress.add_mistakes(pdf, misreadings);
        }
        let mut unread = unread_pages(&intake.statements, rules, &self.store)?;
        unread.retain(|page| !tries.gives_up_on(page.pdf));
        progress.pages = next_pages(&unread);
        let scans_waiting = intake
            .statements
            .iter()
            .filter(|statement| statement.waits_for_its_scan());
        progress.pages_left = unread
            .len()
            .saturating_sub(progress.pages.len())
            .saturating_add(scans_waiting.count());
        Ok(progress)
    }

    pub(crate) fn pages_waiting(
        &self,
        review: &StatementReview,
    ) -> Result<BTreeMap<Fingerprint, usize>, StoreProblem> {
        let tries = self.tries();
        let mut waiting = BTreeMap::new();
        for item in &review.items {
            let pdf = item.pdf.fingerprint;
            if item.pdf.waits_for_its_scan() {
                waiting.insert(pdf, 1);
            }
            let unread = unread_pages_of(&item.pdf, &item.assessment.result, &self.store)?;
            if !unread.is_empty() && !tries.gives_up_on(pdf) {
                waiting.insert(pdf, unread.len());
            }
        }
        Ok(waiting)
    }

    pub(crate) fn allow_another(
        &self,
        pdf: Fingerprint,
        intake: &StatementIntake,
        rules: &AssessmentRules<'_>,
    ) -> Result<bool, StoreProblem> {
        let mut tries = self.tries();
        if !tries.may_read_again(pdf) {
            return Ok(false);
        }
        let is_discarded = discard_wrong_reading(&pdf, intake, rules, &mut self.store.clone())?;
        if is_discarded || tries.gives_up_on(pdf) {
            tries.start_another_reading(pdf);
        }
        Ok(true)
    }

    fn record_nearly_right(
        &self,
        page: &UnreadPage<'_>,
        tries: &mut ReadingTries,
    ) -> Result<bool, StoreProblem> {
        match tries.take_nearly_right((page.pdf, page.page.number)) {
            Some(transactions) => Ok(self.record(page, &transactions, true)?.is_empty()),
            None => Ok(false),
        }
    }

    fn record(
        &self,
        page: &UnreadPage<'_>,
        transactions: &[ProposedTransaction],
        is_last_try: bool,
    ) -> Result<Vec<Misreading>, StoreProblem> {
        match record_reading(page, transactions, is_last_try, &mut self.store.clone()) {
            Ok(()) => Ok(Vec::new()),
            Err(ReadingProblem::Misread(misreadings)) => Ok(misreadings),
            Err(ReadingProblem::Store(problem)) => Err(problem),
        }
    }

    fn correct(
        &self,
        pdf: Fingerprint,
        intake: &StatementIntake,
        rules: &AssessmentRules<'_>,
        tries: &mut ReadingTries,
    ) -> Result<Vec<Misreading>, StoreProblem> {
        let misreadings = find_misreadings(&pdf, intake, rules, &self.store)?;
        if misreadings.is_empty() || !tries.may_correct_itself(pdf) {
            return Ok(Vec::new());
        }
        discard_wrong_reading(&pdf, intake, rules, &mut self.store.clone())?;
        Ok(misreadings)
    }

    fn tries(&self) -> MutexGuard<'_, ReadingTries> {
        self.tries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn with_real_words(
    page: &UnreadPage<'_>,
    read: Vec<ProposedTransaction>,
) -> Vec<ProposedTransaction> {
    let hidden = HiddenPage::of(page.page);
    read.into_iter()
        .map(|transaction| hidden.reveal(transaction))
        .collect()
}

fn id_of(page: &UnreadPage<'_>) -> String {
    page_id(page.pdf, page.page.number)
}
