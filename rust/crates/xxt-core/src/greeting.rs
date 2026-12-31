//! What the guide wishes people on a holiday.

/// The greeting for a day of the device's own calendar (`YYYY-MM-DD`); empty on every other day.
/// 新年快乐: the first seven days of 2027.
pub fn on(day: &str) -> &'static str {
    let first = chrono::NaiveDate::from_ymd_opt(2027, 1, 1);
    let last = chrono::NaiveDate::from_ymd_opt(2027, 1, 7);
    match chrono::NaiveDate::parse_from_str(day.trim(), "%Y-%m-%d") {
        Ok(d) if first.is_some_and(|f| d >= f) && last.is_some_and(|l| d <= l) => "新年快乐",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::on;

    #[test]
    fn new_year_is_wished_from_the_first_to_the_seventh() {
        for day in ["2027-01-01", "2027-01-04", "2027-01-07"] {
            assert_eq!(on(day), "新年快乐", "{day}");
        }
        for day in ["2026-12-31", "2027-01-08", "2027-02-01", "2026-01-03", "2028-01-01", "", "today"] {
            assert_eq!(on(day), "", "{day}");
        }
    }
}
