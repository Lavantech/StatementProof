use std::env;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use statementproof_application::EvidenceProblem;
use statementproof_pdf_statements::{PagePicture, RecognizedLine, TextRecognition};
use which::which_in;

use crate::recognized_text::read_lines;

const PROGRAM: &str = "tesseract";
const USUAL_FOLDERS: [&str; 4] = [
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/home/linuxbrew/.linuxbrew/bin",
    "/usr/bin",
];
const AS_ONE_BLOCK_OF_LINES: [&str; 5] = ["stdin", "stdout", "--psm", "6", "tsv"];
const MOST_TIME_FOR_A_PAGE: Duration = Duration::from_secs(60);
const MOST_BYTES_OF_TEXT: u64 = 16_000_000;

#[derive(Debug, Clone)]
pub struct Tesseract {
    program: Option<PathBuf>,
    folders: OsString,
    most_time: Duration,
}

impl Tesseract {
    #[must_use]
    pub fn new(program: Option<PathBuf>) -> Self {
        Self {
            program,
            folders: env::var_os("PATH").unwrap_or_default(),
            most_time: MOST_TIME_FOR_A_PAGE,
        }
    }

    #[must_use]
    pub fn that_takes_at_most(self, most_time: Duration) -> Self {
        Self { most_time, ..self }
    }

    #[must_use]
    pub fn that_is_looked_for_in(self, folders: OsString) -> Self {
        Self { folders, ..self }
    }

    fn start(&self) -> Option<Child> {
        let program = self.program.clone().or_else(|| self.find_program())?;
        Command::new(program)
            .args(AS_ONE_BLOCK_OF_LINES)
            .env("OMP_THREAD_LIMIT", "1")
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()
    }

    fn find_program(&self) -> Option<PathBuf> {
        let folders = env::split_paths(&self.folders).chain(USUAL_FOLDERS.map(PathBuf::from));
        which_in(PROGRAM, env::join_paths(folders).ok(), "/").ok()
    }

    fn answer(&self, tesseract: &mut Child, picture: PagePicture) -> Option<String> {
        let input = tesseract.stdin.take()?;
        let output = tesseract.stdout.take()?;
        let (sender, receiver) = channel();
        thread::spawn(move || show(&picture, input));
        thread::spawn(move || sender.send(hear(output)));
        receiver.recv_timeout(self.most_time).ok().flatten()
    }
}

impl TextRecognition for Tesseract {
    fn recognize(&self, picture: PagePicture) -> Result<Vec<RecognizedLine>, EvidenceProblem> {
        let mut tesseract = self
            .start()
            .ok_or(EvidenceProblem::TextRecognitionMissing)?;
        let answer = self.answer(&mut tesseract, picture);
        if answer.is_none() {
            tesseract.kill().ok();
        }
        let ended = tesseract.wait();
        answer
            .filter(|_| ended.is_ok_and(|status| status.success()))
            .and_then(|answer| read_lines(&answer).ok())
            .ok_or(EvidenceProblem::ScanUnclear)
    }
}

fn show(picture: &PagePicture, mut input: ChildStdin) {
    let header = format!("P5\n{} {}\n255\n", picture.width, picture.height);
    let shown = input
        .write_all(header.as_bytes())
        .and_then(|()| input.write_all(&picture.gray));
    shown.ok();
}

fn hear(output: ChildStdout) -> Option<String> {
    let mut text = String::new();
    let heard = output.take(MOST_BYTES_OF_TEXT).read_to_string(&mut text);
    heard.is_ok().then_some(text)
}
