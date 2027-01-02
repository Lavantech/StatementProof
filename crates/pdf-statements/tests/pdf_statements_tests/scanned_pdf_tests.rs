use std::sync::Mutex;
use std::time::{Duration, Instant};

use statementproof_application::{
    Evidence, EvidenceProblem, EvidenceReader, PrintedDates, StatementEvidence,
};
use statementproof_made_up_statements::{Scan, draw_pages, draw_scans};
use statementproof_pdf_statements::{
    PagePicture, PdfStatementReader, RecognizedLine, RecognizedWord, StatementReaderWithScans,
    TextRecognition,
};

const ACROSS: u16 = 1_700;
const DOWN: u16 = 2_200;
const STATEMENT: &str = "\
Statement period: Nov 15, 2026 – Dec 14, 2026
Previous balance|New balance|Minimum payment
$100.00|$184.75|$10.00
Nov 16|Nov 17|SYNTHETIC GROCER|$84.75";

struct MadeUpRecognition {
    pages: Mutex<Vec<&'static str>>,
    seen: Mutex<Vec<(u16, u16, Option<usize>)>>,
}

impl MadeUpRecognition {
    fn of(pages: &[&'static str]) -> Self {
        Self {
            pages: Mutex::new(pages.iter().rev().copied().collect()),
            seen: Mutex::default(),
        }
    }

    fn read_until(
        &self,
        until: Option<Instant>,
        pdf: &[u8],
    ) -> Result<StatementEvidence, EvidenceProblem> {
        let reader = StatementReaderWithScans {
            recognition: self,
            until,
        };
        reader.read_evidence(pdf)
    }

    fn read(&self, pdf: &[u8]) -> Result<StatementEvidence, EvidenceProblem> {
        self.read_until(None, pdf)
    }
}

impl TextRecognition for MadeUpRecognition {
    fn recognize(&self, picture: PagePicture) -> Result<Vec<RecognizedLine>, EvidenceProblem> {
        let first_dark = picture.gray.iter().position(|shade| *shade < 128);
        let seen = (picture.width, picture.height, first_dark);
        self.seen.lock().unwrap().push(seen);
        let text = self.pages.lock().unwrap().pop();
        text.map(lines_of).ok_or(EvidenceProblem::ScanUnclear)
    }
}

fn lines_of(text: &str) -> Vec<RecognizedLine> {
    let line = |(text, bottom): (&str, u16)| {
        let columns = text.split('|').zip((100..).step_by(400));
        let words = columns.flat_map(|(column, start)| {
            let starts = (start..).step_by(90);
            column
                .split_whitespace()
                .zip(starts)
                .map(|(word, left)| RecognizedWord {
                    text: word.to_owned(),
                    left,
                    right: left + 70,
                })
        });
        RecognizedLine {
            bottom,
            height: 36,
            words: words.collect(),
        }
    };
    text.lines().zip((100..).step_by(50)).map(line).collect()
}

fn scan() -> Scan {
    Scan::blank(ACROSS, DOWN)
}

fn cents_of(evidence: &StatementEvidence) -> Vec<i64> {
    let entries = evidence.entries.iter();
    entries.map(|entry| entry.printed_cents).collect()
}

#[test]
fn a_scan_is_read_from_its_pictures_and_marked_as_a_scan() {
    let second = "Nov 20|Nov 21|SYNTHETIC SHOP|$1,000.00";
    let recognition = MadeUpRecognition::of(&[STATEMENT, second]);

    let evidence = recognition.read(&draw_scans(&[scan(), scan()])).unwrap();

    assert!(evidence.is_scanned);
    let closing = evidence.closing_balance.found().map(|owed| owed.cents());
    assert_eq!(closing, Some(184_75));
    assert_eq!(cents_of(&evidence), [84_75, 1_000_00]);
    let pages: Vec<usize> = evidence.entries.iter().map(|entry| entry.page).collect();
    assert_eq!(pages, [1, 2]);
    let printed = PdfStatementReader.read_evidence(&draw_pages(&[STATEMENT]));
    assert!(!printed.unwrap().is_scanned);
}

#[test]
fn the_picture_reaches_the_recognition_upright() {
    let (across, up) = (612.0, 792.0);
    let upright = [across, 0.0, 0.0, up, 0.0, 0.0];
    let turned_left = [0.0, up, -across, 0.0, across, 0.0];
    let upside_down = [-across, 0.0, 0.0, -up, across, up];
    let turned_right = [0.0, -up, across, 0.0, 0.0, up];
    let corner = |row: usize, column: usize| row * usize::from(ACROSS) + column;
    let sideways_corner = |row: usize, column: usize| row * usize::from(DOWN) + column;
    let (right, bottom) = (usize::from(ACROSS) - 1, usize::from(DOWN) - 1);
    for (page_turned_by, placed, is_sideways, dark) in [
        (0, upright, false, corner(0, 0)),
        (180, upright, false, corner(bottom, right)),
        (90, upright, true, sideways_corner(right, 0)),
        (270, upright, true, sideways_corner(0, bottom)),
        (0, turned_left, true, sideways_corner(0, bottom)),
        (0, upside_down, false, corner(bottom, right)),
        (0, turned_right, true, sideways_corner(right, 0)),
        (90, turned_left, false, corner(0, 0)),
        (270, turned_right, false, corner(0, 0)),
        (180, upside_down, false, corner(0, 0)),
    ] {
        let mut scan = if is_sideways {
            Scan::blank(DOWN, ACROSS)
        } else {
            scan()
        };
        scan.gray[dark] = 0;
        let scan = Scan {
            page_turned_by,
            placed,
            ..scan
        };
        let recognition = MadeUpRecognition::of(&[STATEMENT]);

        recognition.read(&draw_scans(&[scan])).unwrap();

        assert_eq!(
            *recognition.seen.lock().unwrap(),
            [(ACROSS, DOWN, Some(0))],
            "page turned by {page_turned_by}, picture placed with {placed:?}"
        );
    }
}

#[test]
fn a_scan_that_cannot_be_read_safely_never_reaches_the_recognition() {
    let half = [612.0, 0.0, 0.0, 300.0, 0.0, 0.0];
    let small = Scan {
        placed: half,
        ..scan()
    };
    for (scan, problem) in [
        (Scan::blank(1_599, 2_200), EvidenceProblem::ScanUnclear),
        (Scan::blank(8_001, 5_000), EvidenceProblem::TooLarge),
        (small, EvidenceProblem::NoReadableText),
    ] {
        let recognition = MadeUpRecognition::of(&[STATEMENT]);

        let read = recognition.read(&draw_scans(&[scan]));

        assert_eq!(read.err(), Some(problem));
        assert_eq!(*recognition.seen.lock().unwrap(), []);
    }
}

#[test]
fn the_smallest_and_largest_scans_and_one_with_another_corner_are_read() {
    let smallest = Scan::blank(1_600, 2_200);
    let largest = Scan::blank(8_000, 5_000);
    let elsewhere = Scan {
        sheet: [1_000.0, 1_000.0, 1_612.0, 1_792.0],
        placed: [612.0, 0.0, 0.0, 792.0, 1_000.0, 1_000.0],
        ..scan()
    };
    for scan in [smallest, largest, elsewhere] {
        let recognition = MadeUpRecognition::of(&[STATEMENT]);

        let read = recognition.read(&draw_scans(&[scan]));

        assert!(read.is_ok());
    }
}

#[test]
fn a_scan_of_something_else_is_called_unclear() {
    let recognition = MadeUpRecognition::of(&["Dear neighbour", ""]);
    let pdf = draw_scans(&[scan()]);

    for _ in 0..2 {
        let read = recognition.read(&pdf);
        assert_eq!(read.err(), Some(EvidenceProblem::ScanUnclear));
    }
}

#[test]
fn a_scan_waits_when_the_time_for_scans_is_over() {
    let recognition = MadeUpRecognition::of(&[STATEMENT]);
    let pdf = draw_scans(&[scan()]);
    let now = Instant::now();

    let waiting = recognition.read_until(Some(now), &pdf);
    assert_eq!(waiting.err(), Some(EvidenceProblem::ScanWaiting));
    let printed = recognition.read_until(Some(now), &draw_pages(&[STATEMENT]));
    assert!(printed.is_ok());

    let later = now.checked_add(Duration::from_secs(60));
    assert!(recognition.read_until(later, &pdf).is_ok());
}

#[test]
fn a_scan_needs_a_text_recognition() {
    let read = PdfStatementReader.read_evidence(&draw_scans(&[scan()]));

    assert_eq!(read.err(), Some(EvidenceProblem::TextRecognitionMissing));
}

#[test]
fn misread_spaces_and_decimal_points_are_put_right() {
    let recognition = MadeUpRecognition::of(&["\
Statement period: Nov 15, 2026 – Dec 14, 2026
Minimum payment|$10.00
Nov16|Nov17|SYNTHETIC GROCER|$84:75
Nov8|Nov9|SYNTHETIC SHOP24 MAY99 12:30:15|1,234,50
Nov18|Nov19|SYNTHETIC REFUND|84·75-"]);

    let evidence = recognition.read(&draw_scans(&[scan()])).unwrap();

    assert_eq!(cents_of(&evidence), [84_75, 1_234_50, -84_75]);
    let dates = evidence.entries.iter().map(|entry| entry.dates);
    assert!(
        dates
            .into_iter()
            .all(|dates| matches!(dates, PrintedDates::Two(..)))
    );
    let lines = &evidence.text.pages[0].lines;
    assert!(
        lines[3].contains("SYNTHETIC SHOP24 MAY99 12:30:15"),
        "{lines:?}"
    );
    assert!(matches!(evidence.period, Evidence::Found { .. }));
}
