//! Cross-crate tests using synthetic adapter behavior only.

use syncengine_application::{FormatDetector, plan_extraction};
use syncengine_domain::{ExtractionPlan, ReviewReason, SourceFormat};

struct SyntheticDetector;

impl FormatDetector for SyntheticDetector {
    fn detect(&self, document: &[u8]) -> SourceFormat {
        match document {
            b"synthetic-csv-v1" => SourceFormat::Csv,
            b"synthetic-xlsx-v1" => SourceFormat::Xlsx,
            b"synthetic-pdf-v1" => SourceFormat::Pdf,
            _ => SourceFormat::Unknown,
        }
    }
}

#[test]
fn csv_wins_over_pdf_in_both_discovery_orders() {
    let csv = SyntheticDetector.detect(b"synthetic-csv-v1");
    let pdf = SyntheticDetector.detect(b"synthetic-pdf-v1");

    for sources in [[csv, pdf], [pdf, csv]] {
        assert_eq!(
            plan_extraction(&sources),
            ExtractionPlan::Csv {
                has_pdf_evidence: true
            }
        );
    }
}

#[test]
fn xlsx_cannot_silently_switch_the_group_to_pdf() {
    let xlsx = SyntheticDetector.detect(b"synthetic-xlsx-v1");
    let pdf = SyntheticDetector.detect(b"synthetic-pdf-v1");

    assert_eq!(
        plan_extraction(&[xlsx, pdf]),
        ExtractionPlan::Review(ReviewReason::UnsupportedFormat)
    );
}

#[test]
fn a_layout_change_cannot_silently_switch_the_group_to_pdf() {
    let changed = SyntheticDetector.detect(b"synthetic-csv-v2");
    let pdf = SyntheticDetector.detect(b"synthetic-pdf-v1");

    assert_eq!(
        plan_extraction(&[changed, pdf]),
        ExtractionPlan::Review(ReviewReason::UnsupportedFormat)
    );
}
