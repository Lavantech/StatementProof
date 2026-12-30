use statementproof_application::DateOrder::{self, DayFirst, MonthFirst};
use statementproof_domain::Date;
use statementproof_statement_text::{establish_date_order, parse_date};

fn date(month: i8, day: i8) -> Option<Date> {
    Some(Date::new(2026, month, day).unwrap())
}

fn order_of(dates: &[&str]) -> Option<DateOrder> {
    establish_date_order(dates.iter().copied())
}

#[test]
fn some_dates_read_the_same_in_every_order() {
    for text in [
        "2026-03-02",
        "2026/03/02",
        "20260302",
        "Mar 2, 2026",
        "March 02, 2026",
        "2 Mar 2026",
        "02-Mar-2026",
        "02 Mar 26",
    ] {
        assert_eq!(parse_date(text, MonthFirst), date(3, 2), "{text}");
        assert_eq!(parse_date(text, DayFirst), date(3, 2), "{text}");
        assert_eq!(order_of(&[text]), Some(MonthFirst), "{text}");
    }
    assert_eq!(order_of(&["05/05/2026"]), Some(MonthFirst));
}

#[test]
fn a_numeric_date_follows_the_order_it_is_read_in() {
    for text in ["03/02/2026", "03-02-2026", "03.02.2026"] {
        assert_eq!(parse_date(text, MonthFirst), date(3, 2), "{text}");
        assert_eq!(parse_date(text, DayFirst), date(2, 3), "{text}");
    }
    assert_eq!(parse_date("03/25/2026", DayFirst), None);
    assert_eq!(parse_date("25/03/2026", MonthFirst), None);
}

#[test]
fn one_clear_date_settles_the_order_of_all_dates() {
    assert_eq!(order_of(&["03/02/2026", "03/25/2026"]), Some(MonthFirst));
    assert_eq!(order_of(&["03/02/2026", "25/03/2026"]), Some(DayFirst));
    assert_eq!(order_of(&["03.02.2026", "25.03.2026"]), Some(DayFirst));
}

#[test]
fn an_unclear_or_conflicting_order_is_not_guessed() {
    assert_eq!(order_of(&["03/02/2026", "04/05/2026"]), None);
    assert_eq!(order_of(&["03/25/2026", "25/03/2026"]), None);
}

#[test]
fn a_date_that_does_not_exist_or_is_incomplete_is_refused() {
    for text in [
        "2026-02-29",
        "03/02/26",
        "2026-03-02T09:00",
        "March 2026",
        "",
    ] {
        assert_eq!(parse_date(text, MonthFirst), None, "{text}");
    }
}
