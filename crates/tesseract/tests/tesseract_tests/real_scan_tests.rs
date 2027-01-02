use std::fs;
use std::process::Command;

use statementproof_application::{EvidenceReader, StatementEvidence};
use statementproof_made_up_statements::{COMMON_CASES, Scan, draw_scans, made_up_statements};
use statementproof_pdf_statements::{PdfStatementReader, StatementReaderWithScans};
use statementproof_tesseract::Tesseract;

const DOTS_PER_INCH: &str = "300";

fn scanned(pdf: &[u8]) -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    let original = folder.path().join("original.pdf");
    fs::write(&original, pdf).unwrap();
    let drawn = Command::new("pdftoppm")
        .args(["-gray", "-r", DOTS_PER_INCH])
        .arg(&original)
        .arg(folder.path().join("page"))
        .status();
    assert!(drawn.unwrap().success());
    fs::remove_file(original).unwrap();
    let files = fs::read_dir(folder.path()).unwrap();
    let mut pictures: Vec<_> = files.map(|file| file.unwrap().path()).collect();
    pictures.sort();
    let scans = pictures
        .iter()
        .map(|picture| scan_in(&fs::read(picture).unwrap()));
    draw_scans(&scans.collect::<Vec<_>>())
}

fn scan_in(picture: &[u8]) -> Scan {
    let mut parts = picture.splitn(4, u8::is_ascii_whitespace);
    let mut number = || str::from_utf8(parts.next().unwrap()).unwrap().parse();
    assert!(number().is_err());
    let (width, height) = (number().unwrap(), number().unwrap());
    let (_, gray) = parts.next().unwrap().split_at(4);
    Scan {
        gray: gray.to_vec(),
        ..Scan::blank(width, height)
    }
}

fn read(reader: &dyn EvidenceReader, pdf: &[u8]) -> StatementEvidence {
    reader.read_evidence(pdf).unwrap()
}

#[test]
#[ignore = "needs Tesseract and pdftoppm"]
fn a_scan_says_the_same_as_the_pdf_it_was_made_from() {
    let with_scans = StatementReaderWithScans {
        recognition: &Tesseract::new(None),
        until: None,
    };
    for statement in made_up_statements(COMMON_CASES) {
        let pdf = statement.pdf();

        let printed = read(&PdfStatementReader, &pdf);
        let scanned = read(&with_scans, &scanned(&pdf));

        assert!(scanned.is_scanned);
        assert_eq!(scanned.period.found(), printed.period.found());
        assert_eq!(scanned.entries, printed.entries, "{}", statement.name);
        for (scanned, printed) in [
            (&scanned.opening_balance, &printed.opening_balance),
            (&scanned.closing_balance, &printed.closing_balance),
        ] {
            assert_eq!(scanned.found(), printed.found());
        }
    }
}
