use chrono::{
    DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc, Weekday,
};
use chrono_tz::Tz;
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

use crate::{get_i64, get_opt_str, get_str, get_usize};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "unix-timestamp" | "timestamp-converter" => timestamp_converter(params),
        "timezone-converter" => timezone_converter(params),
        "world-clock" => world_clock(params),
        "date-difference" => date_difference(params),
        "working-days" => working_days(params),
        "add-days" => add_days(params),
        "week-number" => week_number(params),
        "iso-8601-formatter" => iso_8601_formatter(params),
        "relative-time" => relative_time(params),
        "time-calculator" => time_calculator(params),
        "duration-calculator" => duration_calculator(params),
        "age-calculator" => age_calculator(params),
        "countdown-timer" => countdown_timer(params),
        "pomodoro-timer" => pomodoro_timer(params),
        "stopwatch" => stopwatch(params),
        "timer" => timer(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported datetime mode: {mode}"
        ))),
    }
}

fn parse_datetime_utc(raw: &str) -> KitResult<DateTime<Utc>> {
    let trimmed = raw.trim();
    if let Ok(ts) = trimmed.parse::<i64>() {
        // Heuristic: >= 1e12 is milliseconds
        if ts.abs() >= 1_000_000_000_000 {
            return DateTime::from_timestamp_millis(ts)
                .ok_or_else(|| KitError::ParseError(format!("Invalid millis timestamp: {ts}")));
        }
        return DateTime::from_timestamp(ts, 0)
            .ok_or_else(|| KitError::ParseError(format!("Invalid unix timestamp: {ts}")));
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Ok(dt.with_timezone(&Utc));
    }
    if let Ok(ndt) = NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S") {
        return Ok(Utc.from_utc_datetime(&ndt));
    }
    if let Ok(ndt) = NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M:%S") {
        return Ok(Utc.from_utc_datetime(&ndt));
    }
    if let Ok(nd) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        let ndt = nd.and_hms_opt(0, 0, 0).expect("valid midnight");
        return Ok(Utc.from_utc_datetime(&ndt));
    }
    Err(KitError::ParseError(format!(
        "Cannot parse datetime '{raw}'. Use Unix seconds/millis, RFC3339, or YYYY-MM-DD"
    )))
}

fn parse_naive_date(raw: &str) -> KitResult<NaiveDate> {
    let trimmed = raw.trim();
    if let Ok(d) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        return Ok(d);
    }
    if let Ok(dt) = parse_datetime_utc(trimmed) {
        return Ok(dt.date_naive());
    }
    Err(KitError::ParseError(format!(
        "Cannot parse date '{raw}'. Expected YYYY-MM-DD"
    )))
}

fn timestamp_converter(params: &Value) -> KitResult<Value> {
    let dt = if let Some(ts) = params
        .get("timestamp")
        .or_else(|| params.get("input"))
        .and_then(|v| v.as_i64())
    {
        if ts.abs() >= 1_000_000_000_000 {
            DateTime::from_timestamp_millis(ts)
        } else {
            DateTime::from_timestamp(ts, 0)
        }
        .ok_or_else(|| KitError::ParseError(format!("Invalid timestamp {ts}")))?
    } else if let Some(s) = get_opt_str(params, &["input", "timestamp", "date", "datetime"]) {
        if s.trim().is_empty() || s.trim().eq_ignore_ascii_case("now") {
            Utc::now()
        } else {
            parse_datetime_utc(s)?
        }
    } else {
        Utc::now()
    };

    Ok(json!({
        "unix_seconds": dt.timestamp(),
        "unix_millis": dt.timestamp_millis(),
        "iso_8601": dt.to_rfc3339(),
        "utc": dt.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
        "rfc2822": dt.to_rfc2822(),
        "date": dt.format("%Y-%m-%d").to_string(),
        "time": dt.format("%H:%M:%S").to_string(),
        "weekday": dt.weekday().to_string(),
    }))
}

fn parse_tz(name: &str) -> KitResult<Tz> {
    name.trim()
        .parse::<Tz>()
        .map_err(|_| KitError::InvalidInput(format!("Unknown IANA timezone: '{name}'")))
}

