mod support;

use std::iter::repeat_n;
use std::time::{Duration, Instant};

use pdf_oxide::editor::{
    DocumentEditor, EncryptionAlgorithm, EncryptionConfig, Permissions, SaveOptions,
};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str};
use support::statement_pdf;
use syncengine_application::{EvidenceProblem, EvidenceReader, StatementEvidence};
use syncengine_pdf_statements::PdfStatementReader;

const FONT: Name<'static> = Name(b"F1");
const FORM: Name<'static> = Name(b"X");
const ALGORITHMS: [EncryptionAlgorithm; 4] = [
    EncryptionAlgorithm::Rc4_40,
    EncryptionAlgorithm::Rc4_128,
    EncryptionAlgorithm::Aes128,
    EncryptionAlgorithm::Aes256,
];
const STATEMENT: &str = "\
Statement period: Nov 15, 2026 – Dec 14, 2026
Previous balance|New balance|Minimum payment
$100.00|$184.75|$10.00
Nov 16|Nov 17|SYNTHETIC GROCER|$84.75";

fn read(pdf: &[u8]) -> Result<StatementEvidence, EvidenceProblem> {
    PdfStatementReader.read_evidence(pdf)
}

fn problem(pdf: &[u8]) -> Option<EvidenceProblem> {
    read(pdf).err()
}

fn closing_cents(pdf: &[u8]) -> Option<i64> {
    let evidence = read(pdf).unwrap();
    evidence.closing_balance.found().map(|owed| owed.cents())
}

fn drawing_pdf(content: &[u8], filter: Option<Filter>, forms: &[Vec<u8>]) -> Vec<u8> {
    repeated_drawing_pdf(1, content, filter, forms)
}

fn repeated_drawing_pdf(
    times: usize,
    content: &[u8],
    filter: Option<Filter>,
    forms: &[Vec<u8>],
) -> Vec<u8> {
    let (catalog, tree, font, page_id, content_id) = (
        Ref::new(1),
        Ref::new(2),
        Ref::new(3),
        Ref::new(4),
        Ref::new(5),
    );
    let form_ids: Vec<Ref> = (6..).map(Ref::new).take(forms.len()).collect();
    let area = Rect::new(0.0, 0.0, 612.0, 792.0);
    let mut pdf = Pdf::new();
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree).kids([page_id]).count(1);
    pdf.type1_font(font).base_font(Name(b"Helvetica"));
    let mut page = pdf.page(page_id);
    page.media_box(area).parent(tree);
    if times == 1 {
        page.contents(content_id);
    } else {
        page.contents_array(repeat_n(content_id, times));
    }
    let mut resources = page.resources();
    resources.fonts().pair(FONT, font);
    resources
        .x_objects()
        .pairs(form_ids.first().map(|form| (FORM, *form)));
    resources.finish();
    page.finish();
    let mut stream = pdf.stream(content_id, content);
    if let Some(filter) = filter {
        stream.filter(filter);
    }
    stream.finish();
    for (index, form) in forms.iter().enumerate() {
        let drawn_inside = form_ids.get(index + 1).unwrap_or(&form_ids[index]);
        let mut object = pdf.form_xobject(form_ids[index], form);
        object.bbox(area);
        let mut resources = object.resources();
        resources.fonts().pair(FONT, font);
        resources.x_objects().pair(FORM, *drawn_inside);
    }
    pdf.finish()
}

fn show(content: &mut Content, x: f32, y: f32, text: &str) {
    show_in_size(content, 10.0, x, y, text);
}

fn show_in_size(content: &mut Content, size: f32, x: f32, y: f32, text: &str) {
    content.begin_text();
    content.set_font(FONT, size);
    content.next_line(x, y);
    content.show(Str(text.as_bytes()));
    content.end_text();
}

fn protected(user_password: &str, algorithm: EncryptionAlgorithm) -> Vec<u8> {
    DocumentEditor::from_bytes(statement_pdf(&[STATEMENT]))
        .unwrap()
        .save_to_bytes_with_options(SaveOptions::with_encryption(EncryptionConfig {
            user_password: user_password.to_owned(),
            owner_password: "owner".to_owned(),
            algorithm,
            permissions: Permissions::read_only(),
            encrypt_metadata: true,
        }))
        .unwrap()
}

