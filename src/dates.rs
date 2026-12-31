use chrono::{Datelike, Duration, NaiveDate, Weekday};

pub const DAY_NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
pub const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub fn weekday_index(weekday: Weekday, week_start: Weekday) -> u32 {
    let weekday_number = weekday.num_days_from_monday();
    let start_number = week_start.num_days_from_monday();
    (weekday_number + 7 - start_number) % 7
}

pub fn week_start_date(date: NaiveDate, week_start: Weekday) -> NaiveDate {
    let offset = weekday_index(date.weekday(), week_start) as i64;
    date - Duration::days(offset)
}

pub fn week_dates(date: NaiveDate, week_start: Weekday) -> [NaiveDate; 7] {
    let start = week_start_date(date, week_start);
    std::array::from_fn(|index| start + Duration::days(index as i64))
}

pub fn format_day_short(date: NaiveDate) -> String {
    format!(
        "{} {} {}",
        DAY_NAMES[date.weekday().num_days_from_monday() as usize],
        date.day(),
        MONTH_NAMES[date.month0() as usize]
    )
}

pub fn format_week_range(day_one: NaiveDate) -> String {
    let day_seven = day_one + Duration::days(6);
    if day_one.year() == day_seven.year() {
        format!(
            "{} {} – {} {} {}",
            day_one.day(),
            MONTH_NAMES[day_one.month0() as usize],
            day_seven.day(),
            MONTH_NAMES[day_seven.month0() as usize],
            day_one.year()
        )
    } else {
        format!(
            "{} {} {} – {} {} {}",
            day_one.day(),
            MONTH_NAMES[day_one.month0() as usize],
            day_one.year(),
            day_seven.day(),
            MONTH_NAMES[day_seven.month0() as usize],
            day_seven.year()
        )
    }
}

pub fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) + delta;
    let new_year = total.div_euclid(12);
    let new_month = total.rem_euclid(12) + 1;
    (new_year, new_month as u32)
}

pub fn shift_month_date(date: NaiveDate, delta: i32) -> NaiveDate {
    let (year, month) = shift_month(date.year(), date.month(), delta);
    let last_day = days_in_month(year, month);
    NaiveDate::from_ymd_opt(year, month, date.day().min(last_day)).unwrap()
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    let first_next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1).unwrap()
    };
    (first_next - Duration::days(1)).day()
}

/// Calendar grid dates for a month, from the week containing the first day
/// through the week containing the last day, starting at `week_start`.
pub fn month_grid(year: i32, month: u32, week_start: Weekday) -> Vec<NaiveDate> {
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    let last_day = days_in_month(year, month);
    let last = NaiveDate::from_ymd_opt(year, month, last_day).unwrap();
    let grid_start = week_start_date(first, week_start);
    let grid_end = week_start_date(last, week_start) + Duration::days(6);
    let mut dates = Vec::new();
    let mut current = grid_start;
    while current <= grid_end {
        dates.push(current);
        current += Duration::days(1);
    }
    dates
}

pub fn month_label(year: i32, month: u32) -> String {
    format!("{} {}", MONTH_NAMES[(month - 1) as usize], year)
}

pub fn weekday_short(weekday: Weekday) -> &'static str {
    DAY_NAMES[weekday.num_days_from_monday() as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn monday_week_containing_dec_30_2026() {
        let week = week_dates(d(2026, 12, 30), Weekday::Mon);
        assert_eq!(week[0], d(2026, 12, 28));
        assert_eq!(week[6], d(2027, 1, 3));
        assert_eq!(format_week_range(week[0]), "28 Dec 2026 – 3 Jan 2027");
    }

    #[test]
    fn sunday_week_containing_dec_30_2026() {
        let week = week_dates(d(2026, 12, 30), Weekday::Sun);
        assert_eq!(week[0], d(2026, 12, 27));
        assert_eq!(week[6], d(2027, 1, 2));
    }

    #[test]
    fn same_year_range_mentions_year_once() {
        let week = week_dates(d(2026, 1, 7), Weekday::Mon);
        assert_eq!(week[0], d(2026, 1, 5));
        assert_eq!(format_week_range(week[0]), "5 Jan – 11 Jan 2026");
    }

    #[test]
    fn month_grid_starts_on_week_start_and_includes_adjacent_days() {
        let grid = month_grid(2026, 12, Weekday::Mon);
        assert_eq!(grid[0], d(2026, 11, 30));
        assert_eq!(grid.len() % 7, 0);
        assert!(grid.contains(&d(2027, 1, 3)));
        assert_eq!(grid[grid.len() - 1].weekday(), Weekday::Sun);
    }

    #[test]
    fn shifts_months_across_years() {
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
        assert_eq!(shift_month(2026, 1, -1), (2025, 12));
        assert_eq!(shift_month_date(d(2026, 1, 31), 1), d(2026, 2, 28));
    }
}
