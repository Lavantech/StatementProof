mod common_cases;
mod made_up_statement;
mod measurement;
mod pdf_drawing;
mod recognized_scan;
mod scan_drawing;
mod score;
mod varied_statements;

pub use made_up_statement::{KnownTransaction, Line, MadeUpStatement};
pub use measurement::{Measurement, Verdict};
pub use pdf_drawing::draw_pages;
pub use recognized_scan::as_recognized_by_tesseract;
pub use scan_drawing::{Scan, draw_scans};
pub use score::Score;

use common_cases::common_cases;
use varied_statements::varied_statements;

pub const COMMON_CASES: usize = 7;

#[must_use]
pub fn made_up_statements(count: usize) -> Vec<MadeUpStatement> {
    let statements = common_cases().into_iter().chain(varied_statements());
    statements.take(count).collect()
}
