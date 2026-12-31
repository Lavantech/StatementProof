use statementproof_application::{
    EvidenceReader, ProposalReader, ProposedPages, ProposedTransaction,
};
use statementproof_domain::TransactionKind::{
    self, CashAdvance, Fee, Interest, OtherCharge, OtherCredit, Payment, Purchase, Refund,
};
use statementproof_domain::{Currency, ForeignDetails};
use statementproof_made_up_statements::draw_pages;
use statementproof_pdf_statements::PdfStatementReader;

const ABOVE: &str = "\
Statement period: Nov 15, 2026 – Dec 14, 2026
Your credit limit is unchanged
Trans date|Type|Description|Amount";
const FIRST_LINE: usize = 4;

fn kind_on(printed: &str, lines: usize, read: TransactionKind) -> TransactionKind {
    let page = format!("{ABOVE}\n{printed}");
    let evidence = PdfStatementReader
        .read_evidence(&draw_pages(&[&page]))
        .unwrap();
    let proposal = ProposedTransaction {
        first_line: FIRST_LINE,
        last_line: FIRST_LINE + lines - 1,
        transaction_date: Some("Nov 16".to_owned()),
        posting_date: None,
        kind: read,
        description: "SYNTHETIC SHOP".to_owned(),
        category: None,
        amount: "$84.75".to_owned(),
        foreign: ForeignDetails::default(),
    };
    let proposals = ProposedPages::from([(1, vec![proposal])]);
    let rows = PdfStatementReader.read_proposals(&evidence, Currency::Cad, &proposals);
    rows[0].outcome.as_ref().unwrap().kind
}

fn kind_printed_as(printed: &str, read: TransactionKind) -> TransactionKind {
    kind_on(&format!("Nov 16|{printed}|SYNTHETIC SHOP|$84.75"), 1, read)
}

#[test]
fn a_printed_type_counts_more_than_what_the_assistant_says() {
    for (printed, read, kind) in [
        ("Purchase", OtherCharge, Purchase),
        ("PURCHASE", Fee, Purchase),
        ("Cash advance", Purchase, CashAdvance),
        ("CASH ADVANCE", Purchase, CashAdvance),
        ("Interest", Purchase, Interest),
        ("Fee", Purchase, Fee),
        ("Payment", Refund, Payment),
        ("Refund", OtherCredit, Refund),
    ] {
        assert_eq!(kind_printed_as(printed, read), kind, "{printed}");
    }
}

#[test]
fn a_printed_type_never_turns_the_direction() {
    assert_eq!(kind_printed_as("Purchase", Refund), Refund);
    assert_eq!(kind_printed_as("Payment", Purchase), Purchase);
}

#[test]
fn only_a_whole_column_is_a_type() {
    for printed in ["Purchase protection", "Late fee", "W1", "Cash", "Purchases"] {
        assert_eq!(kind_printed_as(printed, OtherCharge), OtherCharge);
    }
}

#[test]
fn only_the_lines_of_the_transaction_name_its_type() {
    let printed = "Nov 16|SYNTHETIC SHOP|$84.75\nCash advance\nNov 17|Fee|SHOP|$1.00";

    assert_eq!(kind_on(printed, 1, Purchase), Purchase);
    assert_eq!(kind_on(printed, 2, Purchase), CashAdvance);
}

#[test]
fn two_different_types_on_one_transaction_leave_it_to_the_assistant() {
    let line = |second| format!("Nov 16|Purchase|SYNTHETIC SHOP|{second}|$84.75");

    assert_eq!(kind_on(&line("Fee"), 1, OtherCharge), OtherCharge);
    assert_eq!(kind_on(&line("Purchase"), 1, OtherCharge), Purchase);
    assert_eq!(kind_on(&line("Payment"), 1, OtherCharge), Purchase);
}
