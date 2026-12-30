use statementproof_application::{
    EvidenceReader, Finding, ProposalReader, ProposedPages, ProposedTransaction, StatementFact,
    TransactionProposer, reconcile,
};
use statementproof_domain::Currency;
use statementproof_pdf_drawing::draw_pages;
use statementproof_pdf_statements::PdfStatementReader;

use crate::careful_reader::CarefulReader;

const PDF: &str = "\
Statement period: Nov 15, 2026 – Dec 14, 2026
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
$100.00|$1,184.75|$10.00
Trans date|Post date|Description|Amount (CAD)
Nov 16|Nov 17|SYNTHETIC GROCER|$84.75
Dec 1|Dec 2|SYNTHETIC HOTEL|$1,000.05
Dec 3|Dec 3|Payment – thank you|–$100.05
Dec 13|Dec 14|SYNTHETIC SHOP|$100.00";

fn findings(pdf: &str, change: impl FnOnce(&mut Vec<ProposedTransaction>)) -> Vec<Finding> {
    let evidence = PdfStatementReader
        .read_evidence(&draw_pages(&[pdf]))
        .unwrap();
    let mut answer = CarefulReader.propose(&evidence.text.pages[0]).unwrap();
    change(&mut answer);
    let answer = ProposedPages::from([(1, answer)]);
    let rows = PdfStatementReader.read_proposals(&evidence, Currency::Cad, &answer);
    reconcile(&rows, &evidence).findings
}

#[test]
fn a_right_answer_agrees_with_the_pdf() {
    assert_eq!(findings(PDF, |_| {}), []);
}

#[test]
fn a_row_missing_from_the_answer_is_found_on_the_pdf() {
    assert_eq!(
        findings(PDF, |answer| drop(answer.remove(1))),
        [
            Finding::EntryNotRead { page: 1, line: 7 },
            Finding::BalanceChangeDiffers,
        ]
    );
}

#[test]
fn a_wrong_amount_in_the_answer_is_noticed() {
    let wrong_amount = |answer: &mut Vec<ProposedTransaction>| {
        answer[0].amount = "$84.57".to_owned();
    };

    let findings = findings(PDF, wrong_amount);

    assert!(findings.contains(&Finding::EntryNotRead { page: 1, line: 6 }));
    assert!(findings.contains(&Finding::BalanceChangeDiffers));
}

#[test]
fn a_balance_missing_from_the_pdf_is_noticed() {
    assert_eq!(
        findings(&PDF.replace("New balance", "Rewards"), |_| {}),
        [Finding::NotFound(StatementFact::ClosingBalance)]
    );
}
