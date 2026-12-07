use crate::goals::models::Goal;
use crate::infra::models::{month_from_index, month_index};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub saved: i64,
    pub share: f64,
    pub plan: Vec<f64>,
    pub ahead_months: i64,
    pub monthly_needed: i64,
    pub months_left: i64,
    pub deadline: String,
    pub overdue: bool,
    pub pace: f64,
    pub arrival: Option<String>,
    pub skip_arrival: Option<String>,
}

const LAST_MONTH: i128 = 9999 * 12 + 11;
const PACE_WINDOW: usize = 3;

pub fn compute(start: &str, target: i64, months: i32, history: &[i64]) -> Progress {
    let start = month_index(start).unwrap_or_default();
    let elapsed = history.len();
    let planned = months as usize;
    let saved = history.last().copied().unwrap_or(0);
    let remaining = (target - saved).max(0) as u64;
    let reached = remaining == 0;
    let months_left = planned.saturating_sub(elapsed) as i64;
    let plan_at = |index: usize| target as f64 * (index + 1).min(planned) as f64 / months as f64;

    let ahead_months = if elapsed == 0 {
        0
    } else {
        let expected = target as f64 * elapsed.min(planned) as f64;
        ((saved as f64 * months as f64 - expected) / target as f64).round() as i64
    };

    let window = elapsed.min(PACE_WINDOW);
    let before = history[..elapsed - window].last().copied().unwrap_or(0);
    let gained = saved - before;

    let arrival = if reached {
        history
            .iter()
            .position(|&total| total >= target)
            .map(|index| start as i128 + index as i128)
    } else if gained <= 0 {
        None
    } else {
        let needed = (remaining as u128 * window as u128).div_ceil(gained as u128);
        Some(start as i128 + elapsed as i128 - 1 + needed as i128)
    };
    let month = |index: i128| (index <= LAST_MONTH).then(|| month_from_index(index as i32));

    Progress {
        saved,
        share: saved as f64 / target as f64,
        plan: (0..planned.max(elapsed)).map(plan_at).collect(),
        ahead_months,
        monthly_needed: remaining.div_ceil(months_left.max(1) as u64) as i64,
        months_left,
        deadline: month_from_index(start + months - 1),
        overdue: !reached && elapsed >= planned,
        pace: if window == 0 {
            0.0
        } else {
            gained as f64 / window as f64
        },
        arrival: arrival.and_then(month),
        skip_arrival: arrival
            .map(|index| index + i128::from(!reached))
            .and_then(month),
    }
}

pub fn member_puts(goals: &[Goal]) -> HashMap<String, i64> {
    let mut hundredths: HashMap<String, i128> = HashMap::new();
    for goal in goals
        .iter()
        .filter(|goal| goal.progress.saved < goal.target)
    {
        for (member_id, &percent) in goal.split.iter().flatten() {
            *hundredths.entry(member_id.clone()).or_default() +=
                goal.progress.monthly_needed as i128 * percent as i128;
        }
    }
    hundredths
        .into_iter()
        .map(|(member_id, total)| (member_id, ((total + 50) / 100) as i64))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn arrivals(progress: &Progress) -> (Option<&str>, Option<&str>) {
        (
            progress.arrival.as_deref(),
            progress.skip_arrival.as_deref(),
        )
    }

    #[test]
    fn empty_history() {
        let progress = compute("2026-11", 100, 3, &[]);
        assert_eq!((progress.saved, progress.share), (0, 0.0));
        assert_eq!(progress.plan, [100.0 / 3.0, 200.0 / 3.0, 100.0]);
        assert_eq!((progress.ahead_months, progress.months_left), (0, 3));
        assert_eq!(progress.monthly_needed, 34);
        assert_eq!(progress.deadline, "2027-01");
        assert_eq!((progress.overdue, progress.pace), (false, 0.0));
        assert_eq!(arrivals(&progress), (None, None));
    }

    #[test]
    fn on_the_way() {
        let progress = compute("2026-01", 1200, 12, &[300, 400, 500, 700]);
        assert_eq!(progress.ahead_months, 3);
        assert_eq!((progress.months_left, progress.monthly_needed), (8, 63));
        assert_eq!(progress.pace, 400.0 / 3.0);
        assert_eq!(arrivals(&progress), (Some("2026-08"), Some("2026-09")));
    }

    #[test]
    fn short_history_counts_the_month_before_start_as_zero() {
        let progress = compute("2026-01", 100, 10, &[20, 30]);
        assert_eq!(progress.pace, 15.0);
        assert_eq!(arrivals(&progress), (Some("2026-07"), Some("2026-08")));
    }

    #[test]
    fn overdue_with_history_longer_than_months() {
        let progress = compute("2026-01", 100, 2, &[10, 20, 30, 40]);
        assert_eq!(progress.plan, [50.0, 100.0, 100.0, 100.0]);
        assert_eq!((progress.months_left, progress.monthly_needed), (0, 60));
        assert!(progress.overdue);
        assert_eq!(progress.ahead_months, -1);
        assert_eq!(progress.deadline, "2026-02");
        assert_eq!(arrivals(&progress), (Some("2026-10"), Some("2026-11")));
    }

    #[test]
    fn no_pace_means_no_arrival() {
        let progress = compute("2026-01", 100, 12, &[50, 50, 50, 50]);
        assert_eq!(progress.pace, 0.0);
        assert_eq!(arrivals(&progress), (None, None));
    }

    #[test]
    fn reached_keeps_the_first_month_that_hit_the_target() {
        let progress = compute("2026-01", 100, 2, &[60, 100, 130]);
        assert_eq!((progress.monthly_needed, progress.overdue), (0, false));
        assert_eq!(progress.share, 1.3);
        assert_eq!(arrivals(&progress), (Some("2026-02"), Some("2026-02")));
    }

    #[test]
    fn arrival_beyond_the_calendar_is_null() {
        let progress = compute("2026-01", 1_000_000_000_000_000, 1, &[1]);
        assert_eq!(arrivals(&progress), (None, None));
    }

    #[test]
    fn member_puts_rounds_the_sum_and_skips_finished_goals() {
        let goal = |target, history: &[i64]| Goal {
            id: String::new(),
            name: String::new(),
            target,
            months: 1,
            start: "2026-01".to_string(),
            history: history.to_vec(),
            split: Some(BTreeMap::from([("a".to_string(), 50)])),
            progress: compute("2026-01", target, 1, history),
        };
        let goals = [goal(3, &[]), goal(5, &[]), goal(7, &[7])];
        assert_eq!(member_puts(&goals), HashMap::from([("a".to_string(), 4)]));
    }
}
