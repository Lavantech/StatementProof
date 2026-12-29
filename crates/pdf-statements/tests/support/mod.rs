use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};

const FONT: Name<'static> = Name(b"F1");
const COLUMN_WIDTH: f32 = 140.0;
const LINE_HEIGHT: f32 = 14.0;

pub(crate) fn statement_pdf(pages: &[&str]) -> Vec<u8> {
    let (catalog, tree, font) = (Ref::new(1), Ref::new(2), Ref::new(3));
    let ids: Vec<(Ref, Ref)> = (2..)
        .take(pages.len())
        .map(|n| (Ref::new(2 * n), Ref::new(2 * n + 1)))
        .collect();
    let mut pdf = Pdf::new();
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree)
        .kids(ids.iter().map(|(page, _)| *page))
        .count(i32::try_from(pages.len()).unwrap());
    pdf.type1_font(font)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    for (text, (page_id, content_id)) in pages.iter().zip(&ids) {
        let mut page = pdf.page(*page_id);
        page.media_box(Rect::new(0.0, 0.0, 612.0, 792.0));
        page.parent(tree);
        page.contents(*content_id);
        page.resources().fonts().pair(FONT, font);
        page.finish();
        pdf.stream(*content_id, &draw(text));
    }
    pdf.finish()
}

fn draw(text: &str) -> Vec<u8> {
    let mut content = Content::new();
    let mut y = 750.0;
    for line in text.lines() {
        let mut x = 40.0;
        for column in line.split('|') {
            content.begin_text();
            content.set_font(FONT, 10.0);
            content.next_line(x, y);
            content.show(Str(&windows_1252(column)));
            content.end_text();
            x += COLUMN_WIDTH;
        }
        y -= LINE_HEIGHT;
    }
    content.finish().to_vec()
}

fn windows_1252(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| match c {
            '–' => 0x96,
            '•' => 0x95,
            _ => u8::try_from(c).unwrap(),
        })
        .collect()
}
