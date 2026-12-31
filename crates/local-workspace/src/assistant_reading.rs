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
            let misreadings = self.take(page, reading.transactions)?;
            if misreadings.is_empty() {
                progress.accepted = progress.accepted.saturating_add(1);
                read.insert(page.pdf);
            } else {
                tries.count_wrong_answer((page.pdf, page.page.number));
                progress.add_mistakes(page.pdf, misreadings);
            }
        }
        for id in unreadable {
            match find(&id) {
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
        progress.pages_left = unread.len().saturating_sub(progress.pages.len());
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

    fn take(
        &self,
        page: &UnreadPage<'_>,
        read: Vec<ProposedTransaction>,
    ) -> Result<Vec<Misreading>, StoreProblem> {
        let hidden = HiddenPage::of(page.page);
        let proposals: Vec<ProposedTransaction> = read
            .into_iter()
            .map(|transaction| hidden.reveal(transaction))
            .collect();
        match record_reading(page, &proposals, &mut self.store.clone()) {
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

fn id_of(page: &UnreadPage<'_>) -> String {
    page_id(page.pdf, page.page.number)
}
