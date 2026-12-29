use maud::{Html, html};
use statementproof_application::{
    ItemResult, LeftOut, RecordedStatement, ReviewItem, RowsLeftOut, StatementReview,
};
use statementproof_local_processor::{JobState, JobStatus, LocalProcessor, LocalWorkspace};

use super::item_page::file_names;
use super::layout::owner_page;
use super::wording::{explain, explain_failure, explain_refusal, statement_name};
use crate::review_server::Failure;
use crate::statement_routes::item_path;

pub(crate) fn home_page(processor: &LocalProcessor) -> Html {
    let sections = processor.workspaces().iter().map(|(name, workspace)| {
        show_workspace(name, workspace).unwrap_or_else(|failure| {
            let (_, reason) = failure.describe();
            html! {
                section {
                    h2 { (name) }
                    p.notice role="alert" { (reason) }
                }
            }
        })
    });
    owner_page(
        "Your statements",
        &html! { @for section in sections { (section) } },
    )
}

fn show_workspace(name: &str, workspace: &LocalWorkspace) -> Result<Html, Failure> {
    let job = workspace.job(None)?;
    let failure = job.as_ref().and_then(|status| status.stopped_by);
    let running = job.filter(|status| status.state == JobState::Running);
    let StatementReview { items, left_out } = workspace.review()?;
    let recorded = workspace.statements()?;
    let ready = items.iter().filter(|item| is_ready(item)).count();
    let unread = items.iter().filter(|item| waits_for_ai(item)).count();
    Ok(html! {
        section {
            h2 { (name) }
            @if let Some(failure) = failure {
                p.notice role="alert" { "The last job stopped early. " (explain_failure(failure)) }
            }
            @if let Some(status) = running {
                (show_progress(&status))
            } @else if let Some(work) = name_work(ready, unread) {
                form method="post" action={ "/workspaces/" (name) "/process" } {
                    @if ready > 0 { p { (ready) " checked and not recorded yet." } }
                    @if unread > 0 { p { (unread) " not read by AI yet." } }
                    button { (work) }
                }
            }
            (show_waiting(name, &items))
            (show_left_out(&left_out))
            (show_recorded(name, &recorded))
        }
    })
}

fn is_ready(item: &ReviewItem) -> bool {
    matches!(
        item.assessment.result,
        ItemResult::New(_) | ItemResult::Corrected(_)
    )
}

fn waits_for_ai(item: &ReviewItem) -> bool {
    match &item.assessment.result {
        ItemResult::NeedsReview(causes) => causes.iter().any(|cause| cause.waits_for_ai()),
        _ => false,
    }
}

fn name_work(ready: usize, unread: usize) -> Option<&'static str> {
    match (ready, unread) {
        (0, 0) => None,
        (_, 0) => Some("Record"),
        (0, _) => Some("Read with AI"),
        _ => Some("Record and read with AI"),
    }
}

fn show_progress(status: &JobStatus) -> Html {
    let finished = status
        .job
        .items
        .iter()
        .filter(|item| item.outcome.is_some());
    html! {
        p { "Processing, " (finished.count()) " of " (status.job.items.len()) " done. "
            a href="/" { "Reload" } }
    }
}

fn show_waiting(workspace: &str, items: &[ReviewItem]) -> Html {
    let waiting: Vec<_> = items
        .iter()
        .filter_map(|item| match &item.assessment.result {
            ItemResult::NeedsReview(causes) => Some((item, causes)),
            _ => None,
        })
        .collect();
    html! {
        h3 { "Waiting for you" }
        @if waiting.is_empty() { p { "Nothing." } }
        ul.items {
            @for (item, causes) in waiting {
                li {
                    a href=(item_path(workspace, &item.next_decision.sources)) { (file_names(item)) }
                    @for cause in causes { p { (explain(*cause)) } }
                }
            }
        }
    }
}

fn show_left_out(left_out: &LeftOut) -> Html {
    html! {
        @if *left_out != LeftOut::default() {
            h3 { "Left out" }
            ul.items {
                @for rows in &left_out.rows {
                    li {
                        (rows.file.path().display())
                        p { (describe_rows(rows)) }
                    }
                }
                @for refused in &left_out.refused {
                    li {
                        (refused.file.path().display())
                        p { (explain_refusal(refused.problem)) }
                    }
                }
            }
        }
    }
}

fn describe_rows(rows: &RowsLeftOut) -> String {
    let days = rows.days.map_or_else(String::new, |(first, last)| {
        if first == last {
            format!(" of {first}")
        } else {
            format!(" from {first} to {last}")
        }
    });
    let count = if rows.count == 1 {
        "1 row".to_owned()
    } else {
        format!("{} rows", rows.count)
    };
    format!("No statement covers {count}{days}. Add the PDF for these days.")
}

fn show_recorded(workspace: &str, recorded: &[RecordedStatement]) -> Html {
    html! {
        h3 { "Recorded" }
        @if recorded.is_empty() { p { "Nothing yet." } }
        ul.items {
            @for (number, statement) in recorded.iter().enumerate() {
                li {
                    a href={ "/workspaces/" (workspace) "/statements/" (number) } {
                        (statement_name(&statement.revision.key))
                    }
                    p { (summary(statement)) }
                }
            }
        }
    }
}

fn summary(statement: &RecordedStatement) -> String {
    match &statement.details {
        None => "The transactions were forgotten after their export.".to_owned(),
        Some(details) => {
            let total = details.statement.contents().transactions.len();
            match details.not_exported.len() {
                0 => format!("{total} transactions, all exported"),
                waiting => format!("{total} transactions, {waiting} not exported yet"),
            }
        }
    }
}
