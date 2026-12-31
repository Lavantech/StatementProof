use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::questions::{Answers, Form};

type AskedByForm = BTreeMap<(String, String), Asked>;

#[derive(Clone, Default)]
pub(crate) struct AskedQuestions(Arc<Mutex<AskedByForm>>);

#[derive(Default)]
struct Asked {
    names: BTreeSet<String>,
    typed: Option<Answers>,
}

impl AskedQuestions {
    pub(crate) fn remember(&self, workspace: &str, forms: &[Form]) {
        let mut asked = self.asked();
        for form in forms {
            let names = form.questions.iter().map(|question| question.name.clone());
            let form = (workspace.to_owned(), form.id.clone());
            asked.entry(form).or_default().names.extend(names);
        }
    }

    pub(crate) fn forget(&self, workspace: &str, form: &str) -> bool {
        let form = (workspace.to_owned(), form.to_owned());
        self.asked().remove(&form).is_some()
    }

    pub(crate) fn answers_to(&self, workspace: &str, form: &str, all: Answers) -> Option<Answers> {
        let asked = self.asked();
        let form = asked.get(&(workspace.to_owned(), form.to_owned()))?;
        Some(all.limited_to(&form.names))
    }

    pub(crate) fn keep_typed(&self, workspace: &str, form: &str, typed: Answers) {
        let form = (workspace.to_owned(), form.to_owned());
        self.asked().entry(form).or_default().typed = Some(typed);
    }

    pub(crate) fn typed_before(&self, workspace: &str, form: &str) -> Option<Answers> {
        let form = (workspace.to_owned(), form.to_owned());
        self.asked().get(&form)?.typed.clone()
    }

    fn asked(&self) -> MutexGuard<'_, AskedByForm> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
