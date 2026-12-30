use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use statementproof_application::{
    DecisionProblem, ExportFormat, ExportScope, ItemResult, ReviewCause, ReviewItem,
    StatementReview,
};
use statementproof_local_processor::{JobState, JobStatus, LocalWorkspace};

use crate::questions::{
    Answers, Form, Problem, Refusal, Showing, form_id, item_form, notice, open_causes,
};
use crate::responses::{Asked, ExportList, Waiting};
use crate::tool_problem::ToolProblem;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asking {
    InForms,
    InWords,
    Impossible,
}

pub(crate) struct Export<'a> {
    pub(crate) name: String,
    pub(crate) workspace: &'a LocalWorkspace,
    pub(crate) scope: ExportScope,
    pub(crate) formats: BTreeSet<ExportFormat>,
    pub(crate) asking: Asking,
    pub(crate) longest_wait: Duration,
}

#[derive(Clone)]
pub(crate) enum Reply {
    Answered(Answers),
    Skipped,
    Stopped,
}

pub(crate) enum Step {
    Ask(Vec<Form>),
    Done(ExportList),
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Progress {
    skipped: BTreeSet<String>,
    is_stopped: bool,
    is_notice_shown: bool,
}

#[derive(Default)]
pub(crate) struct ExportRun {
    pub(crate) progress: Progress,
    refusals: BTreeMap<String, Refusal>,
}

impl ExportRun {
    pub(crate) fn after(state: &str) -> Self {
        Self {
            progress: serde_json::from_str(state).unwrap_or_default(),
            refusals: BTreeMap::new(),
        }
    }

    pub(crate) fn stop_asking(&mut self) {
        self.progress.is_stopped = true;
    }

    pub(crate) fn take(
        &mut self,
        workspace: &LocalWorkspace,
        replies: Vec<(String, Reply)>,
    ) -> Result<(), ToolProblem> {
        self.refusals.clear();
        let items = workspace.review()?.items;
        for (id, reply) in replies {
            let item = items.iter().find(|item| form_id(item) == id);
            match (reply, item) {
                (Reply::Stopped, _) => self.progress.is_stopped = true,
                (Reply::Skipped, Some(_)) => {
                    self.progress.skipped.insert(id);
                }
                (Reply::Answered(answers), Some(item)) => {
                    self.apply(workspace, id, answers, item)?;
                }
                (Reply::Skipped | Reply::Answered(_), None) => {}
            }
        }
        Ok(())
    }

    fn apply(
        &mut self,
        workspace: &LocalWorkspace,
        id: String,
        answers: Answers,
        item: &ReviewItem,
    ) -> Result<(), ToolProblem> {
        let sources = &item.next_decision.sources;
        if answers.asks_to_answer_again() {
            return Ok(workspace.take_back_csv_answers(sources)?);
        }
        if answers.asks_to_read_again() {
            workspace.read_again(sources)?;
            let refusal = Refusal {
                answers: answers.without_another_reading(),
                problem: None,
            };
            self.refusals.insert(id, refusal);
            return Ok(());
        }
        let problem = match answers.read(item) {
            Ok(decision) => match workspace.decide(&decision) {
                Ok(()) | Err(DecisionProblem::Outdated) => return Ok(()),
                Err(DecisionProblem::NothingDecided) => {
                    self.progress.skipped.insert(id);
                    return Ok(());
                }
                Err(DecisionProblem::StillBlocked(blocked)) => Problem::StillBlocked(blocked),
                Err(DecisionProblem::TooManyFiles) => return Err(ToolProblem::TooManyFiles),
                Err(DecisionProblem::Store(problem)) => return Err(problem.into()),
            },
            Err(unreadable) => Problem::Unreadable(unreadable.0),
        };
        let refusal = Refusal {
            answers,
            problem: Some(problem),
        };
        self.refusals.insert(id, refusal);
        Ok(())
    }

    pub(crate) fn start(&mut self, export: Export<'_>) -> Result<Step, ToolProblem> {
        let status = export.workspace.resume_within(export.longest_wait)?;
        if status.state == JobState::Finished {
            return self.go_on(export);
        }
        let review = export.workspace.review()?;
        self.finish(export, &review, Some(&status))
    }

