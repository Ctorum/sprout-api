use crate::entries::enums::EntryKind;
use crate::entries::models::Entry;
use crate::goals::models::Goal;
use crate::planning::schemas::{FlowWindow, Plan, PlannedGoal};
use chrono::{Days, NaiveDate};

const WINDOWS: [(u64, u64); 4] = [(0, 7), (8, 14), (15, 21), (22, 30)];

pub fn plan(surplus: i64, mut goals: Vec<Goal>) -> Plan {
    goals.retain(|goal| goal.progress.saved < goal.target);
    goals.sort_by(|a, b| a.progress.deadline.cmp(&b.progress.deadline));

    let mut remaining = surplus.max(0);
    let goals: Vec<PlannedGoal> = goals
        .into_iter()
        .map(|goal| {
            let needed = goal.progress.monthly_needed;
            let funded = needed.min(remaining);
            remaining -= funded;
            let months_slip = if funded == needed {
                Some(0)
            } else if funded == 0 {
                None
            } else {
                let left = (goal.target - goal.progress.saved) as u64;
                let months = left.div_ceil(funded as u64) as i64;
                Some((months - goal.progress.months_left.max(1)).max(0))
            };
            PlannedGoal {
                id: goal.id,
                name: goal.name,
                needed,
                funded,
                months_slip,
            }
        })
        .collect();

    let needed = goals
        .iter()
        .fold(0, |sum: i64, goal| sum.saturating_add(goal.needed));
    Plan {
        surplus,
        needed,
        gap: needed.saturating_sub(surplus).max(0),
        goals,
    }
}

pub fn flow(today: NaiveDate, unsettled: &[Entry]) -> Vec<FlowWindow> {
    let mut windows = WINDOWS.map(|(from, to)| FlowWindow {
        from: today + Days::new(from),
        to: today + Days::new(to),
        confirmed_in: 0,
        expected_in: 0,
        out: 0,
    });
    for entry in unsettled {
        let due_in = (entry.due_date - today).num_days();
        let Some(index) = WINDOWS.iter().position(|&(_, to)| due_in <= to as i64) else {
            continue;
        };
        let window = &mut windows[index];
        let total = match (entry.kind, entry.confirmed) {
            (EntryKind::Credit, true) => &mut window.confirmed_in,
            (EntryKind::Credit, false) => &mut window.expected_in,
            (EntryKind::Debt | EntryKind::Invest, _) => &mut window.out,
        };
        *total = total.saturating_add(entry.amount);
    }
    windows.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_windows_and_entries_share_one_date() {
        let today = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        let entry = Entry {
            id: String::new(),
            name: String::new(),
            amount: 5,
            kind: EntryKind::Debt,
            due_date: today + Days::new(7),
            in_days: 8,
            confirmed: false,
            settled: false,
        };
        let windows = flow(today, &[entry]);
        assert_eq!((windows[0].out, windows[1].out), (5, 0));
    }
}
