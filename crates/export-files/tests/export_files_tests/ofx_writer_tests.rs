use ofx_kit::types::TransactionType;
use statementproof_application::ExportFormat::Ofx;
use statementproof_application::PostedTransaction;
use statementproof_domain::{Currency, Money};

use crate::made_up::{named, purchase as accented_purchase, write_text};

const LONG_NAME: &str = "REFUND FROM A SHOP WITH A RATHER LONG NAME";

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
<ACCTID>XXXX0234</ACCTID>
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
<BALAMT>-1233.98</BALAMT>
<DTASOF>20260331120000</DTASOF>
</LEDGERBAL>
</CCSTMTRS>
</CCSTMTTRNRS>
</CREDITCARDMSGSRSV1>
</OFX>
"#;

fn purchase(description: &str) -> PostedTransaction {
    PostedTransaction {
        description: description.to_owned(),
        bank_id: Some("bank-1".to_owned()),
        ..accented_purchase()
    }
}

fn refund(cents: i64) -> PostedTransaction {
    PostedTransaction {
        amount: Money::from_cents(cents, Currency::Cad),
        ..named(LONG_NAME)
    }
}

#[test]
fn a_statement_is_written_as_a_credit_card_ofx_file() {
    assert_eq!(
        write_text(Ofx, &[purchase("SYNTHETIC B&B <NORTH>"), named(LONG_NAME)]),
        EXPECTED
    );
}

#[test]
fn a_name_is_never_cut_inside_a_character_or_left_with_a_space() {
    let accents = write_text(Ofx, &[named("ÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉ")]);
    assert!(accents.contains(&format!("<NAME>{}</NAME>", "É".repeat(32))));
    let space_at_the_cut = write_text(Ofx, &[named("SYNTHETIC GROCER ON THE CORNERS OF MAIN")]);
    assert!(space_at_the_cut.contains("<NAME>SYNTHETIC GROCER ON THE CORNERS</NAME>"));
}

#[test]
fn an_amount_of_zero_has_no_sign() {
    assert!(write_text(Ofx, &[refund(0)]).contains("<TRNAMT>0.00</TRNAMT>"));
}

#[test]
fn a_balance_in_the_customers_favour_is_positive() {
    assert!(write_text(Ofx, &[refund(15_000)]).contains("<BALAMT>150.00</BALAMT>"));
}

#[test]
fn an_ofx_library_by_someone_else_reads_the_same_statement() {
    let second = PostedTransaction {
        bank_id: Some("bank-2".to_owned()),
        ..refund(7)
    };
    let file = write_text(Ofx, &[purchase("SYNTHETIC CAFE"), second]);

    let document = ofx_kit::parse(&file).unwrap();

    let statement = document.credit_card().unwrap().statement_responses()[0]
        .response()
        .unwrap();
    assert_eq!(
        statement.credit_card_account().account_id().as_str(),
        "XXXX0234"
    );
    assert_eq!(statement.currency_default().as_str(), "CAD");
    let balance = statement.ledger_balance().unwrap();
    assert_eq!(balance.amount().to_string(), "-1233.98");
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
