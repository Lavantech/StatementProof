use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::questions::{Answers, Form};

type AskedByForm = BTreeMap<String, Asked>;

#[derive(Clone, Default)]
pub(crate) struct AskedQuestions(Arc<Mutex<AskedByForm>>);

#[derive(Default)]
struct Asked {
    names: BTreeSet<String>,
    typed: Option<Answers>,
}

impl AskedQuestions {
    pub(crate) fn remember(&self, forms: &[Form]) {
        let mut asked = self.asked();
        for form in forms {
            let names = form.questions.iter().map(|question| question.name.clone());
            asked
                .entry(form.id.clone())
                .or_default()
                .names
                .extend(names);
        }
    }

    pub(crate) fn forget(&self, form: &str) -> bool {
        self.asked().remove(form).is_some()
    }

    pub(crate) fn answers_to(&self, form: &str, all: Answers) -> Option<Answers> {
        let asked = self.asked();
        let form = asked.get(form)?;
        Some(all.limited_to(&form.names))
    }

    pub(crate) fn keep_typed(&self, form: &str, typed: Answers) {
        self.asked().entry(form.to_owned()).or_default().typed = Some(typed);
    }

    pub(crate) fn typed_before(&self, form: &str) -> Option<Answers> {
        self.asked().get(form)?.typed.clone()
    }

    fn asked(&self) -> MutexGuard<'_, AskedByForm> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
