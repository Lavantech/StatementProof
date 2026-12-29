use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use pdf_oxide::PdfDocument;
use pdf_oxide::content::{Operator, TextElement, parse_content_stream};
use pdf_oxide::object::{Object, ObjectRef};
use syncengine_application::EvidenceProblem;

use crate::page_text::problem;

const MAX_WORK: usize = 500_000;
const MAX_BYTES_ON_A_PAGE: usize = 4 * 1024 * 1024;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_TIME: Duration = Duration::from_secs(10);

pub(crate) struct TextBudget {
    started: Instant,
    work_left: usize,
    bytes_left: usize,
    bytes_left_on_the_page: usize,
    forms: HashMap<ObjectRef, Rc<Drawing>>,
}

#[derive(Default)]
struct Drawing {
    bytes: usize,
    text_work: usize,
    forms: Vec<ObjectRef>,
}

impl TextBudget {
    pub(crate) fn new() -> Self {
        Self {
            started: Instant::now(),
            work_left: MAX_WORK,
            bytes_left: MAX_BYTES,
            bytes_left_on_the_page: MAX_BYTES_ON_A_PAGE,
            forms: HashMap::new(),
        }
    }

    pub(crate) fn spend_on_page(
        &mut self,
        pdf: &PdfDocument,
        page: usize,
    ) -> Result<(), EvidenceProblem> {
        self.check_time()?;
        self.bytes_left_on_the_page = MAX_BYTES_ON_A_PAGE;
        let owner = pdf.get_page(page).map_err(problem)?;
        self.check_parts(pdf, &owner)?;
        let content = pdf.get_page_content_data(page).map_err(problem)?;
        let drawing = read_drawing(pdf, &content, &owner)?;
        self.spend(&drawing)?;
        let mut waiting = drawing.forms;
        while let Some(form) = waiting.pop() {
            self.check_time()?;
            let drawing = self.read_form(pdf, form)?;
            self.spend(&drawing)?;
            waiting.extend(&drawing.forms);
        }
        Ok(())
    }

    fn check_parts(&self, pdf: &PdfDocument, page: &Object) -> Result<(), EvidenceProblem> {
        let contents = entry(pdf, page, "Contents")?;
        let parts = contents.as_ref().and_then(Object::as_array);
        let mut bytes_left = MAX_BYTES_ON_A_PAGE;
        for part in parts.into_iter().flatten().filter_map(Object::as_reference) {
            self.check_time()?;
            let stream = pdf.load_object(part).map_err(problem)?;
            let content = pdf
                .decode_stream_with_encryption(&stream, part)
                .map_err(problem)?;
            take(&mut bytes_left, content.len())?;
        }
        Ok(())
    }

    pub(crate) fn check_time(&self) -> Result<(), EvidenceProblem> {
        if self.started.elapsed() > MAX_TIME {
            return Err(EvidenceProblem::TookTooLong);
        }
        Ok(())
    }

    fn spend(&mut self, drawing: &Drawing) -> Result<(), EvidenceProblem> {
        take(&mut self.work_left, drawing.text_work)?;
        take(&mut self.work_left, drawing.forms.len())?;
        take(&mut self.bytes_left, drawing.bytes)?;
        take(&mut self.bytes_left_on_the_page, drawing.bytes)
    }

    fn read_form(
        &mut self,
        pdf: &PdfDocument,
        form: ObjectRef,
    ) -> Result<Rc<Drawing>, EvidenceProblem> {
        if let Some(drawing) = self.forms.get(&form) {
            return Ok(Rc::clone(drawing));
        }
        let drawing = if pdf.is_form_xobject(form) {
            let stream = pdf.load_object(form).map_err(problem)?;
            let content = pdf
                .decode_stream_with_encryption(&stream, form)
                .map_err(problem)?;
            Rc::new(read_drawing(pdf, &content, &stream)?)
        } else {
            Rc::default()
        };
        self.forms.insert(form, Rc::clone(&drawing));
        Ok(drawing)
    }
}

fn take(left: &mut usize, amount: usize) -> Result<(), EvidenceProblem> {
    *left = left
        .checked_sub(amount)
        .ok_or(EvidenceProblem::TooMuchText)?;
    Ok(())
}

fn read_drawing(
    pdf: &PdfDocument,
    content: &[u8],
    owner: &Object,
) -> Result<Drawing, EvidenceProblem> {
    let mut bytes_left = MAX_BYTES_ON_A_PAGE;
    take(&mut bytes_left, content.len())?;
    let named = match entry(pdf, owner, "Resources")? {
        Some(resources) => entry(pdf, &resources, "XObject")?,
        None => None,
    };
    let named = named.as_ref().and_then(Object::as_dict);
    let operators = parse_content_stream(content).map_err(problem)?;
    Ok(Drawing {
        bytes: content.len(),
        text_work: operators.iter().map(text_work).sum(),
        forms: operators
            .iter()
            .filter_map(|operator| match operator {
                Operator::Do { name } => named?.get(name)?.as_reference(),
                _ => None,
            })
            .collect(),
    })
}

fn text_work(operator: &Operator) -> usize {
    match operator {
        Operator::Tj { text } | Operator::Quote { text } | Operator::DoubleQuote { text, .. } => {
            text.len()
        }
        Operator::TJ { array } => array
            .iter()
            .map(|element| match element {
                TextElement::String(text) => text.len(),
                TextElement::Offset(_) => 1,
            })
            .sum(),
        _ => 0,
    }
}

fn entry(pdf: &PdfDocument, holder: &Object, key: &str) -> Result<Option<Object>, EvidenceProblem> {
    holder
        .as_dict()
        .and_then(|entries| entries.get(key))
        .map(|value| pdf.resolve_object(value).map_err(problem))
        .transpose()
}
