#[path = "../../application/tests/support/agreeing_pair.rs"]
mod agreeing_pair;

use agreeing_pair::{Entry, agreeing_pair, march};
use statementproof_application::{
    ExportReader, ExportWriter, ExportedStatement, ExportedTransaction, MissingPostingDates,
    UnreadableExport, VerifiedStatement,
};
use statementproof_domain::EntryDates;
use statementproof_ofx_export::{OfxReader, OfxWriter};

fn file() -> String {
    let long_name = Entry {
        id: Some("bank-1"),
        dates: EntryDates::Both {
            transacted: march(4),
            posted: march(5),
        },
        description: "SYNTHETIC B&B <NORTH> WITH A LONG NAME",
        cents: -123_405,
    };
    let short_name = Entry {
        id: None,
        dates: EntryDates::Posted(march(9)),
        description: "REFUND",
        cents: 7,
    };
    let (statement, evidence) = agreeing_pair(&[long_name, short_name]);
    let verified =
        VerifiedStatement::verify(&statement, &evidence, MissingPostingDates::BlockExport);
    String::from_utf8(OfxWriter.write(&verified.unwrap().export_everything())).unwrap()
}

fn contents() -> ExportedStatement {
    ExportedStatement {
        account_digits: "1234".to_owned(),
        currency: "CAD".to_owned(),
        first_day: march(1),
        last_day: march(31),
        balance_cents: -133_398,
        balance_date: march(31),
        transactions: vec![
            ExportedTransaction {
                posted: march(5),
                transacted: Some(march(4)),
                cents: -123_405,
                description: "SYNTHETIC B&B <NORTH> WITH A LONG NAME".to_owned(),
                bank_id: Some("bank-1".to_owned()),
            },
            ExportedTransaction {
                posted: march(9),
                transacted: None,
                cents: 7,
                description: "REFUND".to_owned(),
                bank_id: None,
            },
        ],
    }
}

#[test]
fn a_written_file_reads_back_the_same() {
    assert_eq!(OfxReader.read(file().as_bytes()), Ok(contents()));
}

#[test]
fn an_amount_of_zero_reads_back_as_zero() {
    let zero = file().replace("<TRNAMT>0.07", "<TRNAMT>0.00");

    let read = OfxReader.read(zero.as_bytes()).unwrap();

    assert_eq!(read.transactions[1].cents, 0);
}

#[test]
fn a_changed_file_never_reads_the_same() {
    for (from, to) in [
        ("<CURDEF>CAD", "<CURDEF>USD"),
        ("XXXX1234", "XXXX1235"),
        ("<DTSTART>20260301", "<DTSTART>20260302"),
        ("<DTEND>20260331", "<DTEND>20260330"),
        ("<BALAMT>-1333.98", "<BALAMT>1333.98"),
        ("<DTASOF>20260331", "<DTASOF>20260330"),
        ("<DTPOSTED>20260305", "<DTPOSTED>20260306"),
        ("<DTUSER>20260304", "<DTUSER>20260303"),
        ("<TRNAMT>0.07", "<TRNAMT>0.70"),
        ("<FITID>bank-1</FITID>\n", ""),
        ("<NAME>REFUND", "<NAME>REFUNDS"),
        ("LONG NAME</MEMO>", "LONGER NAME</MEMO>"),
    ] {
        let changed = file().replacen(from, to, 1);
        assert_ne!(changed, file(), "{from}");
        let read = OfxReader.read(changed.as_bytes()).unwrap();
        assert!(read != contents(), "{from}");
    }
}

#[test]
fn a_file_with_a_missing_or_impossible_part_is_refused() {
    for (from, to) in [
        ("</OFX>", ""),
        ("CREDITCARDMSGSRSV1", "BANKMSGSRSV1"),
        ("LEDGERBAL", "AVAILBAL"),
        ("<ACCTID>XXXX1234", "<ACCTID>234"),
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
        assert_eq!(
            OfxReader.read(changed.as_bytes()),
            Err(UnreadableExport),
            "{from}"
        );
    }
    assert_eq!(OfxReader.read(&[0xff]), Err(UnreadableExport));
}
