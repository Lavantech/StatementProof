use pdf_oxide::PdfDocument;
use pdf_oxide::extractors::images::PdfImageHandle;
use statementproof_application::EvidenceProblem;

use crate::page_text::problem;
use crate::text_recognition::PagePicture;

const SMALLEST_SHARE_OF_THE_PAGE: f32 = 0.5;
const FEWEST_PIXELS_ACROSS: u16 = 1_600;
const MOST_PIXELS: u64 = 40_000_000;
const QUARTERS_IN_A_TURN: i32 = 4;
const DEGREES_IN_A_QUARTER: i32 = 90;

pub(crate) fn is_scanned(pdf: &PdfDocument, page: usize) -> Result<bool, EvidenceProblem> {
    let covered = shares_of_the_page(pdf, page)?
        .iter()
        .map(|(_, share)| share)
        .sum::<f32>();
    Ok(covered >= SMALLEST_SHARE_OF_THE_PAGE)
}

pub(crate) fn picture_of(pdf: &PdfDocument, page: usize) -> Result<PagePicture, EvidenceProblem> {
    let mut pictures = shares_of_the_page(pdf, page)?.into_iter();
    let mut covering = pictures
        .by_ref()
        .filter(|(_, share)| *share >= SMALLEST_SHARE_OF_THE_PAGE);
    let (Some((picture, _)), None) = (covering.next(), covering.next()) else {
        return Err(EvidenceProblem::ScanUnclear);
    };
    if u64::from(picture.width).saturating_mul(picture.height.into()) > MOST_PIXELS {
        return Err(EvidenceProblem::TooLarge);
    }
    let turned = pdf.get_page_rotation(page).map_err(problem)? / DEGREES_IN_A_QUARTER;
    let unclear = |_| EvidenceProblem::ScanUnclear;
    let pixels = picture
        .decode()
        .and_then(|picture| picture.to_dynamic_image())
        .map_err(unclear)?;
    let to_turn = turned
        .saturating_sub(quarters_turned_on_the_page(&picture))
        .rem_euclid(QUARTERS_IN_A_TURN);
    let upright = match to_turn {
        1 => pixels.rotate90(),
        2 => pixels.rotate180(),
        3 => pixels.rotate270(),
        _ => pixels,
    };
    let gray = upright.into_luma8();
    let too_large = |_| EvidenceProblem::TooLarge;
    let picture = PagePicture {
        width: u16::try_from(gray.width()).map_err(too_large)?,
        height: u16::try_from(gray.height()).map_err(too_large)?,
        gray: gray.into_raw(),
    };
    if picture.width.min(picture.height) < FEWEST_PIXELS_ACROSS {
        return Err(EvidenceProblem::ScanUnclear);
    }
    Ok(picture)
}

#[expect(
    clippy::float_arithmetic,
    reason = "areas on a page, never money or dates"
)]
fn shares_of_the_page(
    pdf: &PdfDocument,
    page: usize,
) -> Result<Vec<(PdfImageHandle<'_>, f32)>, EvidenceProblem> {
    let (left, bottom, right, top) = pdf.get_page_media_box(page).map_err(problem)?;
    let area = (right - left) * (top - bottom);
    let pictures = pdf.page_image_handles(page).map_err(problem)?.into_iter();
    Ok(pictures
        .map(|picture| {
            let share = picture.bbox.width * picture.bbox.height / area;
            (picture, share)
        })
        .collect())
}

fn quarters_turned_on_the_page(picture: &PdfImageHandle<'_>) -> i32 {
    let [across, up, ..] = picture.matrix();
    if across.abs() >= up.abs() {
        if across.is_sign_negative() { 2 } else { 0 }
    } else if up.is_sign_negative() {
        3
    } else {
        1
    }
}
