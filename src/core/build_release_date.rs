//! The day this build of the engine is released, for the license check: a paid license key works on every version
//! released on or before the end of its term (`license.rs`). Shared by the build scripts of core and the WASI build
//! (`build.rs`, `../core-wasi/build.rs`), which writes `$OUT_DIR/release_date.rs`:
//!
//! ```rust
//! pub const RELEASE_DATE: &str = "2027-03-04";
//! pub const RELEASE_UNIX: i64 = 1_804_118_400;
//! ```
//!
//! The release workflow sets `LPDF_RELEASE_DATE` to the day of its run, `YYYY-MM-DD` in UTC, as it sets
//! `LPDF_PUBLIC_KEY`. A build without it takes the day it is built: local, CI and Bench builds, which are never
//! distributed. Cargo runs a build script again only when what it watches changes, so an incremental local build
//! keeps the day its build script last ran; a clean build takes today's.

use std::{env, fs, path::Path, time::{SystemTime, UNIX_EPOCH}};

const SECONDS_A_DAY: i64 = 86_400;

/// Writes `release_date.rs` in `out_dir`, from `LPDF_RELEASE_DATE` or the clock.
///
/// Panics on a `LPDF_RELEASE_DATE` that isn't a real day written `YYYY-MM-DD`, naming it: a release built with a
/// date the engine misreads would license the wrong keys.
pub fn generate(out_dir: &Path) {
    println!("cargo:rerun-if-env-changed=LPDF_RELEASE_DATE");

    let given = env::var("LPDF_RELEASE_DATE").unwrap_or_default();
    let given = given.trim();
    let days = if given.is_empty() {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("the clock is after 1970");
        i64::try_from(now.as_secs()).expect("the clock fits an i64") / SECONDS_A_DAY
    } else {
        days_of(given).unwrap_or_else(|| {
            panic!("LPDF_RELEASE_DATE must be a day written YYYY-MM-DD, such as 2027-03-04 (got {given:?})")
        })
    };

    let (year, month, day) = civil_from_days(days);
    let src = format!(
        "/// The day this build was released, in UTC (`LPDF_RELEASE_DATE`, or the day it was built).\n\
         #[allow(dead_code, reason = \"only the command line reads the day, through license::release_date\")]\n\
         pub const RELEASE_DATE: &str = \"{year:04}-{month:02}-{day:02}\";\n\
         /// The start of [`RELEASE_DATE`], 00:00 UTC, in Unix seconds.\n\
         pub const RELEASE_UNIX: i64 = {};\n",
        days * SECONDS_A_DAY,
    );
    fs::write(out_dir.join("release_date.rs"), src).expect("failed to write release_date.rs");
}

/// The days from 1970-01-01 to `date`, written `YYYY-MM-DD`; `None` when it isn't a day of the calendar.
fn days_of(date: &str) -> Option<i64> {
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let number = |range: std::ops::Range<usize>| -> Option<i64> {
        let part = &date[range];
        part.bytes().all(|b| b.is_ascii_digit()).then(|| part.parse().ok()).flatten()
    };
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);

    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=days_in_month).contains(&day) {
        return None;
    }
    Some(days_from_civil(year, month, day))
}

/// Howard Hinnant's `days_from_civil`: the days from 1970-01-01 to a date of the proleptic Gregorian calendar. The
/// inverse of `civil_from_days` below, and of the engine's own in `license.rs`.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let month_shifted = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_shifted + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Howard Hinnant's `civil_from_days`, as `license.rs` has it.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_shifted + 2) / 5 + 1;
    let month = if month_shifted < 10 { month_shifted + 3 } else { month_shifted - 9 };
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}
