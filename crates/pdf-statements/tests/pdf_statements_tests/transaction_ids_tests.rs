use std::collections::BTreeMap;

use statementproof_application::{
    EvidenceReader, ProposalReader, ProposedPages, ProposedTransaction, StatementEvidence,
};
use statementproof_domain::{Currency, ForeignDetails, TransactionKind};
use statementproof_made_up_statements::draw_pages;
use statementproof_pdf_statements::PdfStatementReader;

const SUMMARY: &str = "\
Statement period: Nov 15, 2026 – Dec 14, 2026
Your credit limit is unchanged";
const COLUMNS: &str = "Trans date|Reference number|Description|Amount";
const ID: &str = "74500123";

fn evidence(pages: &[&str]) -> StatementEvidence {
    PdfStatementReader
        .read_evidence(&draw_pages(&[&[SUMMARY], pages].concat()))
        .unwrap()
}

fn ids(page: &str) -> Vec<(usize, String)> {
    let ids = evidence(&[page]).text.transaction_ids;
    ids.into_iter()
        .map(|((page, line), id)| {
            assert_eq!(page, 2);
            (line, id)
        })
        .collect()
}

fn id_under(heading: &str, printed: &str) -> Option<String> {
    let page = format!(
        "Trans date|{heading}|Description|Amount\nNov 16|{printed}|SYNTHETIC GROCER|$84.75"
    );
    let ids: BTreeMap<usize, String> = ids(&page).into_iter().collect();
    ids.get(&2).cloned()
}

fn on_line_two(id: &str) -> Vec<(usize, String)> {
    vec![(2, id.to_owned())]
}

fn grocer(first_line: usize, last_line: usize) -> ProposedTransaction {
    ProposedTransaction {
        category: None,
        first_line,
        last_line,
        transaction_date: Some("Nov 16".to_owned()),
        posting_date: None,
        description: "SYNTHETIC GROCER".to_owned(),
        amount: "$84.75".to_owned(),
        kind: TransactionKind::Purchase,
        foreign: ForeignDetails::default(),
    }
}

fn bank_ids(pages: &[&str], proposals: ProposedPages) -> Vec<Option<String>> {
    PdfStatementReader
        .read_proposals(&evidence(pages), Currency::Cad, &proposals)
        .into_iter()
        .map(|row| row.outcome.unwrap().bank_id)
        .collect()
}

#[test]
fn an_id_is_found_under_every_usual_heading() {
    for heading in [
        "Reference number",
        "REFERENCE",
        "Reference #",
        "Ref",
        "Ref. no.",
        "REF.#",
        "Ref #:",
        "Transaction ID",
        "Trans. no.",
        "Transaction reference",
        "Trans. reference number",
    ] {
        assert_eq!(id_under(heading, ID).as_deref(), Some(ID), "{heading}");
    }
}

#[test]
fn an_id_stays_as_it_is_printed() {
    for id in [
        "0074500123",
        "7450 0123 4567",
        "SQ4X9-07B",
        "abc123",
        "74500123456789012345678",
    ] {
        assert_eq!(id_under("Reference number", id).as_deref(), Some(id));
    }
}

#[test]
fn the_column_can_stand_anywhere() {
    for page in [
        "Reference|Trans date|Description|Amount\n74500123|Nov 16|SYNTHETIC GROCER|$84.75",
        "Trans date|Description|Amount|Reference\nNov 16|SYNTHETIC GROCER|$84.75|74500123",
    ] {
        assert_eq!(ids(page), on_line_two(ID), "{page}");
    }
}

#[test]
fn other_text_in_the_column_is_not_an_id() {
    for text in [
        "",
        "$1,184.75",
        "1184.75",
        "SYNTHETIC",
        "SYNTHETIC SHOP 123456",
        "**** 123456",
        "001",
        "12345",
        "1-2-3-4-5",
    ] {
        assert_eq!(id_under("Reference number", text), None, "{text}");
    }
}

#[test]
fn a_number_in_another_column_is_not_an_id() {
    for heading in [
        "Card number",
        "Account number",
        "Phone number",
        "Customer reference",
        "Transaction",
        "Number",
        "Preference",
    ] {
        assert_eq!(id_under(heading, ID), None, "{heading}");
    }
    assert_eq!(
        ids("Trans date|Reference|Shop|Amount\nNov 16||SHOP123456|$84.75"),
        []
    );
}

#[test]
fn a_text_that_reaches_into_the_next_column_is_not_an_id() {
    let too_long = "7450012345678901234567890123";
    for page in [
        format!("Trans date|Reference|Description|Amount\nNov 16|{too_long}||$84.75"),
        format!("Trans date|Shop|Reference|Amount\nNov 16|{too_long}||$84.75"),
    ] {
        assert_eq!(ids(&page), [], "{page}");
    }
}

#[test]
fn a_heading_can_take_two_lines() {
    let page = "\
Trans|Reference|
Date|Number|Description|Amount
Nov 16|74500123|SYNTHETIC GROCER|$84.75
Nov 18|74500124|SYNTHETIC HOTEL|$10.00";

    assert_eq!(ids(page), [(3, ID.to_owned()), (4, "74500124".to_owned())]);
}

#[test]
fn a_column_ends_where_the_next_table_starts() {
    let page = "\
Trans date|Reference|Description|Amount
Nov 16|74500123|SYNTHETIC GROCER|$84.75
Trans date|Shop||Amount
Nov 18|SHOP123456||$10.00";

    assert_eq!(ids(page), on_line_two(ID));
}

#[test]
fn a_transaction_named_like_a_heading_does_not_end_the_column() {
    let page = "\
Trans date|Reference|Description|Amount
Nov 16|74500123|SYNTHETIC GROCER|$84.75
Nov 17|74500124|CAR DETAILS SHOP|$20.00
Nov 18|74500125|SYNTHETIC HOTEL|$10.00";

    let lines: Vec<usize> = ids(page).into_iter().map(|(line, _)| line).collect();
    assert_eq!(lines, [2, 3, 4]);
}

#[test]
fn a_reference_outside_a_table_names_no_column() {
    for label in ["Reference", "Reference|12345678"] {
        let page = format!("{label}\n74500123|SYNTHETIC GROCER|$84.75");

        assert_eq!(ids(&page), [], "{label}");
    }
}

#[test]
fn a_transaction_gets_the_id_on_its_own_lines_and_page() {
    let first = format!("{COLUMNS}\nNov 16|74500123|SYNTHETIC GROCER|$84.75\n|74500124|TORONTO|");
    let second = format!("{COLUMNS}\nNov 16||SYNTHETIC GROCER|$84.75\n|74500125|TORONTO|");
    let proposals = ProposedPages::from([
        (2, vec![grocer(2, 2), grocer(2, 3)]),
        (3, vec![grocer(2, 2), grocer(2, 3), grocer(1, usize::MAX)]),
    ]);

    let id = |id: &str| Some(id.to_owned());
    assert_eq!(
        bank_ids(&[&first, &second], proposals),
        [id(ID), None, None, id("74500125"), id("74500125")]
    );
}

#[test]
fn an_id_never_shows_up_in_debug_output() {
    let text = evidence(&[&format!("{COLUMNS}\nNov 16|74500123|SHOP|$84.75")]).text;

    assert_eq!(text.transaction_ids.len(), 1);
    assert!(!format!("{text:?}").contains(ID));
}