#[test]
fn a_file_over_the_size_limit_is_refused() {
    let mut pdf = statement_pdf(&[STATEMENT]);
    pdf.resize(20 * 1024 * 1024 + 1, b' ');

    assert_eq!(problem(&pdf), Some(EvidenceProblem::TooLarge));
}

#[test]
fn a_file_over_the_page_limit_is_refused() {
    let most = [STATEMENT; 100];
    let too_many = [STATEMENT; 101];

    assert_eq!(closing_cents(&statement_pdf(&most)), Some(184_75));
    assert_eq!(
        problem(&statement_pdf(&too_many)),
        Some(EvidenceProblem::TooManyPages)
    );
}

#[test]
fn a_page_with_too_many_words_is_refused() {
    let mut content = Content::new();
    for line in 0..51_u16 {
        let y = 700.0 - f32::from(line) * 10.0;
        show_in_size(&mut content, 2.0, 40.0, y, &"ab ".repeat(200));
    }

    assert_eq!(
        problem(&drawing_pdf(&content.finish(), None, &[])),
        Some(EvidenceProblem::TooMuchText)
    );
}

#[test]
fn a_page_with_too_much_spacing_between_letters_is_refused() {
    let spacing = |count: usize| {
        let mut content = Content::new();
        show(&mut content, 40.0, 700.0, "Credit limit $5,000.00");
        show(&mut content, 40.0, 680.0, "New balance $184.75");
        let spaced = format!("BT /F1 10 Tf [{}] TJ ET", "0 ".repeat(count));
        let content = [&*content.finish(), b"\n", spaced.as_bytes()].concat();
        drawing_pdf(&content, None, &[])
    };

    assert_eq!(closing_cents(&spacing(400_000)), Some(184_75));
    assert_eq!(
        problem(&spacing(500_000)),
        Some(EvidenceProblem::TooMuchText)
    );
}

#[test]
fn a_small_file_that_unpacks_to_a_huge_page_is_refused() {
    let runs_of_128_spaces = 5 * 1024 * 1024 / 128;
    let mut packed = [129, b' '].repeat(runs_of_128_spaces);
    packed.push(128);

    assert_eq!(
        problem(&drawing_pdf(&packed, Some(Filter::RunLengthDecode), &[])),
        Some(EvidenceProblem::TooMuchText)
    );
}

#[test]
fn a_page_that_repeats_its_text_is_read_until_it_is_huge() {
    let mut content = Content::new();
    show(&mut content, 40.0, 700.0, "Credit limit $5,000.00");
    show(&mut content, 40.0, 680.0, "New balance $184.75");
    let mut content = content.finish().to_vec();
    let page = |content: &[u8]| repeated_drawing_pdf(2, content, None, &[]);

    assert_eq!(closing_cents(&page(&content)), Some(184_75));
    content.resize(3 * 1024 * 1024, b' ');
    assert_eq!(problem(&page(&content)), Some(EvidenceProblem::TooMuchText));
}

