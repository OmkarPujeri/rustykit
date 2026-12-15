use rustykit_core::{KitError, KitResult};
use serde_json::{json, Map, Value};

use crate::{get_f64, get_opt_str, get_str, get_usize, req_f64};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "unit-converter" => unit_converter(params),
        "length-converter" => convert_category(params, "length"),
        "weight-converter" => convert_category(params, "weight"),
        "temperature-converter" => temperature_converter(params),
        "speed-converter" => convert_category(params, "speed"),
        "area-converter" => convert_category(params, "area"),
        "volume-converter" => convert_category(params, "volume"),
        "bytes-converter" => bytes_converter(params),
        "number-base-converter" => number_base_converter(params),
        "px-to-rem" => px_to_rem(params),
        "viewport-calculator" => viewport_calculator(params),
        "grid-calculator" => grid_calculator(params),
        "golden-ratio" => golden_ratio(params),
        "aspect-ratio" => aspect_ratio(params),
        "dpi-calculator" => dpi_calculator(params),
        "resolution-calculator" => resolution_calculator(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported unit mode: {mode}"
        ))),
    }
}

fn factor_for(category: &str, unit: &str) -> Option<f64> {
    let u = unit.trim().to_lowercase();
    match category {
        "length" => match u.as_str() {
            "m" | "meter" | "meters" => Some(1.0),
            "km" | "kilometer" | "kilometers" => Some(1000.0),
            "cm" | "centimeter" | "centimeters" => Some(0.01),
            "mm" | "millimeter" | "millimeters" => Some(0.001),
            "um" | "micrometer" => Some(1e-6),
            "nm" | "nanometer" => Some(1e-9),
            "mi" | "mile" | "miles" => Some(1609.344),
            "yd" | "yard" | "yards" => Some(0.9144),
            "ft" | "foot" | "feet" => Some(0.3048),
            "in" | "inch" | "inches" => Some(0.0254),
            "nmi" | "nautical_mile" => Some(1852.0),
            _ => None,
        },
        "weight" | "mass" => match u.as_str() {
            "kg" | "kilogram" | "kilograms" => Some(1.0),
            "g" | "gram" | "grams" => Some(0.001),
            "mg" | "milligram" | "milligrams" => Some(1e-6),
            "t" | "tonne" | "metric_ton" => Some(1000.0),
            "lb" | "lbs" | "pound" | "pounds" => Some(0.45359237),
            "oz" | "ounce" | "ounces" => Some(0.028349523125),
            "st" | "stone" => Some(6.35029318),
            _ => None,
        },
        "speed" => match u.as_str() {
            "m/s" | "mps" => Some(1.0),
            "km/h" | "kph" | "kmh" => Some(1.0 / 3.6),
            "mph" | "mi/h" => Some(0.44704),
            "knot" | "knots" | "kt" => Some(1852.0 / 3600.0),
            "ft/s" | "fps" => Some(0.3048),
            _ => None,
        },
        "area" => match u.as_str() {
            "m2" | "sqm" | "m^2" => Some(1.0),
            "km2" | "sqkm" | "km^2" => Some(1_000_000.0),
            "cm2" | "sqcm" => Some(0.0001),
            "mm2" | "sqmm" => Some(1e-6),
            "ha" | "hectare" | "hectares" => Some(10_000.0),
            "acre" | "acres" => Some(4046.8564224),
            "ft2" | "sqft" => Some(0.09290304),
            "in2" | "sqin" => Some(0.00064516),
            "mi2" | "sqmi" => Some(2_589_988.110336),
            _ => None,
        },
        "volume" => match u.as_str() {
            "l" | "liter" | "liters" => Some(1.0),
            "ml" | "milliliter" | "milliliters" => Some(0.001),
            "m3" | "cum" | "m^3" => Some(1000.0),
            "gal" | "gallon" | "us_gal" => Some(3.785411784),
            "qt" | "quart" => Some(0.946352946),
            "pt" | "pint" => Some(0.473176473),
            "cup" | "cups" => Some(0.2365882365),
            "fl_oz" | "floz" => Some(0.0295735295625),
            _ => None,
        },
        _ => None,
    }
}

