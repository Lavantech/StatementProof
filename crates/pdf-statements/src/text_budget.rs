use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use pdf_oxide::PdfDocument;
use pdf_oxide::content::{Operator, TextElement, parse_content_stream};
use pdf_oxide::object::{Object, ObjectRef};
use statementproof_application::EvidenceProblem;

use crate::object_weight::{take, take_all_of};
use crate::page_text::problem;

const MAX_WORK_ON_A_PAGE: usize = 100_000;
const MAX_WORK: usize = 1_500_000;
const MAX_BYTES_ON_A_PAGE: usize = 4 * 1024 * 1024;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_FONT_BYTES: usize = 64 * 1024 * 1024;
const COST_OF_A_FONT: usize = 10_000;
const MAX_ANNOTATIONS_ON_A_PAGE: usize = 1_000;
const MAX_FIELD_DEPTH: usize = 32;

pub(crate) struct TextBudget {
    started: Instant,
    max_time: Duration,
    work_left: usize,
    work_left_on_the_page: usize,
    bytes_left: usize,
    bytes_left_on_the_page: usize,
    font_bytes_left: usize,
    fonts: HashSet<ObjectRef>,
    forms: HashMap<ObjectRef, Rc<Drawing>>,
}

#[derive(Default)]
struct Drawing {
    bytes: usize,
    text_work: usize,
    forms: Vec<ObjectRef>,
}

impl TextBudget {
    pub(crate) fn new(max_time: Duration) -> Self {
        Self {
            started: Instant::now(),
            max_time,
            work_left: MAX_WORK,
            work_left_on_the_page: MAX_WORK_ON_A_PAGE,
            bytes_left: MAX_BYTES,
            bytes_left_on_the_page: MAX_BYTES_ON_A_PAGE,
            font_bytes_left: MAX_FONT_BYTES,
            fonts: HashSet::new(),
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
        self.work_left_on_the_page = MAX_WORK_ON_A_PAGE;
        let owner = pdf.get_page(page).map_err(problem)?;
        self.check_parts(pdf, &owner)?;
        let content = pdf.get_page_content_data(page).map_err(problem)?;
        let drawing = read_drawing(pdf, &content, &owner)?;
        self.spend(&drawing)?;
        self.spend_on_fonts(pdf, &owner)?;
        let mut waiting = drawing.forms;
        for appearance in self.spend_on_annotations(pdf, &owner)? {
            let drawing = self.read_appearance(pdf, appearance)?;
            self.spend(&drawing)?;
            waiting.extend(&drawing.forms);
        }
        while let Some(form) = waiting.pop() {
            self.check_time()?;
            let drawing = self.read_form(pdf, form)?;
            self.spend(&drawing)?;
            waiting.extend(&drawing.forms);
        }
        let work = MAX_WORK_ON_A_PAGE.saturating_sub(self.work_left_on_the_page);
        take(&mut self.work_left, work)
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
        if self.started.elapsed() >= self.max_time {
            return Err(EvidenceProblem::TookTooLong);
        }
        Ok(())
    }

    fn spend(&mut self, drawing: &Drawing) -> Result<(), EvidenceProblem> {
        take(&mut self.work_left_on_the_page, drawing.text_work)?;
        take(&mut self.work_left_on_the_page, drawing.forms.len())?;
        take(&mut self.bytes_left, drawing.bytes)?;
        take(&mut self.bytes_left_on_the_page, drawing.bytes)
    }

    fn read_form(
        &mut self,
        pdf: &PdfDocument,
        form: ObjectRef,
    ) -> Result<Rc<Drawing>, EvidenceProblem> {
        if pdf.is_form_xobject(form) {
            self.read_appearance(pdf, form)
        } else {
            Ok(Rc::default())
        }
    }

    fn read_appearance(
        &mut self,
        pdf: &PdfDocument,
        form: ObjectRef,
    ) -> Result<Rc<Drawing>, EvidenceProblem> {
        if let Some(drawing) = self.forms.get(&form) {
            return Ok(Rc::clone(drawing));
        }
        self.check_time()?;
        let stream = pdf.load_object(form).map_err(problem)?;
        let drawing = if matches!(stream, Object::Stream { .. }) {
            let content = pdf
                .decode_stream_with_encryption(&stream, form)
                .map_err(problem)?;
            self.spend_on_fonts(pdf, &stream)?;
            Rc::new(read_drawing(pdf, &content, &stream)?)
        } else {
            Rc::default()
        };
        self.forms.insert(form, Rc::clone(&drawing));
        Ok(drawing)
    }

    fn spend_on_fonts(&mut self, pdf: &PdfDocument, owner: &Object) -> Result<(), EvidenceProblem> {
        let named = match entry(pdf, owner, "Resources")? {
            Some(resources) => entry(pdf, &resources, "Font")?,
            None => None,
        };
        let fonts = named.as_ref().and_then(Object::as_dict);
        for font in fonts.into_iter().flat_map(HashMap::values) {
            let is_read_already = font
                .as_reference()
                .is_some_and(|reference| !self.fonts.insert(reference));
            if !is_read_already {
                self.check_time()?;
                take(&mut self.font_bytes_left, COST_OF_A_FONT)?;
                take_all_of(&mut self.font_bytes_left, pdf, font)?;
            }
        }
        Ok(())
    }

    fn spend_on_annotations(
        &mut self,
        pdf: &PdfDocument,
        page: &Object,
    ) -> Result<Vec<ObjectRef>, EvidenceProblem> {
        let annotations = entry(pdf, page, "Annots")?;
        let annotations = annotations.as_ref().and_then(Object::as_array);
        if annotations.is_some_and(|annotations| annotations.len() > MAX_ANNOTATIONS_ON_A_PAGE) {
            return Err(EvidenceProblem::TooMuchText);
        }
        let mut appearances = Vec::new();
        for annotation in annotations.into_iter().flatten() {
            self.check_time()?;
            let Ok(annotation) = pdf.resolve_object(annotation) else {
                continue;
            };
            appearances.extend(normal_appearances(pdf, &annotation)?);
            let mut field = Some(annotation);
            for _ in 0..MAX_FIELD_DEPTH {
                let Some(part) = field else { break };
                take_all_of(&mut self.work_left_on_the_page, pdf, &part)?;
                field = entry(pdf, &part, "Parent")?;
            }
        }
        Ok(appearances)
    }
}

fn normal_appearances(
    pdf: &PdfDocument,
    annotation: &Object,
) -> Result<Vec<ObjectRef>, EvidenceProblem> {
    let Some(appearances) = entry(pdf, annotation, "AP")? else {
        return Ok(Vec::new());
    };
    let normal = appearances
        .as_dict()
        .and_then(|appearances| appearances.get("N"));
    Ok(match normal {
        Some(Object::Reference(appearance)) => vec![*appearance],
        Some(Object::Dictionary(states)) => {
            states.values().filter_map(Object::as_reference).collect()
        }
        _ => Vec::new(),
    })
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