fn timezone_converter(params: &Value) -> KitResult<Value> {
    let from_tz_name = get_opt_str(params, &["from_tz", "from"]).unwrap_or("UTC");
    let to_tz_name = get_opt_str(params, &["to_tz", "to"]).unwrap_or("America/New_York");
    let from_tz = parse_tz(from_tz_name)?;
    let to_tz = parse_tz(to_tz_name)?;

    let utc_dt = if let Some(raw) = get_opt_str(params, &["datetime", "input", "time"]) {
        if let Ok(dt) = DateTime::parse_from_rfc3339(raw.trim()) {
            dt.with_timezone(&Utc)
        } else if let Ok(ndt) = NaiveDateTime::parse_from_str(raw.trim(), "%Y-%m-%d %H:%M:%S") {
            from_tz
                .from_local_datetime(&ndt)
                .single()
                .ok_or_else(|| KitError::ParseError("Ambiguous or invalid local time".to_string()))?
                .with_timezone(&Utc)
        } else if let Ok(ndt) = NaiveDateTime::parse_from_str(raw.trim(), "%Y-%m-%d %H:%M") {
            from_tz
                .from_local_datetime(&ndt)
                .single()
                .ok_or_else(|| KitError::ParseError("Ambiguous or invalid local time".to_string()))?
                .with_timezone(&Utc)
        } else {
            parse_datetime_utc(raw)?
        }
    } else {
        Utc::now()
    };

    let src = utc_dt.with_timezone(&from_tz);
    let dst = utc_dt.with_timezone(&to_tz);
    Ok(json!({
        "from_tz": from_tz.name(),
        "to_tz": to_tz.name(),
        "source_formatted": src.format("%Y-%m-%d %H:%M:%S %Z (%:z)").to_string(),
        "target_formatted": dst.format("%Y-%m-%d %H:%M:%S %Z (%:z)").to_string(),
        "target_iso": dst.to_rfc3339(),
        "utc_iso": utc_dt.to_rfc3339(),
    }))
}

fn world_clock(params: &Value) -> KitResult<Value> {
    let now = if let Some(raw) = get_opt_str(params, &["datetime", "input"]) {
        parse_datetime_utc(raw)?
    } else {
        Utc::now()
    };

    let zones: Vec<String> = if let Some(arr) = params.get("zones").and_then(|v| v.as_array()) {
        arr.iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect()
    } else {
        vec![
            "UTC".into(),
            "America/New_York".into(),
            "America/Los_Angeles".into(),
            "Europe/London".into(),
            "Europe/Berlin".into(),
            "Asia/Kolkata".into(),
            "Asia/Tokyo".into(),
            "Australia/Sydney".into(),
        ]
    };

    let mut clocks = Vec::with_capacity(zones.len());
    for z in &zones {
        let tz = parse_tz(z)?;
        let local = now.with_timezone(&tz);
        clocks.push(json!({
            "timezone": tz.name(),
            "local_time": local.format("%Y-%m-%d %H:%M:%S").to_string(),
            "offset": local.format("%:z").to_string(),
            "iso": local.to_rfc3339(),
        }));
    }

    Ok(json!({
        "reference_utc": now.to_rfc3339(),
        "clocks": clocks,
    }))
}

fn date_difference(params: &Value) -> KitResult<Value> {
    let start = parse_naive_date(get_str(params, &["start", "from", "date1"])?)?;
    let end = parse_naive_date(get_str(params, &["end", "to", "date2"])?)?;
    let total_days = (end - start).num_days();
    let abs_days = total_days.abs();

    let (earlier, later) = if start <= end { (start, end) } else { (end, start) };
    let mut years = later.year() - earlier.year();
    let mut months = later.month() as i32 - earlier.month() as i32;
    let mut days = later.day() as i32 - earlier.day() as i32;
    if days < 0 {
        months -= 1;
        let prev_month_date = if later.month() == 1 {
            NaiveDate::from_ymd_opt(later.year() - 1, 12, 1)
        } else {
            NaiveDate::from_ymd_opt(later.year(), later.month() - 1, 1)
        }
        .expect("valid date");
        let days_in_prev = days_in_month(prev_month_date.year(), prev_month_date.month()) as i32;
        days += days_in_prev;
    }
    if months < 0 {
        years -= 1;
        months += 12;
    }

    Ok(json!({
        "start": start.to_string(),
        "end": end.to_string(),
        "total_days": total_days,
        "abs_days": abs_days,
        "weeks": abs_days / 7,
        "remaining_days": abs_days % 7,
        "hours": abs_days * 24,
        "breakdown": { "years": years, "months": months, "days": days },
    }))
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next_m = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .expect("valid month");
    (next_m - Duration::days(1)).day()
}

