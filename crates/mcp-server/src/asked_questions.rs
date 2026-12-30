use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::questions::{Answers, Form};

type NamesByForm = BTreeMap<(String, String), BTreeSet<String>>;

#[derive(Clone, Default)]
pub(crate) struct AskedQuestions(Arc<Mutex<NamesByForm>>);

impl AskedQuestions {
    pub(crate) fn remember(&self, workspace: &str, forms: &[Form]) {
        let mut asked = self.names();
        for form in forms {
            let names = form.questions.iter().map(|question| question.name.clone());
            asked
                .entry((workspace.to_owned(), form.id.clone()))
                .or_default()
                .extend(names);
        }
    }

    pub(crate) fn answers_to(&self, workspace: &str, form: &str, all: Answers) -> Option<Answers> {
        let asked = self.names();
        let names = asked.get(&(workspace.to_owned(), form.to_owned()))?;
        Some(all.limited_to(names))
    }

    fn names(&self) -> MutexGuard<'_, NamesByForm> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