#[test]
fn a_page_that_repeats_a_broken_part_is_refused_right_away() {
    let mut broken = vec![b' '; 1024 * 1024];
    broken.extend(b"z>");
    let pdf = repeated_drawing_pdf(1_200, &broken, Some(Filter::AsciiHexDecode), &[]);
    let started = Instant::now();

    assert_eq!(problem(&pdf), Some(EvidenceProblem::Damaged));
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn drawings_that_multiply_through_nesting_are_refused() {
    let draws_the_next_ten_times = b"/X Do ".repeat(10);
    let mut content = Content::new();
    show(&mut content, 40.0, 700.0, "x");
    let mut forms = vec![draws_the_next_ten_times; 12];
    forms.push(content.finish().to_vec());

    assert_eq!(
        problem(&drawing_pdf(b"/X Do", None, &forms)),
        Some(EvidenceProblem::TooMuchText)
    );
}

#[test]
fn a_large_drawing_is_only_repeated_until_the_page_is_huge() {
    let mut content = Content::new();
    show(&mut content, 40.0, 700.0, "Credit limit $5,000.00");
    show(&mut content, 40.0, 680.0, "New balance $184.75");
    let mut drawing = content.finish().to_vec();
    drawing.resize(3 * 1024 * 1024 / 2, b' ');
    let draw = |times: usize| drawing_pdf(&b"/X Do ".repeat(times), None, &[drawing.clone()]);

    assert_eq!(closing_cents(&draw(2)), Some(184_75));
    assert_eq!(problem(&draw(3)), Some(EvidenceProblem::TooMuchText));
}

#[test]
fn large_pages_are_read_until_the_document_is_huge() {
    let large_page = drawing_pdf(&b" ".repeat(3 * 1024 * 1024), None, &[]);
    let with_large_pages = |count: usize| {
        let mut pdf = DocumentEditor::from_bytes(statement_pdf(&[STATEMENT])).unwrap();
        for _ in 0..count {
            pdf.merge_from_bytes(&large_page).unwrap();
        }
        pdf.save_to_bytes().unwrap()
    };

    assert_eq!(closing_cents(&with_large_pages(5)), Some(184_75));
    assert_eq!(
        problem(&with_large_pages(6)),
        Some(EvidenceProblem::TooMuchText)
    );
}

#[test]
fn a_drawing_that_contains_itself_is_refused() {
    assert_eq!(
        problem(&drawing_pdf(b"/X Do", None, &[b"/X Do /X Do".to_vec()])),
        Some(EvidenceProblem::TooMuchText)
    );
}

#[test]
fn text_inside_a_reused_drawing_is_read() {
    let mut content = Content::new();
    show(&mut content, 40.0, 700.0, "Credit limit $5,000.00");
    show(&mut content, 40.0, 680.0, "New balance $184.75");

    assert_eq!(
        closing_cents(&drawing_pdf(b"/X Do", None, &[content.finish().to_vec()])),
        Some(184_75)
    );
}

#[test]
fn text_a_reader_cannot_see_is_ignored() {
    let mut content = Content::new();
    show(&mut content, 40.0, 700.0, "Credit limit $5,000.00");
    show(&mut content, 40.0, 680.0, "New balance $184.75");
    let mut hidden = Content::new();
    show(&mut hidden, 40.0, 660.0, "New balance $999.99");
    let hidden = [b"\n3 Tr ".as_slice(), &hidden.finish()].concat();

    assert_eq!(
        closing_cents(&drawing_pdf(
            &[content.finish().to_vec(), hidden].concat(),
            None,
            &[]
        )),
        Some(184_75)
    );
}

#[test]
fn a_pdf_that_needs_a_password_is_refused() {
    for algorithm in ALGORITHMS {
        assert_eq!(
            problem(&protected("user", algorithm)),
            Some(EvidenceProblem::PasswordProtected),
            "{algorithm:?}"
        );
    }
}

#[test]
fn a_pdf_that_opens_without_a_password_is_read() {
    for algorithm in ALGORITHMS {
        assert_eq!(
            closing_cents(&protected("", algorithm)),
            Some(184_75),
            "{algorithm:?}"
        );
    }
}

#[test]
fn a_pdf_without_text_is_refused() {
    assert_eq!(
        problem(&statement_pdf(&[""])),
        Some(EvidenceProblem::NoReadableText)
    );
}

#[test]
fn a_file_that_is_not_a_pdf_inside_is_damaged() {
    for bytes in [b"".as_slice(), b"%PDF-1.7\n", b"%PDF-1.7\n\x00\xff garbage"] {
        assert_eq!(problem(bytes), Some(EvidenceProblem::Damaged));
    }
}

#[test]
fn a_file_cut_short_anywhere_is_refused() {
    let pdf = statement_pdf(&[STATEMENT]);
    let end_marker = pdf.len() - b"%%EOF".len();

    for length in (0..end_marker).step_by(7) {
        assert!(read(&pdf[..length]).is_err(), "cut at {length}");
    }
}

#[test]
fn a_page_that_unpacks_only_in_part_is_refused() {
    let options = SaveOptions {
        compress: true,
        ..SaveOptions::full_rewrite()
    };
    let mut pdf = DocumentEditor::from_bytes(statement_pdf(&[STATEMENT]))
        .unwrap()
        .save_to_bytes_with_options(options)
        .unwrap();
    assert_eq!(closing_cents(&pdf), Some(184_75));
    let packed = pdf
        .windows(b"stream\n".len())
        .position(|bytes| bytes == b"stream\n")
        .unwrap();
    for byte in &mut pdf[packed + 120..packed + 130] {
        *byte ^= 0xff;
    }

    assert!(read(&pdf).is_err());
}

#[test]
fn a_changed_byte_never_stops_the_program() {
    let pdf = statement_pdf(&[STATEMENT]);

    for position in (0..pdf.len()).step_by(3) {
        let mut changed = pdf.clone();
        changed[position] ^= 0x15;
        drop(read(&changed));
    }
}