fn convert_category(params: &Value, category: &str) -> KitResult<Value> {
    let val = req_f64(params, &["value", "input", "amount"])?;
    let from = get_str(params, &["from", "from_unit"])?;
    let to = get_str(params, &["to", "to_unit"])?;
    let f_from = factor_for(category, from)
        .ok_or_else(|| KitError::InvalidInput(format!("Unknown {category} unit: '{from}'")))?;
    let f_to = factor_for(category, to)
        .ok_or_else(|| KitError::InvalidInput(format!("Unknown {category} unit: '{to}'")))?;
    let result = val * f_from / f_to;
    Ok(json!({
        "category": category,
        "value": val,
        "from": from,
        "to": to,
        "result": result,
    }))
}

fn unit_converter(params: &Value) -> KitResult<Value> {
    let category = get_opt_str(params, &["category", "type"]).unwrap_or("length");
    match category.to_lowercase().as_str() {
        "temperature" | "temp" => temperature_converter(params),
        "bytes" | "data" | "storage" => bytes_converter(params),
        cat => convert_category(params, cat),
    }
}

fn to_kelvin(val: f64, unit: &str) -> KitResult<f64> {
    match unit.trim().to_lowercase().as_str() {
        "c" | "celsius" | "°c" => Ok(val + 273.15),
        "f" | "fahrenheit" | "°f" => Ok((val - 32.0) * 5.0 / 9.0 + 273.15),
        "k" | "kelvin" => Ok(val),
        "r" | "rankine" => Ok(val * 5.0 / 9.0),
        _ => Err(KitError::InvalidInput(format!(
            "Unknown temperature unit: '{unit}'"
        ))),
    }
}

fn from_kelvin(k: f64, unit: &str) -> KitResult<f64> {
    match unit.trim().to_lowercase().as_str() {
        "c" | "celsius" | "°c" => Ok(k - 273.15),
        "f" | "fahrenheit" | "°f" => Ok((k - 273.15) * 9.0 / 5.0 + 32.0),
        "k" | "kelvin" => Ok(k),
        "r" | "rankine" => Ok(k * 9.0 / 5.0),
        _ => Err(KitError::InvalidInput(format!(
            "Unknown temperature unit: '{unit}'"
        ))),
    }
}

fn temperature_converter(params: &Value) -> KitResult<Value> {
    let val = req_f64(params, &["value", "input", "temperature"])?;
    let from = get_str(params, &["from", "from_unit"])?;
    let to = get_str(params, &["to", "to_unit"])?;
    let kelvin = to_kelvin(val, from)?;
    let result = from_kelvin(kelvin, to)?;
    Ok(json!({
        "value": val,
        "from": from,
        "to": to,
        "result": result,
        "celsius": kelvin - 273.15,
        "fahrenheit": (kelvin - 273.15) * 9.0 / 5.0 + 32.0,
        "kelvin": kelvin,
    }))
}

fn bytes_factor(unit: &str) -> Option<f64> {
    match unit.trim().to_lowercase().as_str() {
        "b" | "byte" | "bytes" => Some(1.0),
        "bit" | "bits" => Some(0.125),
        "kb" => Some(1_000.0),
        "mb" => Some(1_000_000.0),
        "gb" => Some(1_000_000_000.0),
        "tb" => Some(1_000_000_000_000.0),
        "pb" => Some(1_000_000_000_000_000.0),
        "kib" => Some(1024.0),
        "mib" => Some(1024.0_f64.powi(2)),
        "gib" => Some(1024.0_f64.powi(3)),
        "tib" => Some(1024.0_f64.powi(4)),
        "pib" => Some(1024.0_f64.powi(5)),
        _ => None,
    }
}

fn bytes_converter(params: &Value) -> KitResult<Value> {
    let val = req_f64(params, &["value", "input", "size"])?;
    let from = get_opt_str(params, &["from", "from_unit"]).unwrap_or("B");
    let to = get_opt_str(params, &["to", "to_unit"]).unwrap_or("MB");
    let f_from = bytes_factor(from)
        .ok_or_else(|| KitError::InvalidInput(format!("Unknown byte unit: '{from}'")))?;
    let f_to = bytes_factor(to)
        .ok_or_else(|| KitError::InvalidInput(format!("Unknown byte unit: '{to}'")))?;
    let bytes = val * f_from;
    let result = bytes / f_to;
    Ok(json!({
        "value": val,
        "from": from,
        "to": to,
        "result": result,
        "bytes": bytes,
        "kb": bytes / 1_000.0,
        "mb": bytes / 1_000_000.0,
        "gb": bytes / 1_000_000_000.0,
        "kib": bytes / 1024.0,
        "mib": bytes / 1024.0_f64.powi(2),
        "gib": bytes / 1024.0_f64.powi(3),
    }))
}

