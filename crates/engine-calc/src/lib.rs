mod datetime;
mod finance_health_random;
mod math;
mod units;

use rustykit_core::{KitError, KitResult};
use serde_json::Value;

pub(crate) fn get_opt_str<'a>(params: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(s) = params.get(*k).and_then(|v| v.as_str()) {
            return Some(s);
        }
    }
    None
}

pub(crate) fn get_str<'a>(params: &'a Value, keys: &[&str]) -> KitResult<&'a str> {
    get_opt_str(params, keys).ok_or_else(|| {
        KitError::InvalidInput(format!(
            "Missing required string parameter ({})",
            keys.join(" | ")
        ))
    })
}

pub(crate) fn req_f64(params: &Value, keys: &[&str]) -> KitResult<f64> {
    for k in keys {
        if let Some(v) = params.get(*k) {
            if let Some(f) = v.as_f64() {
                return Ok(f);
            }
            if let Some(s) = v.as_str() {
                if let Ok(f) = s.trim().parse::<f64>() {
                    return Ok(f);
                }
            }
        }
    }
    Err(KitError::InvalidInput(format!(
        "Missing numeric parameter ({})",
        keys.join(" | ")
    )))
}

pub(crate) fn get_f64(params: &Value, keys: &[&str], default: f64) -> f64 {
    req_f64(params, keys).unwrap_or(default)
}

pub(crate) fn get_i64(params: &Value, keys: &[&str], default: i64) -> i64 {
    for k in keys {
        if let Some(v) = params.get(*k) {
            if let Some(i) = v.as_i64() {
                return i;
            }
            if let Some(f) = v.as_f64() {
                return f.round() as i64;
            }
            if let Some(s) = v.as_str() {
                if let Ok(i) = s.trim().parse::<i64>() {
                    return i;
                }
            }
        }
    }
    default
}

pub(crate) fn get_u64(params: &Value, keys: &[&str], default: u64) -> u64 {
    for k in keys {
        if let Some(v) = params.get(*k) {
            if let Some(u) = v.as_u64() {
                return u;
            }
            if let Some(s) = v.as_str() {
                if let Ok(u) = s.trim().parse::<u64>() {
                    return u;
                }
            }
        }
    }
    default
}

pub(crate) fn get_usize(params: &Value, keys: &[&str], default: usize) -> usize {
    get_u64(params, keys, default as u64) as usize
}

pub(crate) fn get_bool(params: &Value, keys: &[&str], default: bool) -> bool {
    for k in keys {
        if let Some(b) = params.get(*k).and_then(|v| v.as_bool()) {
            return b;
        }
    }
    default
}

