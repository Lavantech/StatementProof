use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use statementproof_application::{
    DecisionProblem, ExportFormat, ExportScope, RecordedStatement, ReviewItem, StatementReview,
};
use statementproof_domain::Fingerprint;
use statementproof_local_workspace::LocalWorkspace;

use crate::asked_questions::AskedQuestions;
use crate::form_window::Reply;
use crate::questions::{Answers, Form, Problem, Refusal, form_id, item_form, notice, open_causes};
use crate::responses::{Asked, ExportList, Waiting};
use crate::tool_problem::ToolProblem;

const READ_OFTEN_ENOUGH: &str = "The PDF was already read again several times. Another model may \
    read it better.";

type UnreadPages = BTreeMap<Fingerprint, usize>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asking {
    InForms,
    InWords,
    Impossible,
}

pub(crate) struct Export<'a> {
    pub(crate) workspace: &'a LocalWorkspace,
    pub(crate) scope: ExportScope,
    pub(crate) formats: BTreeSet<ExportFormat>,
    pub(crate) asking: Asking,
    pub(crate) asked: &'a AskedQuestions,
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
        export: &Export<'_>,
        replies: Vec<(String, Reply)>,
    ) -> Result<(), ToolProblem> {
        self.refusals.clear();
        let items = export.workspace.review()?.items;
        for (id, reply) in replies {
            let item = items.iter().find(|item| form_id(item) == id);
            match (reply, item) {
                (Reply::Stopped, _) => self.progress.is_stopped = true,
                (Reply::Skipped, Some(_)) => {
                    self.progress.skipped.insert(id);
                }
                (Reply::Answered(answers), Some(item)) => {
                    if let Some(answers) = export.asked.answers_to(&id, answers) {
                        self.apply(export, id, answers, item)?;
                    }
                }
                (Reply::Skipped | Reply::Answered(_), None) => {}
            }
        }
        Ok(())
    }

    fn apply(
        &mut self,
        export: &Export<'_>,
        id: String,
        answers: Answers,
        item: &ReviewItem,
    ) -> Result<(), ToolProblem> {
        let workspace = export.workspace;
        if answers.asks_to_read_again() {
            let answers = answers.without_another_reading().without_long_ones();
            if workspace.allow_another_reading(item.pdf.fingerprint)? {
                export.asked.keep_typed(&id, answers);
            } else {
                self.refuse(id, answers, Problem::Unreadable(READ_OFTEN_ENOUGH));
            }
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
        self.refuse(id, answers.without_long_ones(), problem);
        Ok(())
    }

    fn refuse(&mut self, id: String, answers: Answers, problem: Problem) {
        let problem = Some(problem);
        self.refusals.insert(id, Refusal { answers, problem });
    }

    pub(crate) fn go_on(&mut self, export: Export<'_>) -> Result<Step, ToolProblem> {
        let review = export.workspace.process()?;
        let unread = export.workspace.pages_waiting(&review)?;
        let recorded = export.workspace.statements(&review.recorded())?;
        let is_time_to_ask =
            export.asking == Asking::InForms && !self.progress.is_stopped && unread.is_empty();
        let mut forms = if is_time_to_ask {
            self.forms_to_show(&export, &review)
        } else {
            Vec::new()
        };
        let workspace = export.workspace;
        let is_export_ahead = !forms.is_empty()
            || workspace.has_something_to_export(export.scope, &recorded, &export.formats);
        if is_export_ahead && !workspace.has_outbox()? {
            return Err(ToolProblem::ExportFolderRequired);
        }
        if is_time_to_ask && forms.is_empty() {
            forms.extend(self.notice_to_show(&export, &review, &recorded));
        }
        if !forms.is_empty() {
            export.asked.remember(&forms);
            return Ok(Step::Ask(forms));
        }
        self.finish(export, &review, &recorded, &unread)
    }

    fn forms_to_show(&self, export: &Export<'_>, review: &StatementReview) -> Vec<Form> {
        let is_skipped = |item: &&ReviewItem| self.progress.skipped.contains(&form_id(item));
        review
            .items
            .iter()
            .filter(|item| !is_skipped(item))
            .filter_map(|item| self.form(export, item))
            .collect()
    }

    fn notice_to_show(
        &mut self,
        export: &Export<'_>,
        review: &StatementReview,
        recorded: &[RecordedStatement],
    ) -> Option<Form> {
        if self.progress.is_notice_shown {
            return None;
        }
        self.progress.is_notice_shown = true;
        let has_a_form = |item: &ReviewItem| self.form(export, item).is_some();
        notice(review, recorded, has_a_form)
    }

    fn form(&self, export: &Export<'_>, item: &ReviewItem) -> Option<Form> {
        let id = form_id(item);
        let typed = export.asked.typed_before(&id);
        let before_another_reading = typed.map(|answers| Refusal {
            answers,
            problem: None,
        });
        let refusal = self.refusals.get(&id).or(before_another_reading.as_ref());
        let shows_transactions = export.asking == Asking::InForms;
        item_form(item, refusal, shows_transactions)
    }

    fn finish(
        &self,
        export: Export<'_>,
        review: &StatementReview,
        recorded: &[RecordedStatement],
        unread: &UnreadPages,
    ) -> Result<Step, ToolProblem> {
        let (workspace, scope, formats) = (export.workspace, export.scope, &export.formats);
        let earlier = workspace.earlier_exports(scope, recorded, formats);
        let exports = workspace.export(scope, recorded, formats)?;
        let mut waiting = Vec::new();
        let mut questions = Vec::new();
        for item in &review.items {
            let causes = open_causes(item);
            if causes.is_empty() {
                continue;
            }
            let is_unread = unread.contains_key(&item.pdf.fingerprint);
            let form = self.form(&export, item).filter(|_| !is_unread);
            let asked = match (&form, export.asking) {
                (None, _) => Asked::None,
                (Some(_), _) if !unread.is_empty() => Asked::Later,
                (Some(_), Asking::InForms) => Asked::NotAnswered,
                (Some(form), Asking::InWords) if !form.asks_to_compare_a_scan() => Asked::Open,
                (Some(_), Asking::InWords | Asking::Impossible) => Asked::NotPossible,
            };
            waiting.push(Waiting::new(item, &causes, asked));
            questions.extend(form.filter(|_| asked == Asked::Open));
        }
        export.asked.remember(&questions);
        Ok(Step::Done(ExportList::new(
            &exports,
            earlier,
            waiting,
            unread.values().sum(),
            review,
            recorded,
            questions,
        )))
    }
}
