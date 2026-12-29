use std::collections::BTreeMap;

use axum::Form;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use statementproof_application::{DecisionProblem, RecordedStatement, ReviewItem, SourceSet};
use statementproof_domain::{Category, Fingerprint};
use statementproof_local_processor::LocalWorkspace;

use crate::decision_form::DecisionForm;
use crate::pages::{Notice, item_page, statement_name, statement_page};
use crate::review_server::{Failure, Review};

const BETWEEN_SOURCES: &str = "-";
const REVISION: &str = "revision";
const STATEMENT: &str = "statement";
const CATEGORY: &str = "category-";

pub(crate) async fn show_item(
    State(review): State<Review>,
    Path((workspace, sources)): Path<(String, String)>,
) -> Result<Response, Failure> {
    let page = review.in_workspace(workspace, move |name, workspace| {
        let item = find_item(workspace, &sources)?;
        let uses_ai = workspace.uses_ai();
        Ok(item_page(
            name,
            &item,
            uses_ai,
            &DecisionForm::default(),
            None,
        ))
    });
    Ok(page.await?.into_response())
}

pub(crate) async fn save_decision(
    State(review): State<Review>,
    Path((workspace, sources)): Path<(String, String)>,
    Form(form): Form<DecisionForm>,
) -> Result<Response, Failure> {
    let answer = review.in_workspace(workspace, move |name, workspace| {
        let item = find_item(workspace, &sources)?;
        let refused = |notice| {
            let page = item_page(name, &item, workspace.uses_ai(), &form, Some(notice));
            Ok((StatusCode::UNPROCESSABLE_ENTITY, page).into_response())
        };
        let decision = match form.read(&item) {
            Ok(decision) => decision,
            Err(unreadable) => return refused(Notice::Unreadable(unreadable)),
        };
        match workspace.decide(&decision) {
            Ok(()) => {
                workspace.process()?;
                Ok(Redirect::to("/").into_response())
            }
            Err(DecisionProblem::NothingDecided) => refused(Notice::NothingDecided),
            Err(DecisionProblem::StillBlocked { causes, blockers }) => {
                refused(Notice::StillBlocked { causes, blockers })
            }
            Err(DecisionProblem::Outdated) => Err(Failure::Outdated),
            Err(DecisionProblem::TooManyFiles) => Err(Failure::TooManyFiles),
            Err(DecisionProblem::Store(problem)) => Err(problem.into()),
        }
    });
    answer.await
}

pub(crate) async fn process_again(
    State(review): State<Review>,
    Path(workspace): Path<String>,
) -> Result<Redirect, Failure> {
    review
        .in_workspace(workspace, |_, workspace| Ok(workspace.process()?))
        .await?;
    Ok(Redirect::to("/"))
}

pub(crate) async fn read_again(
    State(review): State<Review>,
    Path((workspace, sources)): Path<(String, String)>,
) -> Result<Redirect, Failure> {
    let started = review.in_workspace(workspace, move |_, workspace| {
        let sources = read_sources(&sources)?;
        Ok(workspace.read_again(&sources)?)
    });
    started.await?;
    Ok(Redirect::to("/"))
}

pub(crate) async fn answer_again(
    State(review): State<Review>,
    Path((workspace, sources)): Path<(String, String)>,
) -> Result<Redirect, Failure> {
    let taken_back = review.in_workspace(workspace, move |_, workspace| {
        let sources = read_sources(&sources)?;
        Ok(workspace.take_back_csv_answers(&sources)?)
    });
    taken_back.await?;
    Ok(Redirect::to("/"))
}

pub(crate) async fn show_statement(
    State(review): State<Review>,
    Path((workspace, number)): Path<(String, usize)>,
) -> Result<Response, Failure> {
    let page = review.in_workspace(workspace, move |name, workspace| {
        let statement = find_statement(workspace, number)?;
        let categories = workspace.categories(&statement.revision)?;
        Ok(statement_page(
            name,
            number,
            &statement,
            workspace.category_names(),
            &categories,
        ))
    });
    Ok(page.await?.into_response())
}

pub(crate) async fn save_categories(
    State(review): State<Review>,
    Path((workspace, number)): Path<(String, usize)>,
    Form(form): Form<BTreeMap<String, String>>,
) -> Result<Redirect, Failure> {
    let saved = review.in_workspace(workspace, move |name, workspace| {
        let statement = find_statement(workspace, number)?;
        let is_the_same = form.get(STATEMENT) == Some(&statement_name(&statement.revision.key))
            && form.get(REVISION) == Some(&statement.revision.revision.to_string());
        if !is_the_same {
            return Err(Failure::Outdated);
        }
        let categories = read_categories(&form, workspace)?;
        workspace.set_categories(&statement.revision, &categories)?;
        Ok(format!("/workspaces/{name}/statements/{number}"))
    });
    Ok(Redirect::to(&saved.await?))
}

pub(crate) fn item_path(workspace: &str, sources: &SourceSet) -> String {
    let names: Vec<String> = sources.iter().map(ToString::to_string).collect();
    format!(
        "/workspaces/{workspace}/items/{}",
        names.join(BETWEEN_SOURCES)
    )
}

fn find_item(workspace: &LocalWorkspace, sources: &str) -> Result<ReviewItem, Failure> {
    let sources = read_sources(sources)?;
    workspace
        .review()?
        .items
        .into_iter()
        .find(|item| item.next_decision.sources == sources)
        .ok_or(Failure::NotFound)
}

fn read_sources(sources: &str) -> Result<SourceSet, Failure> {
    sources
        .split(BETWEEN_SOURCES)
        .map(Fingerprint::from_hex)
        .collect::<Option<_>>()
        .ok_or(Failure::NotFound)
}

fn find_statement(workspace: &LocalWorkspace, number: usize) -> Result<RecordedStatement, Failure> {
    let statements = workspace.statements()?;
    statements.into_iter().nth(number).ok_or(Failure::NotFound)
}

fn read_categories(
    form: &BTreeMap<String, String>,
    workspace: &LocalWorkspace,
) -> Result<BTreeMap<usize, Option<Category>>, Failure> {
    form.iter()
        .filter_map(|(field, chosen)| Some((field.strip_prefix(CATEGORY)?, chosen)))
        .map(|(position, chosen)| {
            let position = position.parse().map_err(|_| Failure::NotFound)?;
            if chosen.is_empty() {
                return Ok((position, None));
            }
            let category = Category::new(chosen)
                .filter(|category| workspace.category_names().contains(category))
                .ok_or(Failure::Outdated)?;
            Ok((position, Some(category)))
        })
        .collect()
}
