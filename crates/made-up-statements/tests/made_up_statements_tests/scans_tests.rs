use statementproof_application::{EvidenceProblem, EvidenceReader};
use statementproof_made_up_statements::{Scan, as_recognized_by_tesseract, draw_scans};
use statementproof_pdf_statements::PdfStatementReader;

#[test]
fn a_drawn_scan_has_pictures_and_no_text() {
    let scans = [Scan::blank(1_700, 2_200), Scan::blank(1_700, 2_200)];

    let pdf = draw_scans(&scans);

    let read = PdfStatementReader.read_evidence(&pdf);
    assert_eq!(read.err(), Some(EvidenceProblem::TextRecognitionMissing));
    let shown: String = pdf.iter().copied().map(char::from).collect();
    assert!(shown.contains("/Count 2"));
    assert_eq!(shown.matches("/Width 1700").count(), 2);
}

#[test]
fn the_picture_of_a_scan_is_kept_as_runs_of_the_same_shade() {
    let mut scan = Scan::blank(132, 1);
    scan.gray[131] = 7;

    let pdf = draw_scans(&[scan]);

    let runs = [129, 255, 254, 255, 0, 7, 128];
    assert!(pdf.windows(runs.len()).any(|bytes| bytes == runs));
}

#[test]
fn recognized_text_has_a_place_for_every_line_and_word() {
    let recognized = as_recognized_by_tesseract("Jan 3|A SHOP\n$4.25");

    let rows: Vec<&str> = recognized.lines().skip(1).collect();
    assert_eq!(
        rows,
        [
            "4\t1\t1\t1\t1\t1\t100\t100\t1500\t36\t96.5\t",
            "5\t1\t1\t1\t1\t1\t100\t100\t54\t36\t96.5\tJan",
            "5\t1\t1\t1\t1\t1\t172\t100\t18\t36\t96.5\t3",
            "5\t1\t1\t1\t1\t1\t520\t100\t18\t36\t96.5\tA",
            "5\t1\t1\t1\t1\t1\t556\t100\t72\t36\t96.5\tSHOP",
            "4\t1\t1\t1\t1\t1\t100\t160\t1500\t36\t96.5\t",
            "5\t1\t1\t1\t1\t1\t100\t160\t90\t36\t96.5\t$4.25",
        ]
    );
}