/// Execute any unit converter, scientific/math calculator, date/time, finance, health, or random generator mode.
pub fn execute(mode: &str, params: Value) -> KitResult<Value> {
    match mode {
        "unit-converter"
        | "length-converter"
        | "weight-converter"
        | "temperature-converter"
        | "speed-converter"
        | "area-converter"
        | "volume-converter"
        | "bytes-converter"
        | "number-base-converter"
        | "px-to-rem"
        | "viewport-calculator"
        | "grid-calculator"
        | "golden-ratio"
        | "aspect-ratio"
        | "dpi-calculator"
        | "resolution-calculator" => units::handle(mode, &params),

        "scientific-calculator"
        | "scientific-calculator-pro"
        | "percentage-calculator"
        | "percentage-change"
        | "ratio-calculator"
        | "proportion-calculator"
        | "prime-checker"
        | "gcd-lcm"
        | "factorial-calculator"
        | "exponent-calculator"
        | "logarithm-calculator"
        | "modulo-calculator"
        | "quadratic-solver"
        | "fraction-calculator"
        | "roman-numerals"
        | "number-to-words"
        | "amount-in-words" => math::handle(mode, &params),

        "unix-timestamp"
        | "timestamp-converter"
        | "timezone-converter"
        | "world-clock"
        | "date-difference"
        | "working-days"
        | "add-days"
        | "week-number"
        | "iso-8601-formatter"
        | "relative-time"
        | "time-calculator"
        | "duration-calculator"
        | "age-calculator"
        | "countdown-timer"
        | "pomodoro-timer"
        | "stopwatch"
        | "timer" => datetime::handle(mode, &params),

        "loan-calculator"
        | "mortgage-calculator"
        | "emi-calculator"
        | "compound-interest"
        | "simple-interest"
        | "sip-calculator"
        | "cagr-calculator"
        | "inflation-calculator"
        | "savings-goal"
        | "rule-of-72"
        | "roi-calculator"
        | "roas-calculator"
        | "profit-margin"
        | "break-even-calculator"
        | "markup-calculator"
        | "revenue-calculator"
        | "commission-calculator"
        | "vat-calculator"
        | "discount-calculator"
        | "tip-calculator"
        | "split-bill"
        | "unit-price"
        | "salary-calculator"
        | "freelance-rate-calculator"
        | "invoice-hours"
        | "conversion-rate"
        | "ctr-calculator"
        | "cpm-calculator"
        | "cpc-calculator"
        | "fuel-cost-calculator"
        | "electricity-cost-calculator"
        | "bmi-calculator"
        | "calorie-calculator"
        | "pace-calculator"
        | "random-number"
        | "random-picker"
        | "random-color"
        | "random-name"
        | "dice-roller" => finance_health_random::handle(mode, &params),

        _ => Err(KitError::UnsupportedFormat(format!(
            "Unknown engine-calc mode: {mode}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_unit_converters_and_design_calcs() {
        assert_eq!(execute("length-converter", json!({ "value": 1.0, "from": "km", "to": "m" })).unwrap()["result"], 1000.0);
        assert!((execute("weight-converter", json!({ "value": 1.0, "from": "kg", "to": "g" })).unwrap()["result"].as_f64().unwrap() - 1000.0).abs() < 1e-6);
        assert!((execute("temperature-converter", json!({ "value": 100.0, "from": "C", "to": "F" })).unwrap()["result"].as_f64().unwrap() - 212.0).abs() < 1e-6);
        assert!((execute("speed-converter", json!({ "value": 36.0, "from": "km/h", "to": "m/s" })).unwrap()["result"].as_f64().unwrap() - 10.0).abs() < 1e-6);
        assert!((execute("area-converter", json!({ "value": 1.0, "from": "ha", "to": "m2" })).unwrap()["result"].as_f64().unwrap() - 10000.0).abs() < 1e-6);
        assert!((execute("volume-converter", json!({ "value": 1.0, "from": "l", "to": "ml" })).unwrap()["result"].as_f64().unwrap() - 1000.0).abs() < 1e-6);
        assert!((execute("bytes-converter", json!({ "value": 1.0, "from": "GiB", "to": "MiB" })).unwrap()["result"].as_f64().unwrap() - 1024.0).abs() < 1e-6);
        assert_eq!(execute("unit-converter", json!({ "category": "temperature", "value": 0, "from": "C", "to": "K" })).unwrap()["result"], 273.15);

        let nb = execute("number-base-converter", json!({ "input": "255", "from_base": 10, "to_base": 16 })).unwrap();
        assert_eq!(nb["hexadecimal"], "FF");
        assert_eq!(nb["binary"], "11111111");

        assert_eq!(execute("px-to-rem", json!({ "px": 24, "base": 16 })).unwrap()["rem"], 1.5);
        assert_eq!(execute("viewport-calculator", json!({ "px": 144, "viewport_width": 1440 })).unwrap()["vw"], 10.0);
        assert!(execute("grid-calculator", json!({ "container_width": 1200, "columns": 12, "gutter": 24 })).unwrap()["column_width"].as_f64().unwrap() > 0.0);
        assert!(execute("golden-ratio", json!({ "value": 100 })).unwrap()["larger"].as_f64().unwrap() > 161.0);
        assert_eq!(execute("aspect-ratio", json!({ "width": 1920, "height": 1080 })).unwrap()["ratio"], "16:9");
        assert!(execute("dpi-calculator", json!({ "width": 1920, "height": 1080, "diagonal": 24 })).unwrap()["ppi"].as_f64().unwrap() > 90.0);
        assert_eq!(execute("resolution-calculator", json!({ "width": 3840, "height": 2160 })).unwrap()["aspect_ratio"], "16:9");
    }

    #[test]
    fn test_scientific_and_math_modes() {
        let sci = execute("scientific-calculator-pro", json!({ "expression": "2 + 3 * 4 ^ 2 - sqrt(16) + 5!" })).unwrap();
        assert_eq!(sci["result"], 166.0);

        let deg = execute("scientific-calculator", json!({ "expression": "sin(30) + cos(60) + log10(100) + ln(e)", "angle_unit": "deg" })).unwrap();
        assert!((deg["result"].as_f64().unwrap() - 4.0).abs() < 1e-9);

        let extra = execute("scientific-calculator-pro", json!({ "expression": "abs(-7) % 4 + atan(1) * 0 + asin(0) + acos(1) + tan(0)" })).unwrap();
        assert_eq!(extra["result"], 3.0);

        assert_eq!(execute("percentage-calculator", json!({ "percent": 20, "of": 150 })).unwrap()["result"], 30.0);
        assert_eq!(execute("percentage-change", json!({ "from": 100, "to": 150 })).unwrap()["percentage_change"], 50.0);
        assert_eq!(execute("ratio-calculator", json!({ "a": 1920, "b": 1080 })).unwrap()["simplified"], "16:9");
        assert_eq!(execute("proportion-calculator", json!({ "a": 2, "b": 4, "c": 5 })).unwrap()["value"], 10.0);
        assert_eq!(execute("prime-checker", json!({ "number": 97 })).unwrap()["is_prime"], true);
        assert_eq!(execute("gcd-lcm", json!({ "a": 12, "b": 18 })).unwrap()["gcd"], 6);
        assert_eq!(execute("gcd-lcm", json!({ "a": 12, "b": 18 })).unwrap()["lcm"], "36");

        let fact = execute("factorial-calculator", json!({ "n": 30 })).unwrap();
        assert_eq!(fact["factorial"], "265252859812191058636308480000000");

        assert_eq!(execute("exponent-calculator", json!({ "base": 2, "exponent": 10 })).unwrap()["result"], 1024.0);
        assert_eq!(execute("logarithm-calculator", json!({ "value": 8, "base": 2 })).unwrap()["log_base"], 3.0);
        assert_eq!(execute("modulo-calculator", json!({ "dividend": 17, "divisor": 5 })).unwrap()["remainder"], 2.0);
        assert_eq!(execute("quadratic-solver", json!({ "a": 1, "b": -5, "c": 6 })).unwrap()["roots"], json!([3.0, 2.0]));
        assert_eq!(execute("fraction-calculator", json!({ "num1": 1, "den1": 2, "num2": 1, "den2": 3, "operation": "add" })).unwrap()["formatted"], "5/6");
        assert_eq!(execute("roman-numerals", json!({ "number": 1994 })).unwrap()["roman"], "MCMXCIV");
        assert_eq!(execute("roman-numerals", json!({ "input": "MCMXCIV" })).unwrap()["number"], 1994);
        assert_eq!(execute("number-to-words", json!({ "number": 1234 })).unwrap()["output"], "one thousand two hundred thirty-four");
        assert_eq!(execute("amount-in-words", json!({ "amount": 42.5, "currency": "USD" })).unwrap()["output"], "forty-two dollars and fifty cents");
    }

    #[test]
    fn test_datetime_modes() {
        let ts = execute("unix-timestamp", json!({ "input": "1700000000" })).unwrap();
        assert_eq!(ts["unix_seconds"], 1700000000);
        assert!(execute("timestamp-converter", json!({ "input": "2025-01-01T00:00:00Z" })).unwrap()["unix_seconds"].as_i64().is_some());

        let tz = execute("timezone-converter", json!({ "from_tz": "UTC", "to_tz": "Asia/Kolkata", "datetime": "2025-01-01 12:00:00" })).unwrap();
        assert!(tz["target_formatted"].as_str().unwrap().contains("17:30:00"));

        assert_eq!(execute("world-clock", json!({ "zones": ["UTC", "Asia/Tokyo"] })).unwrap()["clocks"].as_array().unwrap().len(), 2);
        assert_eq!(execute("date-difference", json!({ "start": "2025-01-01", "end": "2025-01-11" })).unwrap()["total_days"], 10);
        assert_eq!(execute("working-days", json!({ "start": "2025-01-06", "end": "2025-01-12" })).unwrap()["working_days"], 5);
        assert_eq!(execute("add-days", json!({ "date": "2025-01-01", "days": 10 })).unwrap()["result_date"], "2025-01-11");
        assert_eq!(execute("week-number", json!({ "date": "2025-01-06" })).unwrap()["iso_week"], 2);
        assert!(execute("iso-8601-formatter", json!({ "input": "1700000000" })).unwrap()["iso_basic"].as_str().unwrap().ends_with('Z'));
        assert_eq!(execute("relative-time", json!({ "input": "2025-01-01T02:00:00Z", "reference": "2025-01-01T00:00:00Z" })).unwrap()["output"], "in 2 hours");
        assert_eq!(execute("time-calculator", json!({ "time1": "01:30:00", "time2": "00:45:00", "operation": "add" })).unwrap()["formatted"], "02:15:00");
        assert_eq!(execute("duration-calculator", json!({ "seconds": 3665 })).unwrap()["formatted"], "01:01:05");
        assert_eq!(execute("age-calculator", json!({ "birth_date": "2000-01-01", "as_of": "2025-01-01" })).unwrap()["years"], 25);
        assert_eq!(execute("countdown-timer", json!({ "target": "2025-01-02T00:00:00Z", "now": "2025-01-01T00:00:00Z" })).unwrap()["days"], 1);
        assert_eq!(execute("pomodoro-timer", json!({ "cycles": 2 })).unwrap()["total_minutes"], 70);
        assert_eq!(execute("stopwatch", json!({ "elapsed_ms": 65250 })).unwrap()["formatted"], "00:01:05.250");
        assert_eq!(execute("timer", json!({ "duration_seconds": 100, "elapsed_seconds": 25 })).unwrap()["remaining_seconds"], 75);
    }

    #[test]
    fn test_finance_health_and_random_modes() {
        assert!(execute("loan-calculator", json!({ "principal": 100000, "annual_rate": 6, "years": 10 })).unwrap()["monthly_payment"].as_f64().unwrap() > 1100.0);
        assert!(execute("mortgage-calculator", json!({ "home_price": 400000, "down_payment": 80000, "annual_rate": 5.5, "years": 30 })).unwrap()["monthly_payment"].as_f64().unwrap() > 1800.0);
        assert!(execute("emi-calculator", json!({ "principal": 50000, "annual_rate": 10, "months": 24 })).unwrap()["emi"].as_f64().unwrap() > 2000.0);
        assert!(execute("compound-interest", json!({ "principal": 1000, "annual_rate": 10, "years": 2, "compounds_per_year": 1 })).unwrap()["future_value"] == 1210.0);
        assert_eq!(execute("simple-interest", json!({ "principal": 1000, "annual_rate": 5, "years": 2 })).unwrap()["interest"], 100.0);
        assert!(execute("sip-calculator", json!({ "monthly_investment": 1000, "annual_rate": 12, "years": 10 })).unwrap()["future_value"].as_f64().unwrap() > 200000.0);
        assert!((execute("cagr-calculator", json!({ "start_value": 100, "end_value": 400, "years": 2 })).unwrap()["cagr_percent"].as_f64().unwrap() - 100.0).abs() < 1e-6);
        assert!(execute("inflation-calculator", json!({ "amount": 100, "inflation_rate": 10, "years": 1 })).unwrap()["future_equivalent_cost"] == 110.0);
        assert!(execute("savings-goal", json!({ "goal": 12000, "current_savings": 0, "annual_rate": 0, "years": 1 })).unwrap()["required_monthly_savings"] == 1000.0);
        assert_eq!(execute("rule-of-72", json!({ "rate": 8 })).unwrap()["years_to_double_rule72"], 9.0);
        assert_eq!(execute("roi-calculator", json!({ "invested": 1000, "returned": 1250 })).unwrap()["roi_percent"], 25.0);
        assert_eq!(execute("roas-calculator", json!({ "revenue": 4000, "ad_spend": 1000 })).unwrap()["roas"], 4.0);
        assert_eq!(execute("profit-margin", json!({ "cost": 60, "revenue": 100 })).unwrap()["profit_margin_percent"], 40.0);
        assert_eq!(execute("break-even-calculator", json!({ "fixed_costs": 1000, "price": 50, "variable_cost": 30 })).unwrap()["break_even_units"], 50.0);
        assert_eq!(execute("markup-calculator", json!({ "cost": 50, "markup_percent": 50 })).unwrap()["selling_price"], 75.0);
        assert_eq!(execute("revenue-calculator", json!({ "price": 20, "units": 50 })).unwrap()["gross_revenue"], 1000.0);
        assert_eq!(execute("commission-calculator", json!({ "sales": 5000, "rate": 10, "base_pay": 1000 })).unwrap()["total_pay"], 1500.0);
        assert_eq!(execute("vat-calculator", json!({ "amount": 100, "rate": 20 })).unwrap()["gross_amount"], 120.0);
        assert_eq!(execute("discount-calculator", json!({ "price": 200, "discount": 25 })).unwrap()["final_price"], 150.0);
        assert_eq!(execute("tip-calculator", json!({ "bill": 100, "tip_percent": 20, "people": 2 })).unwrap()["per_person"], 60.0);
        assert_eq!(execute("split-bill", json!({ "bill": 100, "tip_percent": 10, "people": 2 })).unwrap()["per_person"], 55.0);
        assert_eq!(execute("unit-price", json!({ "price": 10, "quantity": 4 })).unwrap()["unit_price"], 2.5);
        assert_eq!(execute("salary-calculator", json!({ "amount": 120000, "period": "annual" })).unwrap()["monthly"], 10000.0);
        assert!(execute("freelance-rate-calculator", json!({ "target_income": 90000 })).unwrap()["hourly_rate"].as_f64().unwrap() > 0.0);
        assert_eq!(execute("invoice-hours", json!({ "hours": 10, "hourly_rate": 50 })).unwrap()["total"], 500.0);
        assert_eq!(execute("conversion-rate", json!({ "conversions": 25, "visitors": 500 })).unwrap()["conversion_rate_percent"], 5.0);
        assert_eq!(execute("ctr-calculator", json!({ "clicks": 50, "impressions": 1000 })).unwrap()["ctr_percent"], 5.0);
        assert_eq!(execute("cpm-calculator", json!({ "cost": 200, "impressions": 50000 })).unwrap()["cpm"], 4.0);
        assert_eq!(execute("cpc-calculator", json!({ "cost": 200, "clicks": 100 })).unwrap()["cpc"], 2.0);
        assert_eq!(execute("fuel-cost-calculator", json!({ "distance": 300, "efficiency": 30, "fuel_price": 4 })).unwrap()["total_cost"], 40.0);
        assert_eq!(execute("electricity-cost-calculator", json!({ "watts": 1000, "hours_per_day": 5, "rate_per_kwh": 0.2, "days": 10 })).unwrap()["period_cost"], 10.0);
        assert_eq!(execute("bmi-calculator", json!({ "weight_kg": 70, "height_cm": 175 })).unwrap()["category"], "Normal weight");
        assert!(execute("calorie-calculator", json!({ "weight_kg": 70, "height_cm": 175, "age": 30 })).unwrap()["tdee"].as_f64().unwrap() > 2000.0);
        assert_eq!(execute("pace-calculator", json!({ "distance_km": 10, "minutes": 50 })).unwrap()["pace_per_km"], "5:00");

        let rn = execute("random-number", json!({ "min": 1, "max": 10, "count": 3, "seed": 42 })).unwrap();
        assert_eq!(rn["numbers"].as_array().unwrap().len(), 3);
        assert!(execute("random-picker", json!({ "items": ["a", "b", "c"], "seed": 42 })).unwrap()["picked"].is_string());
        assert!(execute("random-color", json!({ "seed": 42 })).unwrap()["color"]["hex"].as_str().unwrap().starts_with('#'));
        assert_eq!(execute("random-name", json!({ "count": 4, "seed": 42 })).unwrap()["names"].as_array().unwrap().len(), 4);
        assert_eq!(execute("dice-roller", json!({ "sides": 6, "count": 3, "seed": 42 })).unwrap()["rolls"].as_array().unwrap().len(), 3);
    }
}
