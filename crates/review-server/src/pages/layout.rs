use maud::{DOCTYPE, Html, html};

pub(crate) fn owner_page(title: &str, content: &Html) -> Html {
    page(
        title,
        &html! {
            header {
                a href="/" { "StatementProof" }
                form method="post" action="/sign-out" { button.quiet { "Sign out" } }
            }
            main {
                h1 { (title) }
                (content)
            }
        },
    )
}

pub(crate) fn sign_in_page(problem: Option<&str>) -> Html {
    page(
        "Sign in",
        &html! {
            main.narrow {
                h1 { "StatementProof" }
                p { "Sign in to review your statements." }
                @if let Some(problem) = problem { p.notice role="alert" { (problem) } }
                form method="post" action="/sign-in" {
                    label {
                        "Password"
                        input type="password" name="password" autocomplete="current-password"
                            required autofocus;
                    }
                    button { "Sign in" }
                }
            }
        },
    )
}

pub(crate) fn failure_page(reason: &str) -> Html {
    page(
        "Not done",
        &html! {
            main.narrow {
                h1 { "Not done" }
                p.notice role="alert" { (reason) }
                p { a href="/" { "Back to your statements" } }
            }
        },
    )
}

fn page(title: &str, content: &Html) -> Html {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                meta name="color-scheme" content="light dark";
                title { (title) " · StatementProof" }
                link rel="stylesheet" href="/style.css";
            }
            body { (content) }
        }
    }
}
