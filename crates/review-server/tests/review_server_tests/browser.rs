use std::io;
use std::path::Path;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use statementproof_local_processor::{Configuration, LocalProcessor};
use statementproof_review_server::{OwnerPassword, ReviewOptions, choose_password, review_router};
use tower::ServiceExt;

use crate::bank_files::BankFiles;

pub(crate) const PASSWORD: &str = "synthetic owner password";
const LONGEST_JOB: Duration = Duration::from_secs(5);
const LARGEST_PAGE: usize = 1 << 20;
const FORM: &str = "application/x-www-form-urlencoded";

static CHOSEN: LazyLock<OwnerPassword> = LazyLock::new(|| {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("password");
    choose(&file, &[PASSWORD, PASSWORD]).unwrap();
    OwnerPassword::read(&file).unwrap()
});

#[derive(Clone)]
pub(crate) struct Browser {
    router: Router,
    pub(crate) cookie: Option<String>,
    pub(crate) host: String,
}

pub(crate) struct Page {
    pub(crate) status: StatusCode,
    pub(crate) headers: HeaderMap,
    pub(crate) text: String,
}

pub(crate) fn choose(
    file: &Path,
    typed: &[&str],
) -> Result<(), statementproof_review_server::PasswordProblem> {
    let mut typed = typed.iter();
    choose_password(file, |_| {
        typed
            .next()
            .map(ToString::to_string)
            .ok_or_else(|| io::Error::other("no terminal"))
    })
}

impl Browser {
    pub(crate) fn new(files: &BankFiles, settings: &str) -> Self {
        Self::with_options(files, settings, ReviewOptions::default())
    }

    pub(crate) fn with_options(files: &BankFiles, settings: &str, options: ReviewOptions) -> Self {
        let configuration = Configuration::parse(&files.settings("home", settings)).unwrap();
        let processor = LocalProcessor::open(&configuration).unwrap();
        Self {
            router: review_router(Arc::new(processor), CHOSEN.clone(), options),
            cookie: None,
            host: "localhost".to_owned(),
        }
    }

    pub(crate) async fn signed_in(files: &BankFiles, settings: &str) -> Self {
        let mut browser = Self::new(files, settings);
        assert_eq!(browser.sign_in(PASSWORD).await.goes_to(), "/");
        browser
    }

    pub(crate) async fn sign_in(&mut self, password: &str) -> Page {
        let form = format!("password={}", password.replace(' ', "+"));
        self.post("/sign-in", &form).await
    }

    pub(crate) async fn get(&mut self, path: &str) -> Page {
        self.send(Method::GET, path, "", "same-origin").await
    }

    pub(crate) async fn post(&mut self, path: &str, form: &str) -> Page {
        self.send(Method::POST, path, form, "same-origin").await
    }

    pub(crate) async fn post_from_another_site(&mut self, path: &str, form: &str) -> Page {
        self.send(Method::POST, path, form, "cross-site").await
    }

    pub(crate) async fn home_when_done(&mut self) -> Page {
        let started = Instant::now();
        while started.elapsed() < LONGEST_JOB {
            let home = self.get("/").await;
            assert_eq!(home.status, StatusCode::OK);
            if !home.has("Processing, ") {
                return home;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("the job never finished");
    }

    async fn send(&mut self, method: Method, path: &str, form: &str, site: &str) -> Page {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, &self.host)
            .header("sec-fetch-site", site)
            .header(header::CONTENT_TYPE, FORM);
        if let Some(cookie) = &self.cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let request = request.body(Body::from(form.to_owned())).unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        if let Some(cookie) = parts.headers.get(header::SET_COOKIE) {
            let cookie = cookie.to_str().unwrap().split(';').next();
            self.cookie = cookie.map(str::to_owned);
        }
        let body = to_bytes(body, LARGEST_PAGE).await.unwrap();
        Page {
            status: parts.status,
            headers: parts.headers,
            text: String::from_utf8(body.to_vec()).unwrap(),
        }
    }
}

impl Page {
    pub(crate) fn header(&self, name: impl header::AsHeaderName) -> &str {
        self.headers.get(name).unwrap().to_str().unwrap()
    }

    pub(crate) fn goes_to(&self) -> &str {
        assert_eq!(self.status, StatusCode::SEE_OTHER);
        self.header(header::LOCATION)
    }

    pub(crate) fn has(&self, text: &str) -> bool {
        self.text.contains(text)
    }

    pub(crate) fn links_to(&self, start: &str) -> Vec<String> {
        self.text
            .split("href=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .filter(|link| link.starts_with(start))
            .map(str::to_owned)
            .collect()
    }
}
