use pdf_writer::{Content, Filter, Name, Pdf, Rect, Ref};

const PICTURE: Name<'static> = Name(b"S");
const LETTER_PAPER: (f32, f32) = (612.0, 792.0);
const LONGEST_RUN: usize = 128;
const END_OF_THE_RUNS: u8 = 128;

#[derive(Clone)]
pub struct Scan {
    pub width: u16,
    pub height: u16,
    pub gray: Vec<u8>,
    pub page_turned_by: i32,
    pub sheet: [f32; 4],
    pub placed: [f32; 6],
}

impl Scan {
    #[must_use]
    pub fn blank(width: u16, height: u16) -> Self {
        let (across, up) = LETTER_PAPER;
        let pixels = usize::from(width).saturating_mul(height.into());
        Self {
            width,
            height,
            gray: vec![u8::MAX; pixels],
            page_turned_by: 0,
            sheet: [0.0, 0.0, across, up],
            placed: [across, 0.0, 0.0, up, 0.0, 0.0],
        }
    }
}

#[must_use]
pub fn draw_scans(scans: &[Scan]) -> Vec<u8> {
    let (catalog, tree) = (Ref::new(1), Ref::new(2));
    let mut free = (3..).map(Ref::new);
    let ids: Vec<(Ref, Ref, Ref)> = scans
        .iter()
        .filter_map(|_| Some((free.next()?, free.next()?, free.next()?)))
        .collect();
    let mut pdf = Pdf::new();
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree)
        .kids(ids.iter().map(|(page, _, _)| *page))
        .count(i32::try_from(scans.len()).unwrap_or(i32::MAX));
    for (scan, (page_id, content_id, picture_id)) in scans.iter().zip(ids) {
        let [left, bottom, right, top] = scan.sheet;
        let mut page = pdf.page(page_id);
        page.media_box(Rect::new(left, bottom, right, top));
        page.parent(tree).contents(content_id);
        page.rotate(scan.page_turned_by);
        page.resources().x_objects().pair(PICTURE, picture_id);
        drop(page);
        let mut content = Content::new();
        content.transform(scan.placed).x_object(PICTURE);
        pdf.stream(content_id, &content.finish());
        let runs = as_runs(&scan.gray);
        let mut picture = pdf.image_xobject(picture_id, &runs);
        picture.filter(Filter::RunLengthDecode);
        picture.width(scan.width.into()).height(scan.height.into());
        picture.color_space().device_gray();
        picture.bits_per_component(8);
    }
    pdf.finish()
}

fn as_runs(shades: &[u8]) -> Vec<u8> {
    let runs = shades
        .chunk_by(|left, right| left == right)
        .flat_map(|same| same.chunks(LONGEST_RUN));
    let encoded = runs.flat_map(|run| {
        let shade = run.first().copied().unwrap_or_default();
        let length = u8::try_from(run.len()).unwrap_or_default();
        [1_u8.wrapping_sub(length), shade]
    });
    encoded.chain([END_OF_THE_RUNS]).collect()
}
