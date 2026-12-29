use std::panic::catch_unwind;
use std::time::Duration;

use pdf_oxide::PdfDocument;
use pdf_oxide::error::Error;
use pdf_oxide::extractors::warnings::{Warning, WarningCategory, drain_global_warnings};
use pdf_oxide::layout::{TextChar, Word as PrintedWord};
use statementproof_application::EvidenceProblem;

use crate::layout::{Page, Word};
use crate::text_budget::TextBudget;

const MAX_BYTES: usize = 20 * 1024 * 1024;
const MAX_PAGES: usize = 100;
const MAX_WORDS: usize = 100_000;
const MAX_WORDS_ON_A_PAGE: usize = 10_000;
const INVISIBLE: u8 = 3;
const CLIP_ONLY: u8 = 7;
const PAGE_TREE_SECTION: &str = "7.7.3.2";

pub(crate) fn read_pages(
    document: &[u8],
    max_time: Duration,
) -> Result<Vec<Page>, EvidenceProblem> {
    if document.len() > MAX_BYTES {
        return Err(EvidenceProblem::TooLarge);
    }
    catch_unwind(|| extract_pages(document, max_time)).unwrap_or(Err(EvidenceProblem::Damaged))
}

fn extract_pages(document: &[u8], max_time: Duration) -> Result<Vec<Page>, EvidenceProblem> {
    let mut budget = TextBudget::new(max_time);
    drop(drain_global_warnings());
    let pdf = PdfDocument::from_bytes(document.to_vec()).map_err(problem)?;
    let page_count = pdf.page_count().map_err(problem)?;
    if page_count > MAX_PAGES {
        return Err(EvidenceProblem::TooManyPages);
    }
    for index in 0..page_count {
        budget.spend_on_page(&pdf, index)?;
    }
    let mut pages = Vec::new();
    let mut words_left = MAX_WORDS;
    for (index, number) in (0..page_count).zip(1..) {
        budget.check_time()?;
        let words: Vec<Word> = pdf
            .extract_words(index)
            .map_err(problem)?
            .into_iter()
            .filter(is_visible_and_upright)
            .map(to_word)
            .collect();
        if words.len() > MAX_WORDS_ON_A_PAGE {
            return Err(EvidenceProblem::TooMuchText);
        }
        words_left = words_left
            .checked_sub(words.len())
            .ok_or(EvidenceProblem::TooMuchText)?;
        pages.push(Page::new(number, words));
    }
    if let Some(problem) = pdf.structured_warnings().iter().find_map(lost_content) {
        return Err(problem);
    }
    if words_left == MAX_WORDS {
        return Err(EvidenceProblem::NoReadableText);
    }
    Ok(pages)
}

pub(crate) fn problem(error: Error) -> EvidenceProblem {
    match error {
        Error::EncryptedPdf => EvidenceProblem::PasswordProtected,
        _ => EvidenceProblem::Damaged,
    }
}

fn lost_content(warning: &Warning) -> Option<EvidenceProblem> {
    match warning.category {
        WarningCategory::ContentSkipped | WarningCategory::OperatorCapExceeded => {
            Some(EvidenceProblem::TextLeftOut)
        }
        WarningCategory::XrefRecovery | WarningCategory::EofPremature => {
            Some(EvidenceProblem::Damaged)
        }
        WarningCategory::SpecViolation
            if warning.page.is_some() || warning.spec_section == Some(PAGE_TREE_SECTION) =>
        {
            Some(EvidenceProblem::Damaged)
        }
        _ => None,
    }
}

fn is_visible_and_upright(word: &PrintedWord) -> bool {
    let is_hidden = |letter: &TextChar| matches!(letter.render_mode, INVISIBLE | CLIP_ONLY);
    !word.text.trim().is_empty()
        && !word
            .chars
            .iter()
            .any(|letter| is_hidden(letter) || letter.rotation_degrees.abs() > 1.0)
}

fn to_word(word: PrintedWord) -> Word {
    Word {
        left: word.bbox.left(),
        right: word.bbox.right(),
        baseline: word.bbox.y,
        size: word.avg_font_size,
        text: word.text,
    }
}
