const MICROS: i64 = 1_000_000;
const DAY: i64 = 86_400;

fn interval(every: &str) -> Option<i64> {
    let (number, unit) = every.split_at_checked(every.len().checked_sub(1)?)?;
    let seconds = match unit {
        "m" => 60,
        "h" => 3600,
        "d" => DAY,
        _ => return None,
    };
    number
        .parse::<i64>()
        .ok()
        .filter(|count| *count > 0)?
        .checked_mul(seconds)
}

fn time_of_day(daily: &str) -> Option<i64> {
    let (hour, minute) = daily.split_once(':')?;
    let hour = hour
        .parse::<i64>()
        .ok()
        .filter(|hour| (0..24).contains(hour))?;
    let minute = minute
        .parse::<i64>()
        .ok()
        .filter(|minute| (0..60).contains(minute))?;
    Some(hour * 3600 + minute * 60)
}

pub(super) fn next_run(schedule: &str, now: i64) -> Option<i64> {
    let (kind, value) = schedule.split_once(' ')?;
    match kind {
        "every" => now.checked_add(interval(value)?.checked_mul(MICROS)?),
        "daily" => {
            let day = DAY * MICROS;
            let today = now - now.rem_euclid(day) + time_of_day(value)? * MICROS;
            Some(if today > now { today } else { today + day })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{DAY, MICROS, next_run};

    const NOON: i64 = (100 * DAY + DAY / 2) * MICROS;

    #[test]
    fn intervals_count_from_now() {
        assert_eq!(next_run("every 15m", NOON), Some(NOON + 900 * MICROS));
        assert_eq!(next_run("every 2d", NOON), Some(NOON + 2 * DAY * MICROS));
    }

    #[test]
    fn a_time_of_day_is_the_next_one_in_utc() {
        let midnight = 100 * DAY * MICROS;

        assert_eq!(
            next_run("daily 13:00", NOON),
            Some(midnight + 13 * 3600 * MICROS)
        );
        assert_eq!(
            next_run("daily 12:00", NOON),
            Some(midnight + (DAY + DAY / 2) * MICROS)
        );
    }

    #[test]
    fn nonsense_never_runs() {
        for schedule in ["every 0m", "every m", "daily 24:00", "weekly 1", ""] {
            assert_eq!(next_run(schedule, NOON), None, "{schedule}");
        }
    }
}