fn working_days(params: &Value) -> KitResult<Value> {
    let start = parse_naive_date(get_str(params, &["start", "from", "date1"])?)?;
    let end = parse_naive_date(get_str(params, &["end", "to", "date2"])?)?;
    let inclusive = params
        .get("inclusive")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let holidays: Vec<NaiveDate> = params
        .get("holidays")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str())
                .filter_map(|s| parse_naive_date(s).ok())
                .collect()
        })
        .unwrap_or_default();

    let (lo, hi) = if start <= end { (start, end) } else { (end, start) };
    let mut cur = lo;
    let mut business = 0usize;
    let mut weekend = 0usize;
    let mut holiday_hits = 0usize;

    while cur < hi || (inclusive && cur == hi) {
        let wd = cur.weekday();
        if wd == Weekday::Sat || wd == Weekday::Sun {
            weekend += 1;
        } else if holidays.contains(&cur) {
            holiday_hits += 1;
        } else {
            business += 1;
        }
        cur += Duration::days(1);
    }

    Ok(json!({
        "start": start.to_string(),
        "end": end.to_string(),
        "working_days": business,
        "weekend_days": weekend,
        "holidays_excluded": holiday_hits,
    }))
}

fn add_days(params: &Value) -> KitResult<Value> {
    let date = parse_naive_date(get_str(params, &["date", "start", "input"])?)?;
    let days = get_i64(params, &["days", "delta", "offset"], 0);
    let weeks = get_i64(params, &["weeks"], 0);
    let result = date + Duration::days(days + weeks * 7);
    Ok(json!({
        "start_date": date.to_string(),
        "days_added": days + weeks * 7,
        "result_date": result.to_string(),
        "weekday": result.weekday().to_string(),
    }))
}

fn week_number(params: &Value) -> KitResult<Value> {
    let date = if let Some(s) = get_opt_str(params, &["date", "input"]) {
        parse_naive_date(s)?
    } else {
        Utc::now().date_naive()
    };
    let iso = date.iso_week();
    Ok(json!({
        "date": date.to_string(),
        "iso_year": iso.year(),
        "iso_week": iso.week(),
        "day_of_year": date.ordinal(),
        "weekday": date.weekday().to_string(),
        "iso_week_string": format!("{}-W{:02}", iso.year(), iso.week()),
    }))
}

fn iso_8601_formatter(params: &Value) -> KitResult<Value> {
    let dt = if let Some(s) = get_opt_str(params, &["input", "datetime", "date"]) {
        parse_datetime_utc(s)?
    } else {
        Utc::now()
    };
    Ok(json!({
        "iso_8601": dt.to_rfc3339(),
        "iso_basic": dt.format("%Y%m%dT%H%M%SZ").to_string(),
        "date": dt.format("%Y-%m-%d").to_string(),
        "time": dt.format("%H:%M:%S").to_string(),
        "week_date": format!("{}-W{:02}-{}", dt.iso_week().year(), dt.iso_week().week(), dt.weekday().number_from_monday()),
    }))
}

fn relative_time(params: &Value) -> KitResult<Value> {
    let target = parse_datetime_utc(get_str(params, &["input", "datetime", "target"])?)?;
    let reference = if let Some(r) = get_opt_str(params, &["reference", "now"]) {
        parse_datetime_utc(r)?
    } else {
        Utc::now()
    };
    let diff = (target - reference).num_seconds();
    let abs = diff.abs();
    let unit_str = if abs < 60 {
        format!("{abs} second{}", if abs == 1 { "" } else { "s" })
    } else if abs < 3600 {
        let m = abs / 60;
        format!("{m} minute{}", if m == 1 { "" } else { "s" })
    } else if abs < 86400 {
        let h = abs / 3600;
        format!("{h} hour{}", if h == 1 { "" } else { "s" })
    } else if abs < 86400 * 30 {
        let d = abs / 86400;
        format!("{d} day{}", if d == 1 { "" } else { "s" })
    } else if abs < 86400 * 365 {
        let mo = abs / (86400 * 30);
        format!("{mo} month{}", if mo == 1 { "" } else { "s" })
    } else {
        let y = abs / (86400 * 365);
        format!("{y} year{}", if y == 1 { "" } else { "s" })
    };

    let label = if diff == 0 {
        "just now".to_string()
    } else if diff > 0 {
        format!("in {unit_str}")
    } else {
        format!("{unit_str} ago")
    };

    Ok(json!({
        "target": target.to_rfc3339(),
        "reference": reference.to_rfc3339(),
        "seconds_diff": diff,
        "output": label,
    }))
}