fn number_base_converter(params: &Value) -> KitResult<Value> {
    let raw = if let Some(s) = get_opt_str(params, &["input", "value", "number"]) {
        s.trim().to_string()
    } else if let Some(n) = params.get("value").or_else(|| params.get("input")).and_then(|v| v.as_i64()) {
        n.to_string()
    } else {
        return Err(KitError::InvalidInput("Missing 'input' or 'value'".to_string()));
    };
    let from_base = params
        .get("from_base")
        .or_else(|| params.get("from"))
        .and_then(|v| v.as_u64())
        .unwrap_or(10) as u32;
    if !(2..=36).contains(&from_base) {
        return Err(KitError::InvalidInput("from_base must be 2..=36".to_string()));
    }

    let cleaned = raw
        .trim_start_matches("0x")
        .trim_start_matches("0X")
        .trim_start_matches("0b")
        .trim_start_matches("0B")
        .trim_start_matches("0o")
        .trim_start_matches("0O");

    let n = i128::from_str_radix(cleaned, from_base)
        .map_err(|e| KitError::ParseError(format!("Invalid base-{from_base} integer '{raw}': {e}")))?;

    let to_base = params
        .get("to_base")
        .or_else(|| params.get("to"))
        .and_then(|v| v.as_u64())
        .map(|b| b as u32);

    let to_radix = |val: i128, radix: u32| -> String {
        if val == 0 {
            return "0".to_string();
        }
        let neg = val < 0;
        let mut v = val.unsigned_abs();
        let mut digits = Vec::new();
        while v > 0 {
            let rem = (v % radix as u128) as u32;
            digits.push(char::from_digit(rem, radix).unwrap_or('0').to_ascii_uppercase());
            v /= radix as u128;
        }
        if neg {
            digits.push('-');
        }
        digits.into_iter().rev().collect()
    };

    let custom = to_base
        .filter(|b| (2..=36).contains(b))
        .map(|b| to_radix(n, b));

    Ok(json!({
        "decimal": n.to_string(),
        "binary": to_radix(n, 2),
        "octal": to_radix(n, 8),
        "hexadecimal": to_radix(n, 16),
        "result": custom.unwrap_or_else(|| n.to_string()),
    }))
}

fn px_to_rem(params: &Value) -> KitResult<Value> {
    let base = params.get("base").and_then(|v| v.as_f64()).unwrap_or(16.0);
    if base <= 0.0 {
        return Err(KitError::InvalidInput("Base font size must be > 0".to_string()));
    }
    if let Some(rem) = params.get("rem").and_then(|v| v.as_f64()) {
        let px = rem * base;
        return Ok(json!({ "px": px, "rem": rem, "base": base }));
    }
    let px = req_f64(params, &["px", "value", "input"])?;
    let rem = px / base;
    Ok(json!({
        "px": px,
        "rem": rem,
        "em": rem,
        "base": base,
        "css": format!("{rem}rem"),
    }))
}

fn viewport_calculator(params: &Value) -> KitResult<Value> {
    let vw_width = params.get("viewport_width").and_then(|v| v.as_f64()).unwrap_or(1440.0);
    let vw_height = params.get("viewport_height").and_then(|v| v.as_f64()).unwrap_or(900.0);
    let px = req_f64(params, &["px", "value", "input"])?;
    let vw = (px / vw_width) * 100.0;
    let vh = (px / vw_height) * 100.0;
    Ok(json!({
        "px": px,
        "viewport_width": vw_width,
        "viewport_height": vw_height,
        "vw": (vw * 10000.0).round() / 10000.0,
        "vh": (vh * 10000.0).round() / 10000.0,
    }))
}

fn grid_calculator(params: &Value) -> KitResult<Value> {
    let container_width = get_f64(params, &["container_width", "width"], 1200.0);
    let columns = get_usize(params, &["columns", "cols"], 12).max(1);
    let gutter = get_f64(params, &["gutter", "gap"], 24.0);
    let margin = get_f64(params, &["margin", "padding"], 0.0);

    let usable = container_width - 2.0 * margin;
    let total_gutters = gutter * (columns.saturating_sub(1) as f64);
    let col_width = (usable - total_gutters) / columns as f64;

    Ok(json!({
        "container_width": container_width,
        "columns": columns,
        "gutter": gutter,
        "margin": margin,
        "column_width": col_width,
        "usable_width": usable,
        "css": format!("grid-template-columns: repeat({columns}, minmax(0, 1fr)); gap: {gutter}px;"),
    }))
}

