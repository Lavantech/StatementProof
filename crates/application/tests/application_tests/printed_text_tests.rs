use std::collections::BTreeMap;

use statementproof_application::{PrintedPage, PrintedText};

#[test]
fn an_id_belongs_to_the_lines_and_the_page_it_is_printed_on() {
    let ids = [((1, 4), "first"), ((2, 3), "second"), ((2, 5), "third")];
    let text = PrintedText {
        transaction_ids: BTreeMap::from(ids.map(|(place, id)| (place, id.to_owned()))),
        ..PrintedText::default()
    };

    for (page, lines, id) in [
        (1, 4..=4, Some("first")),
        (1, 3..=9, Some("first")),
        (1, 5..=9, None),
        (2, 1..=2, None),
        (2, 3..=4, Some("second")),
        (2, 4..=usize::MAX, Some("third")),
        (2, 3..=5, None),
        (3, 1..=9, None),
    ] {
        assert_eq!(text.transaction_id(page, &lines), id, "{page} {lines:?}");
    }
}

#[test]
fn debug_output_shows_the_pages_and_nothing_that_is_printed_on_them() {
    let text = PrintedText {
        pages: vec![PrintedPage {
            number: 3,
            lines: vec!["SYNTHETIC CAFE".to_owned()],
        }],
        transaction_ids: BTreeMap::from([((3, 1), "74500123".to_owned())]),
        ..PrintedText::default()
    };

    assert_eq!(
        format!("{text:?}"),
        "PrintedText { pages: [PrintedPage { number: 3, .. }], .. }"
    );
}
