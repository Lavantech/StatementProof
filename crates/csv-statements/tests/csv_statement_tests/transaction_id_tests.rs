use crate::reading::{parse, source_ids};
use crate::statement_reading_tests::TWO_DATES_AND_PURCHASES_POSITIVE;

#[test]
fn the_banks_own_transaction_id_is_kept_as_written() {
    for name in [
        "Transaction ID",
        "transaction_id",
        "FITID",
        "Transaction Number",
        "Reference Number",
        "Ref. No.",
    ] {
        let statement = parse(&format!(
            "Date,{name},Description,Debit (CAD),Credit (CAD)\n\
             2026-03-02, 000123 ,SYNTHETIC GROCER,1.00,\n\
             2026-03-03,,SYNTHETIC GROCER,1.00,\n\
             2026-03-04,ab-7/x,SYNTHETIC GROCER,1.00,\n\
             2026-03-04,ab-7/x,SYNTHETIC GROCER,1.00,\n"
        ));

        assert_eq!(
            source_ids(&statement),
            [Some("000123"), None, Some("ab-7/x"), Some("ab-7/x")],
            "{name}"
        );
        assert!(statement.unused_columns.is_empty(), "{name}");
    }
}

#[test]
fn a_transaction_id_is_never_made_up() {
    assert_eq!(
        source_ids(&parse(TWO_DATES_AND_PURCHASES_POSITIVE)),
        [None; 5]
    );
}

#[test]
fn a_column_that_may_not_be_an_id_is_unused() {
    for name in ["Reference", "ID", "Cheque Number", "Account Number"] {
        let statement = parse(&format!(
            "Date,{name},Description,Debit (CAD),Credit (CAD)\n\
             2026-03-02,RENT,SYNTHETIC LANDLORD,1.00,\n"
        ));

        assert_eq!(source_ids(&statement), [None], "{name}");
        assert_eq!(statement.unused_columns, [name]);
    }
}

#[test]
fn a_transaction_id_is_preferred_over_a_reference_number() {
    let statement = parse(
        "Reference Number,Transaction ID,Date,Description,Debit (CAD),Credit (CAD)\n\
         R1,T1,2026-03-02,SYNTHETIC GROCER,1.00,\n",
    );

    assert_eq!(source_ids(&statement), [Some("T1")]);
    assert_eq!(statement.unused_columns, ["Reference Number"]);
}
