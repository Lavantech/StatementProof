#[path = "../../application/tests/support/agreeing_pair.rs"]
mod agreeing_pair;

use agreeing_pair::{Entry, agreeing_pair, march};
use ofx_kit::types::TransactionType;
use statementproof_application::{ExportWriter, MissingPostingDates, VerifiedStatement};
use statementproof_domain::EntryDates::{Both, Posted};
use statementproof_ofx_export::OfxWriter;

const EXPECTED: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<?OFX OFXHEADER="200" VERSION="211" SECURITY="NONE" OLDFILEUID="NONE" NEWFILEUID="NONE"?>
<OFX>
<SIGNONMSGSRSV1>
<SONRS>
<STATUS>
<CODE>0</CODE>
<SEVERITY>INFO</SEVERITY>
</STATUS>
<DTSERVER>20260331120000</DTSERVER>
<LANGUAGE>ENG</LANGUAGE>
</SONRS>
</SIGNONMSGSRSV1>
<CREDITCARDMSGSRSV1>
<CCSTMTTRNRS>
<TRNUID>0</TRNUID>
<STATUS>
<CODE>0</CODE>
<SEVERITY>INFO</SEVERITY>
</STATUS>
<CCSTMTRS>
<CURDEF>CAD</CURDEF>
<CCACCTFROM>
<ACCTID>XXXX1234</ACCTID>
</CCACCTFROM>
<BANKTRANLIST>
<DTSTART>20260301120000</DTSTART>
<DTEND>20260331120000</DTEND>
<STMTTRN>
<TRNTYPE>DEBIT</TRNTYPE>
<DTPOSTED>20260305120000</DTPOSTED>
<DTUSER>20260304120000</DTUSER>
<TRNAMT>-1234.05</TRNAMT>
<FITID>bank-1</FITID>
<NAME>SYNTHETIC B&amp;B &lt;NORTH&gt;</NAME>
</STMTTRN>
<STMTTRN>
<TRNTYPE>CREDIT</TRNTYPE>
<DTPOSTED>20260309120000</DTPOSTED>
<TRNAMT>0.07</TRNAMT>
<NAME>REFUND FROM A SHOP WITH A RATHER</NAME>
<MEMO>REFUND FROM A SHOP WITH A RATHER LONG NAME</MEMO>
</STMTTRN>
</BANKTRANLIST>
<LEDGERBAL>
<BALAMT>-1333.98</BALAMT>
<DTASOF>20260331120000</DTASOF>
</LEDGERBAL>
</CCSTMTRS>
</CCSTMTTRNRS>
</CREDITCARDMSGSRSV1>
</OFX>
"#;

fn write(entries: &[Entry]) -> String {
    let (statement, evidence) = agreeing_pair(entries);
    let verified =
        VerifiedStatement::verify(&statement, &evidence, MissingPostingDates::BlockExport);
    String::from_utf8(OfxWriter.write(&verified.unwrap().export_everything())).unwrap()
}

fn purchase(id: Option<&'static str>) -> Entry {
    Entry {
        id,
        dates: Both {
            transacted: march(4),
            posted: march(5),
        },
        description: "SYNTHETIC B&B <NORTH>",
        cents: -123_405,
    }
}

fn refund(id: Option<&'static str>) -> Entry {
    Entry {
        id,
        dates: Posted(march(9)),
        description: "REFUND FROM A SHOP WITH A RATHER LONG NAME",
        cents: 7,
    }
}

#[test]
fn a_statement_is_written_as_a_credit_card_ofx_file() {
    assert_eq!(write(&[purchase(Some("bank-1")), refund(None)]), EXPECTED);
    assert_eq!(OfxWriter.file_extension(), "ofx");
}

#[test]
fn a_name_is_never_cut_inside_a_character_or_left_with_a_space() {
    let named = |description| Entry {
        description,
        ..refund(None)
    };

    let accents = write(&[named("ÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉ")]);
    assert!(accents.contains(&format!("<NAME>{}</NAME>", "É".repeat(32))));
    let space_at_the_cut = write(&[named("SYNTHETIC GROCER ON THE CORNERS OF MAIN")]);
    assert!(space_at_the_cut.contains("<NAME>SYNTHETIC GROCER ON THE CORNERS</NAME>"));
}

#[test]
fn an_amount_of_zero_has_no_sign() {
    let waived_fee = Entry {
        cents: 0,
        ..refund(None)
    };

    assert!(write(&[waived_fee]).contains("<TRNAMT>0.00</TRNAMT>"));
}

#[test]
fn a_balance_in_the_customers_favour_is_positive() {
    let overpaid = Entry {
        cents: 15_000,
        ..refund(None)
    };

    assert!(write(&[overpaid]).contains("<BALAMT>50.00</BALAMT>"));
}

#[test]
fn an_ofx_library_by_someone_else_reads_the_same_statement() {
    let plain_name = Entry {
        description: "SYNTHETIC CAFE",
        ..purchase(Some("bank-1"))
    };
    let file = write(&[plain_name, refund(Some("bank-2"))]);

    let document = ofx_kit::parse(&file).unwrap();

    let statement = document.credit_card().unwrap().statement_responses()[0]
        .response()
        .unwrap();
    assert_eq!(
        statement.credit_card_account().account_id().as_str(),
        "XXXX1234"
    );
    assert_eq!(statement.currency_default().as_str(), "CAD");
    let balance = statement.ledger_balance().unwrap();
    assert_eq!(balance.amount().to_string(), "-1333.98");
    let transactions = statement.transaction_list().unwrap().transactions();
    let read: Vec<(TransactionType, String, &str, &str)> = transactions
        .iter()
        .map(|transaction| {
            (
                transaction.transaction_type(),
                transaction.amount().to_string(),
                transaction.fit_id().as_str(),
                transaction.name().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                TransactionType::Debit,
                "-1234.05".to_owned(),
                "bank-1",
                "SYNTHETIC CAFE"
            ),
            (
                TransactionType::Credit,
                "0.07".to_owned(),
                "bank-2",
                "REFUND FROM A SHOP WITH A RATHER"
            ),
        ]
    );
}