    pub(crate) fn go_on(&mut self, export: Export<'_>) -> Result<Step, ToolProblem> {
        let mut review = export.workspace.review()?;
        let mut forms = self.forms_to_show(&export, &review);
        if forms.is_empty() && review.items.iter().any(is_ready) {
            let status = export.workspace.process_within(export.longest_wait)?;
            review = export.workspace.review()?;
            if status.state != JobState::Finished {
                return self.finish(export, &review, Some(&status));
            }
            forms = self.forms_to_show(&export, &review);
        }
        if forms.is_empty() {
            forms.extend(self.notice_to_show(&export, &review)?);
        }
        if forms.is_empty() {
            return self.finish(export, &review, None);
        }
        Ok(Step::Ask(forms))
    }

    fn forms_to_show(&self, export: &Export<'_>, review: &StatementReview) -> Vec<Form> {
        if export.asking != Asking::InForms || self.progress.is_stopped {
            return Vec::new();
        }
        let is_skipped = |item: &&ReviewItem| self.progress.skipped.contains(&form_id(item));
        review
            .items
            .iter()
            .filter(|item| !is_skipped(item))
            .filter_map(|item| self.form(export, review, item))
            .collect()
    }

    fn notice_to_show(
        &mut self,
        export: &Export<'_>,
        review: &StatementReview,
    ) -> Result<Option<Form>, ToolProblem> {
        let is_done = self.progress.is_stopped || self.progress.is_notice_shown;
        if export.asking != Asking::InForms || is_done {
            return Ok(None);
        }
        self.progress.is_notice_shown = true;
        let recorded = export.workspace.statements()?;
        let has_a_form = |item: &ReviewItem| self.form(export, review, item).is_some();
        Ok(notice(review, &recorded, has_a_form))
    }

    fn form(
        &self,
        export: &Export<'_>,
        review: &StatementReview,
        item: &ReviewItem,
    ) -> Option<Form> {
        let may_belong_to_a_pdf =
            |item: &ReviewItem| open_causes(item).contains(&ReviewCause::CsvPossiblyNotRead);
        let showing = Showing {
            uses_ai: export.workspace.uses_ai(),
            asks_about_the_csv_first: review.items.iter().any(may_belong_to_a_pdf),
            shows_transactions: export.asking == Asking::InForms,
        };
        item_form(item, self.refusals.get(&form_id(item)), showing)
    }

    fn finish(
        &self,
        export: Export<'_>,
        review: &StatementReview,
        unfinished: Option<&JobStatus>,
    ) -> Result<Step, ToolProblem> {
        let is_running = unfinished.is_some_and(|status| status.state == JobState::Running);
        let exports = if is_running {
            Vec::new()
        } else {
            export.workspace.export(export.scope, &export.formats)?
        };
        let mut waiting = Vec::new();
        let mut questions = Vec::new();
        for item in &review.items {
            if open_causes(item).is_empty() {
                continue;
            }
            let form = self.form(&export, review, item);
            let asked = match (&form, export.asking) {
                (None, _) => Asked::None,
                (Some(_), Asking::InForms) => Asked::NotAnswered,
                (Some(_), Asking::InWords) => Asked::Open,
                (Some(_), Asking::Impossible) => Asked::NotPossible,
            };
            waiting.push(Waiting::new(item, asked));
            questions.extend(form.filter(|_| export.asking == Asking::InWords));
        }
        Ok(Step::Done(ExportList::new(
            export.name,
            unfinished,
            &exports,
            waiting,
            &review.left_out,
            &export.workspace.statements()?,
            questions,
        )))
    }
}

fn is_ready(item: &ReviewItem) -> bool {
    match &item.assessment.result {
        ItemResult::New(_) | ItemResult::Corrected(_) => true,
        ItemResult::Unchanged(_) => false,
        ItemResult::NeedsReview(causes) => causes.contains(&ReviewCause::AiReadingUnfinished),
    }
}
