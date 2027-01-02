use std::collections::BTreeSet;

use statementproof_application::Mistake;
use strum::IntoEnumIterator;

const DOCUMENTED: &str = include_str!("../../../../docs/mcp/README.md");

#[test]
fn every_mistake_has_its_own_documented_code() {
    let codes: BTreeSet<&str> = Mistake::iter().map(Mistake::code).collect();

    assert_eq!(codes.len(), Mistake::iter().count());
    for code in codes {
        assert!(DOCUMENTED.contains(&format!("`{code}`")), "{code}");
    }
    assert_eq!(Mistake::DateNotPrinted.code(), "date_not_printed");
}

#[test]
fn only_a_detail_that_is_missing_may_remain() {
    for (mistake, may_remain) in [
        (Mistake::ForeignDetailsLeftOut, true),
        (Mistake::DescriptionCutShort, true),
        (Mistake::ForeignDetailsNotPrinted, false),
        (Mistake::AmountNotPrinted, false),
    ] {
        assert_eq!(mistake.may_remain(), may_remain, "{}", mistake.code());
    }
}
