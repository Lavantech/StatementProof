use statementproof_made_up_statements::draw_pages;

fn drawn(pages: &[&str]) -> String {
    let pdf = draw_pages(pages);
    pdf.iter().copied().map(char::from).collect()
}

#[test]
fn every_page_gets_its_own_text() {
    let pdf = drawn(&["first page", "second page"]);

    assert!(pdf.starts_with("%PDF-"));
    assert!(pdf.contains("/Count 2"));
    assert!(pdf.contains("/Kids [4 0 R 6 0 R]"));
    let first = pdf.find("5 0 obj").unwrap();
    let second = pdf.find("7 0 obj").unwrap();
    assert!(pdf[first..second].contains("(first page) Tj"));
    assert!(pdf[second..].contains("(second page) Tj"));
}

#[test]
fn a_bar_starts_a_column_and_a_line_break_starts_a_line() {
    let pdf = drawn(&["left|right\nbelow"]);

    for (place, text) in [
        ("40 750 Td", "(left) Tj"),
        ("180 750 Td", "(right) Tj"),
        ("40 736 Td", "(below) Tj"),
    ] {
        assert!(pdf.contains(&format!("{place}\n{text}")), "{text}");
    }
}

#[test]
fn dashes_dots_and_accents_are_drawn_and_an_unknown_character_becomes_a_question_mark() {
    let pdf = drawn(&["1–2 • é 猫"]);

    assert!(pdf.contains("<319632209520E9203F> Tj"));
}
