use statementproof_application::ExportFormat::Ofx;
use statementproof_application::{
    ExportFiles, ExportedContents, ExportedStatement, ExportedTransaction, PostedTransaction,
};
use statementproof_domain::{ForeignDetails, TransactionKind};
use statementproof_export_files::OfxCsvXlsx;

use crate::made_up::{detailed_purchase, foreign, march, named, purchase, write_text};

fn file() -> String {
    let long_name = PostedTransaction {
        description: "SYNTHETIC B&B <NORTH> WITH A LONG NAME".to_owned(),
        bank_id: Some("bank-1".to_owned()),
        ..purchase()
    };
    write_text(Ofx, &[long_name, named("REFUND")])
}

fn read(file: &str) -> Option<ExportedStatement> {
    match OfxCsvXlsx.read(Ofx, file.as_bytes())? {
        ExportedContents::Statement(statement) => Some(statement),
        ExportedContents::Rows(_) => panic!("an OFX file holds a statement"),
    }
}

fn contents() -> ExportedStatement {
    ExportedStatement {
        account_digits: "0234".to_owned(),
        currency: "CAD".to_owned(),
        first_day: march(1),
        last_day: march(31),
        balance_cents: -123_398,
        balance_date: march(31),
        transactions: vec![
            ExportedTransaction {
                kind: Some(TransactionKind::Purchase),
                category: None,
                posted: march(5),
                transacted: Some(march(4)),
                cents: -123_405,
                description: "SYNTHETIC B&B <NORTH> WITH A LONG NAME".to_owned(),
                bank_id: Some("bank-1".to_owned()),
                foreign: ForeignDetails::default(),
            },
            ExportedTransaction {
                kind: Some(TransactionKind::Refund),
                category: None,
                posted: march(9),
                transacted: None,
                cents: 7,
                description: "REFUND".to_owned(),
                bank_id: None,
                foreign: ForeignDetails::default(),
            },
        ],
    }
}

#[test]
fn a_written_file_reads_back_the_same() {
    assert_eq!(read(&file()), Some(contents()));
}

fn read_first(transaction: PostedTransaction) -> ExportedTransaction {
    let file = write_text(Ofx, &[transaction]);
    read(&file).unwrap().transactions.remove(0)
}

#[test]
fn foreign_details_read_back_the_same() {
    for amount in [Some("1,002.80"), Some("1 002,80"), None] {
        for currency in [Some("EUR"), Some("U.S. DOLLAR"), Some("€"), None] {
            for rate in [Some("1.23060"), Some(".81261"), None] {
                for name in ["SHOP", "SYNTHETIC B&B <NORTH> WITH A LONG NAME"] {
                    let transaction = PostedTransaction {
                        description: name.to_owned(),
                        foreign: foreign([amount, currency, rate]),
                        ..purchase()
                    };
                    let read = read_first(transaction.clone());
                    assert!(read.foreign == transaction.foreign, "{read:?}");
                    assert_eq!(read.description, name);
                }
            }
        }
    }
}

#[test]
fn a_category_reads_back_the_same() {
    for category in ["TRAVEL", "FOOD | DINING", "Foreign travel", "R&D"] {
        for details in [[None; 3], [Some("20.00"), Some("USD"), Some("1.5")]] {
            for name in ["Cat", "Category", "SYNTHETIC B&B <NORTH> WITH A LONG NAME"] {
                let read = read_first(PostedTransaction {
                    category: Some(category.to_owned()),
                    foreign: foreign(details),
                    ..named(name)
                });
                assert_eq!(read.category.as_deref(), Some(category));
                assert_eq!(read.description, name);
                assert!(read.foreign == foreign(details), "{name}, {category}");
            }
        }
    }
}

#[test]
fn a_name_that_looks_like_a_note_is_still_a_name() {
    for name in [
        "Foreign currency conversion fee for a purchase",
        "Foreign amount 20.00 USD, exchange rate 1.5",
        "SYNTHETIC GROCER ON THE CORNER | NORTH",
        "Category management course for a grocer",
        "Foreign",
        "Category TRAVEL",
        "Refund",
        "Refund of a purchase from another shop",
    ] {
        for details in [[None; 3], [Some("20.00"), Some("USD"), Some("1.5")]] {
            for kind in [None, Some(TransactionKind::Refund)] {
                let read = read_first(PostedTransaction {
                    kind,
                    foreign: foreign(details),
                    ..named(name)
                });
                assert_eq!(read.description, name);
                assert_eq!(read.kind, kind);
                assert_eq!(read.category, None);
                assert!(read.foreign == foreign(details), "{name}");
            }
        }
    }
}

