use statementproof_domain::Category;

#[test]
fn a_category_keeps_its_name_without_the_space_around_it() {
    let longest = "é".repeat(50);
    for (written, name) in [
        ("Food", "Food"),
        ("  Eating out ", "Eating out"),
        (&longest, &longest),
    ] {
        assert_eq!(Category::new(written).unwrap().to_string(), name);
    }
}

#[test]
fn an_unusable_name_is_refused() {
    let too_long = "e".repeat(51);
    for name in ["", "  ", "a\nb", &too_long] {
        assert_eq!(Category::new(name), None, "{name:?}");
    }
}

#[test]
fn unknown_stays_reserved_for_a_transaction_without_a_category() {
    for name in ["Unknown", "unknown", " UNKNOWN "] {
        assert_eq!(Category::new(name), None);
    }
}
