use chrono::{Datelike, Local, NaiveDate};
use uuid::Uuid;

pub const PREFIX_USER: &str = "usr";
pub const PREFIX_WORKSPACE: &str = "wks";
pub const PREFIX_MEMBER: &str = "mbr";
pub const PREFIX_GOAL: &str = "goal";
pub const PREFIX_CONTRIBUTION: &str = "gcon";
pub const PREFIX_ENTRY: &str = "entry";
pub const PREFIX_HOLDING: &str = "hold";
pub const PREFIX_ACCOUNT: &str = "acct";
pub const PREFIX_SNAPSHOT: &str = "snap";

pub fn new_id(prefix: &str) -> String {
    format!("{prefix}_{}", Uuid::now_v7().simple())
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

pub fn current_month_index() -> i32 {
    let today = today();
    today.year() * 12 + today.month0() as i32
}

pub fn month_index(month: &str) -> Option<i32> {
    let (year, number) = month.split_once('-')?;
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if year.len() != 4 || number.len() != 2 || !digits(year) || !digits(number) {
        return None;
    }
    let year: i32 = year.parse().ok()?;
    let number: i32 = number.parse().ok()?;
    ((1900..3000).contains(&year) && (1..=12).contains(&number)).then(|| year * 12 + number - 1)
}

pub fn month_from_index(index: i32) -> String {
    format!(
        "{:04}-{:02}",
        index.div_euclid(12),
        index.rem_euclid(12) + 1
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_round_trip_and_reject_garbage() {
        assert_eq!(
            month_from_index(month_index("2025-12").unwrap() + 1),
            "2026-01"
        );
        for bad in ["2025-13", "2025-00", "2025-1", "25-01", "+025-01", "x"] {
            assert_eq!(month_index(bad), None, "{bad}");
        }
    }
}