#[test]
fn a_file_with_changed_details_never_reads_the_same() {
    let file = write_text(Ofx, &[detailed_purchase()]);
    let original = read(&file);
    assert!(original.is_some());
    for (from, to) in [
        ("<TRNTYPE>DEBIT", "<TRNTYPE>FEE"),
        ("Category TRAVEL", "Category TRAVELS"),
        ("Category TRAVEL, FOOD | ", ""),
        ("amount 1,002.80", "amount 1,002.81"),
        ("80 EUR", "80 USD"),
        ("rate 1.23060", "rate 1.23061"),
        (", exchange rate 1.23060", ""),
        ("<CURRATE>1.23060", "<CURRATE>1.23061"),
        ("<CURSYM>EUR", "<CURSYM>USD"),
        ("<CURSYM>EUR</CURSYM>\n", ""),
        ("ORIGCURRENCY", "CURRENCY"),
    ] {
        let changed = file.replace(from, to);
        assert_ne!(changed, file, "{from}");
        assert!(read(&changed) != original, "{from}");
    }
}

#[test]
fn an_amount_of_zero_reads_back_as_zero() {
    let zero = file().replace("<TRNAMT>0.07", "<TRNAMT>0.00");

    let read = read(&zero).unwrap();

    assert_eq!(read.transactions[1].cents, 0);
}

#[test]
fn a_changed_file_never_reads_the_same() {
    for (from, to) in [
        ("<CURDEF>CAD", "<CURDEF>USD"),
        ("XXXX0234", "XXXX0235"),
        ("<DTSTART>20260301", "<DTSTART>20260302"),
        ("<DTEND>20260331", "<DTEND>20260330"),
        ("<BALAMT>-1233.98", "<BALAMT>1233.98"),
        ("<DTASOF>20260331", "<DTASOF>20260330"),
        ("<DTPOSTED>20260305", "<DTPOSTED>20260306"),
        ("<DTUSER>20260304", "<DTUSER>20260303"),
        ("<TRNAMT>0.07", "<TRNAMT>0.70"),
        ("<FITID>bank-1</FITID>\n", ""),
        ("<NAME>REFUND", "<NAME>REFUNDS"),
        ("LONG NAME | Purchase<", "LONGER NAME | Purchase<"),
    ] {
        let changed = file().replacen(from, to, 1);
        assert_ne!(changed, file(), "{from}");
        let read = read(&changed).unwrap();
        assert!(read != contents(), "{from}");
    }
}

#[test]
fn a_file_with_a_missing_or_impossible_part_is_refused() {
    for (from, to) in [
        ("</OFX>", ""),
        ("CREDITCARDMSGSRSV1", "BANKMSGSRSV1"),
        ("LEDGERBAL", "AVAILBAL"),
        ("<ACCTID>XXXX0234", "<ACCTID>234"),
        ("<TRNTYPE>DEBIT", "<TRNTYPE>CREDIT"),
        ("<TRNTYPE>CREDIT", "<TRNTYPE>OTHER"),
        ("<TRNAMT>-1234.05", "<TRNAMT>-1234.055"),
        ("<TRNAMT>-1234.05", "<TRNAMT>-1,234.05"),
        ("<DTPOSTED>20260305", "<DTPOSTED>20260230"),
        ("<DTUSER>20260304120000", "<DTUSER>today"),
        ("<NAME>SYNTHETIC", "<NAME>OTHER"),
        ("<TRNAMT>0.07</TRNAMT>\n", ""),
        ("<FITID>bank-1</FITID>", "<FITID>\u{1}</FITID>"),
        (
            "<TRNAMT>0.07</TRNAMT>",
            "<TRNAMT>0.07</TRNAMT><TRNAMT>0.07</TRNAMT>",
        ),
    ] {
        let changed = file().replace(from, to);
        assert_ne!(changed, file(), "{from}");
        assert_eq!(read(&changed), None, "{from}");
    }
    assert_eq!(OfxCsvXlsx.read(Ofx, &[0xff]), None);
}