fn parse_hms(s: &str) -> KitResult<i64> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    match parts.len() {
        1 => parts[0]
            .parse::<i64>()
            .map_err(|_| KitError::ParseError(format!("Invalid seconds '{s}'"))),
        2 => {
            let m = parts[0]
                .parse::<i64>()
                .map_err(|_| KitError::ParseError(format!("Invalid minutes in '{s}'")))?;
            let sec = parts[1]
                .parse::<i64>()
                .map_err(|_| KitError::ParseError(format!("Invalid seconds in '{s}'")))?;
            Ok(m * 60 + sec)
        }
        3 => {
            let h = parts[0]
                .parse::<i64>()
                .map_err(|_| KitError::ParseError(format!("Invalid hours in '{s}'")))?;
            let m = parts[1]
                .parse::<i64>()
                .map_err(|_| KitError::ParseError(format!("Invalid minutes in '{s}'")))?;
            let sec = parts[2]
                .parse::<i64>()
                .map_err(|_| KitError::ParseError(format!("Invalid seconds in '{s}'")))?;
            Ok(h * 3600 + m * 60 + sec)
        }
        _ => Err(KitError::ParseError(format!("Invalid HH:MM:SS '{s}'"))),
    }
}

fn format_hms(total_seconds: i64) -> String {
    let sign = if total_seconds < 0 { "-" } else { "" };
    let abs = total_seconds.abs();
    let h = abs / 3600;
    let m = (abs % 3600) / 60;
    let s = abs % 60;
    format!("{sign}{h:02}:{m:02}:{s:02}")
}

fn time_calculator(params: &Value) -> KitResult<Value> {
    let t1 = parse_hms(get_str(params, &["time1", "a", "start"])?)?;
    let t2 = parse_hms(get_str(params, &["time2", "b", "delta"])?)?;
    let op = get_opt_str(params, &["operation", "op"]).unwrap_or("add");
    let res = if op == "sub" || op == "subtract" || op == "-" {
        t1 - t2
    } else {
        t1 + t2
    };
    Ok(json!({
        "seconds": res,
        "formatted": format_hms(res),
        "hours_decimal": res as f64 / 3600.0,
    }))
}

fn duration_calculator(params: &Value) -> KitResult<Value> {
    if let (Some(s1), Some(s2)) = (
        get_opt_str(params, &["start", "from"]),
        get_opt_str(params, &["end", "to"]),
    ) {
        let secs = if let (Ok(dt1), Ok(dt2)) = (parse_datetime_utc(s1), parse_datetime_utc(s2)) {
            (dt2 - dt1).num_seconds()
        } else {
            let t1 = NaiveTime::parse_from_str(s1.trim(), "%H:%M:%S")
                .or_else(|_| NaiveTime::parse_from_str(s1.trim(), "%H:%M"))
                .map_err(|e| KitError::ParseError(e.to_string()))?;
            let t2 = NaiveTime::parse_from_str(s2.trim(), "%H:%M:%S")
                .or_else(|_| NaiveTime::parse_from_str(s2.trim(), "%H:%M"))
                .map_err(|e| KitError::ParseError(e.to_string()))?;
            (t2 - t1).num_seconds()
        };
        return Ok(json!({
            "total_seconds": secs,
            "formatted": format_hms(secs),
            "minutes": secs as f64 / 60.0,
            "hours": secs as f64 / 3600.0,
        }));
    }

    let total_seconds = get_i64(params, &["seconds", "total_seconds"], 3665);
    Ok(json!({
        "total_seconds": total_seconds,
        "formatted": format_hms(total_seconds),
        "days": total_seconds as f64 / 86400.0,
        "hours": total_seconds as f64 / 3600.0,
        "minutes": total_seconds as f64 / 60.0,
    }))
}

