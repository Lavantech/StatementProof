use statementproof_application::{
    ConfirmedFacts, MissingFact, RowProblem, StatementParser, StatementProblem,
};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::SourceSign::{self, PurchasesPositive};

fn customer_cents(
    rows: &[(&str, &str)],
    source_sign: Option<SourceSign>,
) -> Result<Vec<Result<i64, RowProblem>>, StatementProblem> {
    let rows: String = rows
        .iter()
        .map(|(source_type, amount)| format!("2026-03-02,SYNTHETIC,{source_type},{amount}\n"))
        .collect();
    let confirmed = ConfirmedFacts {
        source_sign,
        ..ConfirmedFacts::default()
    };
    let document = format!("Date,Description,Type,Amount (CAD)\n{rows}");
    let statement = CsvStatementReader.parse(document.as_bytes(), &confirmed)?;
    Ok(statement
        .rows
        .into_iter()
        .map(|row| row.outcome.map(|entry| entry.customer_amount().cents()))
        .collect())
}

fn needs_the_sign() -> Result<Vec<Result<i64, RowProblem>>, StatementProblem> {
    Err(StatementProblem::NeedsConfirmation(vec![
        MissingFact::SourceSign,
    ]))
}

#[test]
fn a_known_type_settles_the_sign_for_the_whole_file() {
    for money_out in [
        "Purchase",
        "SALE",
        "Cash advance",
        "Withdrawal",
        "Fee",
        "Debit",
    ] {
        assert_eq!(
            customer_cents(&[(money_out, "5.00"), ("Adjustment", "-7.00")], None),
            Ok(vec![Ok(-500), Ok(700)])
        );
        assert_eq!(
            customer_cents(&[(money_out, "-5.00"), ("Adjustment", "7.00")], None),
            Ok(vec![Ok(-500), Ok(700)])
        );
    }
    for money_in in ["Refund", "Return", "Deposit", "Credit"] {
        assert_eq!(
            customer_cents(&[(money_in, "-5.00"), ("Adjustment", "7.00")], None),
            Ok(vec![Ok(500), Ok(-700)])
        );
    }
}

#[test]
fn types_that_do_not_say_the_direction_need_confirmation() {
    assert_eq!(
        customer_cents(&[("Adjustment", "5.00"), ("", "-7.00")], None),
        needs_the_sign()
    );
    assert_eq!(
        customer_cents(&[("Payment", "-5.00"), ("", "7.00")], None),
        needs_the_sign()
    );
}

#[test]
fn conflicting_types_need_confirmation() {
    assert_eq!(
        customer_cents(&[("Purchase", "5.00"), ("Purchase", "-7.00")], None),
        needs_the_sign()
    );
}

#[test]
fn amounts_that_never_change_sign_need_every_type_to_be_clear() {
    assert_eq!(
        customer_cents(&[("Purchase", "5.00"), ("Fee", "7.00")], None),
        Ok(vec![Ok(-500), Ok(-700)])
    );
    assert_eq!(
        customer_cents(&[("Purchase", "5.00"), ("Adjustment", "7.00")], None),
        needs_the_sign()
    );
}

#[test]
fn a_confirmed_sign_does_not_hide_a_row_that_contradicts_it() {
    let contradiction = Err(RowProblem::SignContradictsType);

    assert_eq!(
        customer_cents(
            &[
                ("Purchase", "5.00"),
                ("Payment", "7.00"),
                ("Refund", "3.00")
            ],
            Some(PurchasesPositive)
        ),
        Ok(vec![Ok(-500), contradiction, contradiction])
    );
}

#[test]
fn zero_amounts_are_not_evidence() {
    assert_eq!(
        customer_cents(&[("Purchase", "0.00")], None),
        Ok(vec![Ok(0)])
    );
    assert_eq!(
        customer_cents(&[("Purchase", "0.00"), ("Adjustment", "7.00")], None),
        needs_the_sign()
    );
}
