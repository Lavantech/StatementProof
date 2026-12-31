use crate::Date;

const SAME_IN_EVERY_ORDER: [&str; 9] = [
    "%Y-%m-%d",
    "%Y/%m/%d",
    "%Y%m%d",
    "%b %d, %Y",
    "%B %d, %Y",
    "%d %b %Y",
    "%d-%b-%Y",
    "%d %b %y",
    "%d-%b-%y",
];
const MONTH_FIRST: [&str; 3] = ["%m/%d/%Y", "%m-%d-%Y", "%m.%d.%Y"];
const DAY_FIRST: [&str; 3] = ["%d/%m/%Y", "%d-%m-%Y", "%d.%m.%Y"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateOrder {
    MonthFirst,
    DayFirst,
}

#[must_use]
pub fn parse_date(text: &str, order: DateOrder) -> Option<Date> {
    let ordered = match order {
        DateOrder::MonthFirst => MONTH_FIRST,
        DateOrder::DayFirst => DAY_FIRST,
    };
    SAME_IN_EVERY_ORDER
        .iter()
        .chain(&ordered)
        .filter_map(|format| Date::strptime(format, text).ok())
        .find(|date| date.year() >= 1000)
}

pub fn establish_date_order<'a>(dates: impl Iterator<Item = &'a str>) -> Option<DateOrder> {
    let readings: Vec<_> = dates
        .map(|text| {
            (
                parse_date(text, DateOrder::MonthFirst),
                parse_date(text, DateOrder::DayFirst),
            )
        })
        .filter(|reading| *reading != (None, None))
        .collect();

    if readings
        .iter()
        .all(|(month_first, day_first)| month_first == day_first)
    {
        return Some(DateOrder::MonthFirst);
    }
    let month_first_fits = readings
        .iter()
        .all(|(month_first, _)| month_first.is_some());
    let day_first_fits = readings.iter().all(|(_, day_first)| day_first.is_some());
    match (month_first_fits, day_first_fits) {
        (true, false) => Some(DateOrder::MonthFirst),
        (false, true) => Some(DateOrder::DayFirst),
        _ => None,
    }
}
