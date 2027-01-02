use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};

const FONT: Name<'static> = Name(b"F1");
const FONT_SIZE: f32 = 10.0;
const WIDTH_OF_A_PAGE: f32 = 900.0;
const HEIGHT_OF_A_PAGE: f32 = 792.0;
const TOP: i16 = 750;
const LEFT: u16 = 40;
const LINE_HEIGHT: usize = 14;
const COLUMN_WIDTH: usize = 140;
const BETWEEN_COLUMNS: char = '|';

#[must_use]
pub fn draw_pages(pages: &[impl AsRef<str>]) -> Vec<u8> {
    let (catalog, tree, font) = (Ref::new(1), Ref::new(2), Ref::new(3));
    let page_ids = (4..).step_by(2).map(Ref::new);
    let content_ids = (5..).step_by(2).map(Ref::new);
    let ids: Vec<(Ref, Ref)> = page_ids.zip(content_ids).take(pages.len()).collect();
    let mut pdf = Pdf::new();
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree)
        .kids(ids.iter().map(|(page, _)| *page))
        .count(i32::try_from(pages.len()).unwrap_or(i32::MAX));
    pdf.type1_font(font)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    for (text, (page_id, content_id)) in pages.iter().zip(&ids) {
        let mut page = pdf.page(*page_id);
        page.media_box(Rect::new(0.0, 0.0, WIDTH_OF_A_PAGE, HEIGHT_OF_A_PAGE));
        page.parent(tree);
        page.contents(*content_id);
        page.resources().fonts().pair(FONT, font);
        page.finish();
        pdf.stream(*content_id, &draw(text.as_ref()));
    }
    pdf.finish()
}

fn draw(text: &str) -> Vec<u8> {
    let mut content = Content::new();
    let heights = (i16::MIN..=TOP).rev().step_by(LINE_HEIGHT);
    for (line, height) in text.lines().zip(heights) {
        let places = (LEFT..).step_by(COLUMN_WIDTH);
        for (column, place) in line.split(BETWEEN_COLUMNS).zip(places) {
            content.begin_text();
            content.set_font(FONT, FONT_SIZE);
            content.next_line(place.into(), height.into());
            content.show(Str(&windows_1252(column)));
            content.end_text();
        }
    }
    content.finish().to_vec()
}

fn windows_1252(text: &str) -> Vec<u8> {
    text.chars()
        .map(|character| match character {
            '–' => 0x96,
            '•' => 0x95,
            _ => u8::try_from(character).unwrap_or(b'?'),
        })
        .collect()
}