fn golden_ratio(params: &Value) -> KitResult<Value> {
    const PHI: f64 = std::f64::consts::GOLDEN_RATIO;
    let value = get_f64(params, &["value", "input", "base"], 100.0);
    let larger = value * PHI;
    let smaller = value / PHI;
    let scale_up: Vec<f64> = (0..6).map(|i| (value * PHI.powi(i)).round()).collect();
    let scale_down: Vec<f64> = (1..=4).map(|i| (value / PHI.powi(i)).round()).collect();
    Ok(json!({
        "phi": PHI,
        "base": value,
        "larger": larger,
        "smaller": smaller,
        "scale_up": scale_up,
        "scale_down": scale_down,
    }))
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a.max(1)
}

fn aspect_ratio(params: &Value) -> KitResult<Value> {
    let width = get_f64(params, &["width", "w"], 1920.0);
    let height = get_f64(params, &["height", "h"], 1080.0);
    if width <= 0.0 || height <= 0.0 {
        return Err(KitError::InvalidInput("Width and height must be positive".to_string()));
    }

    if let Some(target_w) = params.get("target_width").and_then(|v| v.as_f64()) {
        let target_h = target_w * height / width;
        return Ok(json!({
            "width": width,
            "height": height,
            "target_width": target_w,
            "target_height": target_h,
        }));
    }
    if let Some(target_h) = params.get("target_height").and_then(|v| v.as_f64()) {
        let target_w = target_h * width / height;
        return Ok(json!({
            "width": width,
            "height": height,
            "target_width": target_w,
            "target_height": target_h,
        }));
    }

    let wi = width.round() as u64;
    let hi = height.round() as u64;
    let d = gcd_u64(wi, hi);
    Ok(json!({
        "width": width,
        "height": height,
        "ratio": format!("{}:{}", wi / d, hi / d),
        "ratio_w": wi / d,
        "ratio_h": hi / d,
        "decimal": width / height,
    }))
}

fn dpi_calculator(params: &Value) -> KitResult<Value> {
    let width_px = get_f64(params, &["width", "width_px"], 1920.0);
    let height_px = get_f64(params, &["height", "height_px"], 1080.0);
    let diagonal_in = get_f64(params, &["diagonal", "diagonal_inches", "size"], 24.0);
    if diagonal_in <= 0.0 {
        return Err(KitError::InvalidInput("Diagonal inches must be > 0".to_string()));
    }
    let diag_px = (width_px.powi(2) + height_px.powi(2)).sqrt();
    let ppi = diag_px / diagonal_in;
    let dot_pitch_mm = 25.4 / ppi;
    Ok(json!({
        "ppi": (ppi * 100.0).round() / 100.0,
        "dpi": (ppi * 100.0).round() / 100.0,
        "diagonal_pixels": diag_px,
        "dot_pitch_mm": (dot_pitch_mm * 1000.0).round() / 1000.0,
        "megapixels": ((width_px * height_px) / 1_000_000.0 * 100.0).round() / 100.0,
    }))
}

fn resolution_calculator(params: &Value) -> KitResult<Value> {
    let width = get_f64(params, &["width", "w"], 1920.0);
    let height = get_f64(params, &["height", "h"], 1080.0);
    let scale = params.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
    let total_px = width * height;
    let wi = width.round() as u64;
    let hi = height.round() as u64;
    let d = gcd_u64(wi, hi);

    let mut presets = Map::new();
    for (label, sw, sh) in [
        ("720p", 1280.0, 720.0),
        ("1080p", 1920.0, 1080.0),
        ("1440p", 2560.0, 1440.0),
        ("4K", 3840.0, 2160.0),
    ] {
        presets.insert(label.to_string(), json!({ "width": sw, "height": sh }));
    }

    Ok(json!({
        "width": width,
        "height": height,
        "scaled_width": width * scale,
        "scaled_height": height * scale,
        "total_pixels": total_px,
        "megapixels": (total_px / 1_000_000.0 * 100.0).round() / 100.0,
        "aspect_ratio": format!("{}:{}", wi / d, hi / d),
        "presets": presets,
    }))
}