fn age_calculator(params: &Value) -> KitResult<Value> {
    let birth = parse_naive_date(get_str(params, &["birth_date", "dob", "input"])?)?;
    let as_of = if let Some(s) = get_opt_str(params, &["as_of", "reference", "date"]) {
        parse_naive_date(s)?
    } else {
        Utc::now().date_naive()
    };
    if birth > as_of {
        return Err(KitError::InvalidInput(
            "Birth date cannot be after reference date".to_string(),
        ));
    }

    let mut years = as_of.year() - birth.year();
    let mut months = as_of.month() as i32 - birth.month() as i32;
    let mut days = as_of.day() as i32 - birth.day() as i32;
    if days < 0 {
        months -= 1;
        let prev_m = if as_of.month() == 1 {
            NaiveDate::from_ymd_opt(as_of.year() - 1, 12, 1)
        } else {
            NaiveDate::from_ymd_opt(as_of.year(), as_of.month() - 1, 1)
        }
        .expect("valid date");
        days += days_in_month(prev_m.year(), prev_m.month()) as i32;
    }
    if months < 0 {
        years -= 1;
        months += 12;
    }
    let total_days = (as_of - birth).num_days();

    Ok(json!({
        "birth_date": birth.to_string(),
        "as_of": as_of.to_string(),
        "years": years,
        "months": months,
        "days": days,
        "total_days": total_days,
        "total_weeks": total_days / 7,
    }))
}

fn countdown_timer(params: &Value) -> KitResult<Value> {
    let target = parse_datetime_utc(get_str(params, &["target", "datetime", "input"])?)?;
    let now = if let Some(r) = get_opt_str(params, &["now", "reference"]) {
        parse_datetime_utc(r)?
    } else {
        Utc::now()
    };
    let diff = (target - now).num_seconds();
    let remaining = diff.max(0);
    let days = remaining / 86400;
    let hours = (remaining % 86400) / 3600;
    let minutes = (remaining % 3600) / 60;
    let seconds = remaining % 60;
    Ok(json!({
        "target": target.to_rfc3339(),
        "expired": diff <= 0,
        "total_seconds_remaining": remaining,
        "days": days,
        "hours": hours,
        "minutes": minutes,
        "seconds": seconds,
        "formatted": format!("{days}d {hours:02}h {minutes:02}m {seconds:02}s"),
    }))
}

fn pomodoro_timer(params: &Value) -> KitResult<Value> {
    let focus_min = get_usize(params, &["focus_minutes", "work_minutes"], 25);
    let short_break = get_usize(params, &["short_break_minutes"], 5);
    let long_break = get_usize(params, &["long_break_minutes"], 15);
    let cycles = get_usize(params, &["cycles"], 4).max(1);

    let mut schedule = Vec::new();
    let mut total_minutes = 0usize;
    for i in 1..=cycles {
        schedule.push(json!({ "cycle": i, "phase": "focus", "minutes": focus_min }));
        total_minutes += focus_min;
        if i == cycles {
            schedule.push(json!({ "cycle": i, "phase": "long_break", "minutes": long_break }));
            total_minutes += long_break;
        } else {
            schedule.push(json!({ "cycle": i, "phase": "short_break", "minutes": short_break }));
            total_minutes += short_break;
        }
    }

    Ok(json!({
        "focus_minutes": focus_min,
        "short_break_minutes": short_break,
        "long_break_minutes": long_break,
        "cycles": cycles,
        "total_minutes": total_minutes,
        "schedule": schedule,
    }))
}

fn stopwatch(params: &Value) -> KitResult<Value> {
    let elapsed_ms = params
        .get("elapsed_ms")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let laps: Vec<u64> = params
        .get("laps_ms")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_u64()).collect())
        .unwrap_or_default();

    let total_secs = elapsed_ms / 1000;
    let ms = elapsed_ms % 1000;
    let formatted = format!("{}.{ms:03}", format_hms(total_secs as i64));
    let avg_lap_ms = if laps.is_empty() {
        0.0
    } else {
        laps.iter().sum::<u64>() as f64 / laps.len() as f64
    };

    Ok(json!({
        "elapsed_ms": elapsed_ms,
        "formatted": formatted,
        "lap_count": laps.len(),
        "avg_lap_ms": avg_lap_ms,
    }))
}

fn timer(params: &Value) -> KitResult<Value> {
    let duration_secs = get_i64(params, &["duration_seconds", "seconds"], 300).max(0);
    let elapsed_secs = get_i64(params, &["elapsed_seconds", "elapsed"], 0).max(0);
    let remaining = (duration_secs - elapsed_secs).max(0);
    let progress = if duration_secs > 0 {
        (elapsed_secs as f64 / duration_secs as f64).min(1.0)
    } else {
        1.0
    };
    Ok(json!({
        "duration_seconds": duration_secs,
        "elapsed_seconds": elapsed_secs,
        "remaining_seconds": remaining,
        "formatted_remaining": format_hms(remaining),
        "progress": (progress * 10000.0).round() / 10000.0,
        "finished": remaining == 0,
    }))
}
