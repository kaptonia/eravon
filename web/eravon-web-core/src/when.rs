pub fn day(secs: u64) -> String {
    let z = secs / 86_400 + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + u64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

thread_local! {
    static SHIFT: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) };
}

pub fn shift(minutes: Option<i32>) {
    SHIFT.set(minutes.filter(|m| m.abs() <= 14 * 60));
}

pub fn zone() -> i32 {
    SHIFT.get().unwrap_or(0)
}

fn here(secs: u64) -> (u64, String) {
    let Some(m) = SHIFT.get() else { return (secs, "UTC".to_string()) };
    let at = secs.saturating_add_signed(i64::from(m) * 60);
    let (h, rest) = (m.abs() / 60, m.abs() % 60);
    let sign = if m < 0 { '-' } else { '+' };
    (at, if rest == 0 { format!("UTC{sign}{h}") } else { format!("UTC{sign}{h}:{rest:02}") })
}

pub fn day_here(secs: u64) -> String {
    day(here(secs).0)
}

pub fn minute(secs: u64) -> String {
    let (at, zone) = here(secs);
    format!("{} {:02}:{:02} {zone}", day(at), at / 3_600 % 24, at / 60 % 60)
}

pub fn secs(at: u64) -> eravon_literals::json::Out {
    use eravon_literals::json::Out;
    if at == 0 { Out::Null } else { Out::N(at) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_says_the_zone_it_is_in() {
        for (m, said) in [(Some(480), "2026-12-31 17:30 UTC+8"), (Some(-210), "2026-12-31 06:00 UTC-3:30"), (Some(0), "2026-12-31 09:30 UTC+0"), (Some(9_999), "2026-12-31 09:30 UTC"), (None, "2026-12-31 09:30 UTC")] {
            shift(m);
            assert_eq!(minute(1_798_709_400), said, "victim: a buyer who reads a deadline in the wrong zone");
        }
    }

    #[test]
    fn days_and_minutes_are_the_calendars() {
        for (at, said) in [(0, "1970-01-01 00:00 UTC"), (951_782_399, "2000-02-28 23:59 UTC"), (951_782_400, "2000-02-29 00:00 UTC"), (1_798_709_400, "2026-12-31 09:30 UTC"), (4_102_444_800, "2100-01-01 00:00 UTC")] {
            assert_eq!(minute(at), said);
        }
    }
}
