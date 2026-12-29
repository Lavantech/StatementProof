use std::collections::HashSet;

use pdf_oxide::PdfDocument;
use pdf_oxide::object::Object;
use statementproof_application::EvidenceProblem;

use crate::page_text::problem;

const LEADS_TO_OTHER_PARTS: [&str; 11] = [
    "P", "Parent", "Kids", "Popup", "IRT", "A", "AA", "Dest", "AP", "MK", "OC",
];

pub(crate) fn take(left: &mut usize, amount: usize) -> Result<(), EvidenceProblem> {
    *left = left
        .checked_sub(amount)
        .ok_or(EvidenceProblem::TooMuchText)?;
    Ok(())
}

pub(crate) fn take_all_of(
    left: &mut usize,
    pdf: &PdfDocument,
    object: &Object,
) -> Result<(), EvidenceProblem> {
    let mut seen = HashSet::new();
    let mut waiting = vec![object.clone()];
    while let Some(part) = waiting.pop() {
        take(left, 1)?;
        match part {
            Object::Reference(reference) if seen.insert(reference) => {
                let Ok(target) = pdf.load_object(reference) else {
                    continue;
                };
                if matches!(target, Object::Stream { .. }) {
                    let content = pdf
                        .decode_stream_with_encryption(&target, reference)
                        .map_err(problem)?;
                    take(left, content.len())?;
                }
                waiting.push(target);
            }
            Object::String(text) => take(left, text.len())?,
            Object::Array(parts) => waiting.extend(parts),
            Object::Dictionary(entries) | Object::Stream { dict: entries, .. } => {
                for (key, value) in entries {
                    if LEADS_TO_OTHER_PARTS.contains(&key.as_str()) {
                        take(left, length(&value))?;
                    } else {
                        waiting.push(value);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn length(value: &Object) -> usize {
    value.as_array().map_or(1, Vec::len)
}
