use std::collections::BTreeMap;

use statementproof_domain::Category;

use crate::{StatementRevision, StoreProblem};

pub trait CategoryStore {
    fn categories(
        &self,
        statement: &StatementRevision,
    ) -> Result<BTreeMap<usize, Category>, StoreProblem>;

    fn set_categories(
        &mut self,
        statement: &StatementRevision,
        categories: &BTreeMap<usize, Option<Category>>,
    ) -> Result<(), StoreProblem>;
}
