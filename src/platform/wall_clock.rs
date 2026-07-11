//! Wall-clock time via HTTP (wttr.in Date header + worldtimeapi fallback).

use alloc::format;
use alloc::string::String;

use core::cell::RefCell;
use core::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use critical_section::Mutex;
use esp_hal::time::Instant;
use serde::Deserialize;

use super::net::{http_get, is_active, poll_stack};

static SYNC_UNIX: Mutex<RefCell<i64>> = Mutex::new(RefCell::new(0));
static TZ_OFFSET_SECS: AtomicI32 = AtomicI32::new(19_800); // IST (+05:30)
static SYNC_AT: Mutex<RefCell<Option<Instant>>> = Mutex::new(RefCell::new(None));
static SYNCED: AtomicBool = AtomicBool::new(false);

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Deserialize)]
struct WorldTimeResponse {
    unixtime: i64,
    utc_offset: String,
}

pub fn is_synced() -> bool {
    SYNCED.load(Ordering::Relaxed)
}

pub fn local_secs_of_day(boot_secs: i32) -> i32 {
    let Some(unix) = unix_now() else {
        return boot_secs.rem_euclid(86_400);
    };
    let tz = TZ_OFFSET_SECS.load(Ordering::Relaxed);
    let local = unix + i64::from(tz);
    local.rem_euclid(86_400) as i32
}

pub fn local_hms(boot_secs: i32) -> (i32, i32, i32) {
    let sod = local_secs_of_day(boot_secs);
    (sod / 3600, (sod % 3600) / 60, sod % 60)
}

pub fn date_line(_boot_secs: i32) -> String {
    let Some(unix) = unix_now() else {
        return String::from("---");
    };
    let tz = TZ_OFFSET_SECS.load(Ordering::Relaxed);
    let local = unix + i64::from(tz);
    let days = (local / 86_400) as i32;
    let (year, month, day) = civil_from_days(days);
    let wd = weekday_sakamoto(year, month, day);
    format!(
        "{} {} {} {}",
        WEEKDAYS[wd],
        day,
        MONTHS[(month - 1) as usize],
        year
    )
}

fn unix_now() -> Option<i64> {
    if !is_synced() {
        return None;
    }
    let base = critical_section::with(|cs| *SYNC_UNIX.borrow_ref(cs));
    let at = critical_section::with(|cs| *SYNC_AT.borrow_ref(cs))?;
    Some(base + at.elapsed().as_secs() as i64)
}

pub fn sync(timezone: &str) -> Result<(), &'static str> {
    sync_with_retries(timezone, 1)
}

pub fn sync_with_retries(timezone: &str, attempts: u32) -> Result<(), &'static str> {
    if !is_active() {
        return Err("network stack inactive");
    }

    TZ_OFFSET_SECS.store(tz_offset_for(timezone), Ordering::Relaxed);

    let mut last_err = "time sync failed";
    for attempt in 1..=attempts.max(1) {
        if attempt > 1 {
            log::info!("wall clock: retry {}/{}", attempt, attempts);
            embassy_time::block_for(embassy_time::Duration::from_millis(800));
        }

        poll_stack();

        if let Ok(()) = try_sync_wttr() {
            return Ok(());
        }
        last_err = "wttr date failed";

        if let Ok(()) = try_sync_worldtimeapi(timezone) {
            return Ok(());
        }
        last_err = "worldtimeapi failed";
    }

    Err(last_err)
}

/// wttr.in returns a reliable RFC 7231 `Date` header (worldtimeapi is often unreachable).
fn try_sync_wttr() -> Result<(), &'static str> {
    let resp = http_get("http://wttr.in/Bangalore?format=%T");
    if !resp.error.is_empty() {
        log::warn!("wall clock wttr: {}", resp.error);
        return Err("wttr http");
    }
    if resp.status != 200 {
        return Err("wttr status");
    }
    let unix = resp.date_unix.ok_or("wttr no date header")?;
    apply_sync(unix)?;
    log::info!("wall clock synced via wttr.in Date header (unix={})", unix);
    Ok(())
}

fn try_sync_worldtimeapi(timezone: &str) -> Result<(), &'static str> {
    let url = format!("http://worldtimeapi.org/api/timezone/{timezone}");
    let resp = http_get(&url);
    if !resp.error.is_empty() || resp.status != 200 {
        return Err("worldtimeapi http");
    }

    let parsed: WorldTimeResponse = serde_json::from_str(&resp.body).map_err(|_| "json")?;
    let tz = parse_utc_offset(&parsed.utc_offset)?;
    TZ_OFFSET_SECS.store(tz, Ordering::Relaxed);
    apply_sync(parsed.unixtime)?;
    log::info!(
        "wall clock synced via worldtimeapi (unix={})",
        parsed.unixtime
    );
    Ok(())
}

/// Apply UTC unix from an HTTP `Date` header when not yet synced.
pub fn ingest_http_date(date_unix: Option<i64>) {
    if is_synced() {
        return;
    }
    if let Some(unix) = date_unix {
        if apply_sync(unix).is_ok() {
            log::info!("wall clock synced from HTTP Date header (unix={})", unix);
        }
    }
}

/// Retry sync at most once per interval (avoids blocking the render loop).
pub fn maybe_sync_retry(timezone: &str, interval_secs: u64) {
    if is_synced() || !is_active() {
        return;
    }
    let should = critical_section::with(|cs| {
        let mut last = LAST_SYNC_ATTEMPT.borrow_ref_mut(cs);
        match *last {
            None => {
                *last = Some(Instant::now());
                true
            }
            Some(t) if t.elapsed().as_secs() >= interval_secs => {
                *last = Some(Instant::now());
                true
            }
            _ => false,
        }
    });
    if should {
        let _ = sync_with_retries(timezone, 1);
    }
}

static LAST_SYNC_ATTEMPT: Mutex<RefCell<Option<Instant>>> = Mutex::new(RefCell::new(None));

fn apply_sync(unix_utc: i64) -> Result<(), &'static str> {
    SYNCED.store(true, Ordering::Relaxed);
    critical_section::with(|cs| {
        *SYNC_UNIX.borrow_ref_mut(cs) = unix_utc;
        *SYNC_AT.borrow_ref_mut(cs) = Some(Instant::now());
    });
    Ok(())
}

fn tz_offset_for(timezone: &str) -> i32 {
    match timezone {
        "Asia/Kolkata" => 19_800,
        "Asia/Dubai" => 14_400,
        "Asia/Singapore" => 28_800,
        "Europe/London" => 0,
        "America/New_York" => -18_000,
        "America/Los_Angeles" => -28_800,
        _ => 19_800,
    }
}

fn parse_utc_offset(s: &str) -> Result<i32, &'static str> {
    let s = s.trim();
    let sign = if s.starts_with('-') { -1 } else { 1 };
    let rest = s.trim_start_matches(['+', '-']);
    let (h, m) = rest.split_once(':').ok_or("bad utc_offset")?;
    let h: i32 = h.parse().map_err(|_| "bad utc_offset")?;
    let m: i32 = m.parse().map_err(|_| "bad utc_offset")?;
    Ok(sign * (h * 3600 + m * 60))
}

fn civil_from_days(days: i32) -> (i32, i32, i32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    if m <= 2 {
        y += 1;
    }
    (y, m, d)
}

fn weekday_sakamoto(year: i32, month: i32, day: i32) -> usize {
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut y = year;
    let m = month;
    if m < 3 {
        y -= 1;
    }
    let w = (y + y / 4 - y / 100 + y / 400 + t[(m - 1) as usize] + day).rem_euclid(7);
    w as usize
}
