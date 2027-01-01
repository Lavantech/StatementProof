use ofx_kit::aggregates::CurrencyInfo;
use ofx_kit::types::TransactionType;
use statementproof_application::ExportFormat::Ofx;
use statementproof_application::PostedTransaction;
use statementproof_domain::{Currency, Money};

use crate::made_up::{
    foreign, named, purchase as accented_purchase, purchase_abroad, write, write_text,
};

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
<DTEND>20260401120000</DTEND>
<STMTTRN>
<TRNTYPE>POS</TRNTYPE>
<DTPOSTED>20260305120000</DTPOSTED>
<DTUSER>20260304120000</DTUSER>
<TRNAMT>-1234.05</TRNAMT>
<FITID>bank-1</FITID>
<NAME>SYNTHETIC B&amp;B &lt;NORTH&gt;</NAME>
<MEMO>Purchase</MEMO>
</STMTTRN>
<STMTTRN>
<TRNTYPE>POS</TRNTYPE>
<DTPOSTED>20260309120000</DTPOSTED>
<TRNAMT>0.07</TRNAMT>
<NAME>REFUND FROM A SHOP WITH A RATHER</NAME>
<MEMO>REFUND FROM A SHOP WITH A RATHER LONG NAME | Refund</MEMO>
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
fn a_foreign_purchase_says_so_and_names_its_exchange_rate() {
    let written = "<MEMO>Purchase | Foreign amount 1,002.80 EUR, exchange rate 1.23060</MEMO>
<ORIGCURRENCY>
<CURRATE>1.23060</CURRATE>
<CURSYM>EUR</CURSYM>
</ORIGCURRENCY>
</STMTTRN>";

    assert!(write_text(Ofx, &[purchase_abroad()]).contains(written));
}

#[test]
fn a_memo_names_the_full_name_the_type_the_category_and_the_foreign_details() {
    let rate = "Foreign exchange rate 1.5";
    for (name, details, memo) in [
        (
            "SYNTHETIC REFUND",
            [None; 3],
            "Refund | Category TRAVEL".to_owned(),
        ),
        (
            "SYNTHETIC REFUND",
            [None, None, Some("1.5")],
            format!("Refund | Category TRAVEL | {rate}"),
        ),
        (
            LONG_NAME,
            [None; 3],
            format!("{LONG_NAME} | Refund | Category TRAVEL"),
        ),
        (
            LONG_NAME,
            [None, None, Some("1.5")],
            format!("{LONG_NAME} | Refund | Category TRAVEL | {rate}"),
        ),
    ] {
        let refund = PostedTransaction {
            category: Some("TRAVEL".to_owned()),
            foreign: foreign(details),
            ..named(name)
        };
        let file = write_text(Ofx, &[refund]);
        assert!(
            file.contains(&format!("<MEMO>{memo}</MEMO>\n</STMTTRN>")),
            "{file}"
        );
    }
}

#[test]
fn a_note_names_what_is_printed_after_a_name_that_was_cut() {
    for (details, note) in [
        (
            [Some("20.00"), Some("US$"), Some("1.5")],
            "Foreign amount 20.00 US$, exchange rate 1.5",
        ),
        (
            [Some("20.00"), Some("USD"), None],
            "Foreign amount 20.00 USD",
        ),
        (
            [Some("20.00"), None, Some("1.5")],
            "Foreign amount 20.00, exchange rate 1.5",
        ),
        (
            [None, Some("USD"), Some("1.5")],
            "Foreign currency USD, exchange rate 1.5",
        ),
        ([Some("20.00"), None, None], "Foreign amount 20.00"),
        ([None, Some("USD"), None], "Foreign currency USD"),
        ([None, None, Some("1.5")], "Foreign exchange rate 1.5"),
    ] {
        for (name, memo) in [
            ("SYNTHETIC REFUND", format!("Refund | {note}")),
            (LONG_NAME, format!("{LONG_NAME} | Refund | {note}")),
        ] {
            let refund = PostedTransaction {
                foreign: foreign(details),
                ..named(name)
            };
            let file = write_text(Ofx, &[refund]);
            assert!(file.contains(&format!("<MEMO>{memo}</MEMO>\n</STMTTRN>")));
        }
    }
}

#[test]
fn a_rate_is_only_given_to_programs_when_it_leads_to_the_charge() {
    for (details, is_given) in [
        (["1,002.80", "EUR", "1.23060"], true),
        (["1002.80", "EUR", "1.2429"], true),
        (["1002.80", "EUR", "1.2183"], true),
        (["1002.80", "EUR", "1.2430"], false),
        (["1002.80", "EUR", "1.2182"], false),
        (["1002.80", "EUR", ".81261"], false),
        (["1002,80", "EUR", "1,23060"], false),
        (["1002.80", "€", "1.23060"], false),
        (["1002.80", "eur", "1.23060"], false),
        (["1002.80", "EURO", "1.23060"], false),
        (["1002.80", "VND", "1.23060"], true),
        (["1002.80", "RMB", "1.23060"], false),
    ] {
        let abroad = PostedTransaction {
            foreign: foreign(details.map(Some)),
            ..accented_purchase()
        };
        let file = write_text(Ofx, &[abroad]);
        assert_eq!(file.contains("<ORIGCURRENCY>"), is_given, "{details:?}");
        assert!(file.contains(&format!("exchange rate {}<", details[2])));
    }
}

#[test]
fn a_name_is_never_cut_inside_a_character_or_left_with_a_space() {
    let accents = write_text(Ofx, &[named("ÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉ")]);
    assert!(accents.contains(&format!("<NAME>{}</NAME>", "É".repeat(32))));
    let space_at_the_cut = write_text(Ofx, &[named("SYNTHETIC GROCER ON THE CORNERS OF MAIN")]);
    assert!(space_at_the_cut.contains("<NAME>SYNTHETIC GROCER ON THE CORNERS</NAME>"));
}

#[test]
fn a_memo_longer_than_ofx_allows_does_not_fit() {
    let longest = format!(
        "{LONG_NAME}{}",
        "É".repeat(255 - LONG_NAME.len() - " | Refund".len())
    );
    let file = write_text(Ofx, &[named(&longest)]);
    assert!(file.contains(&format!("<MEMO>{longest} | Refund</MEMO>")));
    assert_eq!(write(Ofx, &[named(&format!("{longest}É"))]), None);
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
    let abroad = PostedTransaction {
        foreign: purchase_abroad().foreign,
        ..purchase("SYNTHETIC CAFE")
    };
    let file = write_text(Ofx, &[abroad, second]);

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
    let Some(CurrencyInfo::OrigCurrency { code, rate }) = transactions[0].currency() else {
        panic!("{:?}", transactions[0].currency());
    };
    assert_eq!((code.as_str(), &*rate.to_string()), ("EUR", "1.23060"));
    assert_eq!(transactions[1].currency(), None);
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
                TransactionType::Pos,
                "-1234.05".to_owned(),
                "bank-1",
                "SYNTHETIC CAFE"
            ),
            (
                TransactionType::Pos,
                "0.07".to_owned(),
                "bank-2",
                "REFUND FROM A SHOP WITH A RATHER"
            ),
        ]
    );
}
