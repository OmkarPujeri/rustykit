use num_bigint::BigUint;
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

use crate::{get_bool, get_f64, get_i64, get_opt_str, get_str, get_u64};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "scientific-calculator" | "scientific-calculator-pro" => scientific_calculator(params),
        "percentage-calculator" => percentage_calculator(params),
        "percentage-change" => percentage_change(params),
        "ratio-calculator" => ratio_calculator(params),
        "proportion-calculator" => proportion_calculator(params),
        "prime-checker" => prime_checker(params),
        "gcd-lcm" => gcd_lcm(params),
        "factorial-calculator" => factorial_calculator(params),
        "exponent-calculator" => exponent_calculator(params),
        "logarithm-calculator" => logarithm_calculator(params),
        "modulo-calculator" => modulo_calculator(params),
        "quadratic-solver" => quadratic_solver(params),
        "fraction-calculator" => fraction_calculator(params),
        "roman-numerals" => roman_numerals(params),
        "number-to-words" => number_to_words(params),
        "amount-in-words" => amount_in_words(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported math mode: {mode}"
        ))),
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Bang,
    LParen,
    RParen,
    Comma,
}

fn tokenize_expr(expr: &str) -> KitResult<Vec<Tok>> {
    let chars: Vec<char> = expr.chars().collect();
    let mut i = 0usize;
    let mut tokens = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            let start = i;
            let mut seen_dot = c == '.';
            i += 1;
            while i < chars.len() {
                let nc = chars[i];
                if nc.is_ascii_digit() {
                    i += 1;
                } else if nc == '.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else if (nc == 'e' || nc == 'E')
                    && i + 1 < chars.len()
                    && (chars[i + 1].is_ascii_digit()
                        || chars[i + 1] == '+'
                        || chars[i + 1] == '-')
                {
                    i += 1;
                    if chars[i] == '+' || chars[i] == '-' {
                        i += 1;
                    }
                } else {
                    break;
                }
            }
            let num_str: String = chars[start..i].iter().collect();
            let val = num_str
                .parse::<f64>()
                .map_err(|_| KitError::ParseError(format!("Invalid number '{num_str}'")))?;
            tokens.push(Tok::Num(val));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            tokens.push(Tok::Ident(ident.to_lowercase()));
            continue;
        }
        let tok = match c {
            '+' => Tok::Plus,
            '-' => Tok::Minus,
            '*' | '×' => Tok::Star,
            '/' | '÷' => Tok::Slash,
            '%' => Tok::Percent,
            '^' => Tok::Caret,
            '!' => Tok::Bang,
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            ',' => Tok::Comma,
            _ => {
                return Err(KitError::ParseError(format!(
                    "Unexpected character '{c}' in expression"
                )))
            }
        };
        tokens.push(tok);
        i += 1;
    }
    Ok(tokens)
}

struct ExprParser {
    tokens: Vec<Tok>,
    pos: usize,
    deg_mode: bool,
}

impl ExprParser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        let tok = self.tokens.get(self.pos).cloned();
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn parse_expr(&mut self) -> KitResult<f64> {
        let mut lhs = self.parse_term()?;
        while let Some(tok) = self.peek() {
            match tok {
                Tok::Plus => {
                    self.next();
                    lhs += self.parse_term()?;
                }
                Tok::Minus => {
                    self.next();
                    lhs -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_term(&mut self) -> KitResult<f64> {
        let mut lhs = self.parse_power()?;
        while let Some(tok) = self.peek() {
            match tok {
                Tok::Star => {
                    self.next();
                    lhs *= self.parse_power()?;
                }
                Tok::Slash => {
                    self.next();
                    let rhs = self.parse_power()?;
                    if rhs == 0.0 {
                        return Err(KitError::InvalidInput("Division by zero".to_string()));
                    }
                    lhs /= rhs;
                }
                Tok::Percent => {
                    self.next();
                    let rhs = self.parse_power()?;
                    if rhs == 0.0 {
                        return Err(KitError::InvalidInput("Modulo by zero".to_string()));
                    }
                    lhs %= rhs;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_power(&mut self) -> KitResult<f64> {
        let base = self.parse_unary()?;
        if matches!(self.peek(), Some(Tok::Caret)) {
            self.next();
            let exp = self.parse_power()?;
            Ok(base.powf(exp))
        } else {
            Ok(base)
        }
    }

    fn parse_unary(&mut self) -> KitResult<f64> {
        match self.peek() {
            Some(Tok::Plus) => {
                self.next();
                self.parse_unary()
            }
            Some(Tok::Minus) => {
                self.next();
                Ok(-self.parse_unary()?)
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> KitResult<f64> {
        let mut val = self.parse_primary()?;
        while matches!(self.peek(), Some(Tok::Bang)) {
            self.next();
            if val < 0.0 || val.fract() != 0.0 || val > 170.0 {
                return Err(KitError::InvalidInput(format!(
                    "Factorial requires non-negative integer <= 170, got {val}"
                )));
            }
            let n = val as u64;
            let mut acc = 1.0_f64;
            for k in 2..=n {
                acc *= k as f64;
            }
            val = acc;
        }
        Ok(val)
    }

    fn to_rad(&self, x: f64) -> f64 {
        if self.deg_mode {
            x.to_radians()
        } else {
            x
        }
    }

    fn from_rad(&self, x: f64) -> f64 {
        if self.deg_mode {
            x.to_degrees()
        } else {
            x
        }
    }

    fn parse_primary(&mut self) -> KitResult<f64> {
        match self.next() {
            Some(Tok::Num(n)) => Ok(n),
            Some(Tok::LParen) => {
                let inner = self.parse_expr()?;
                if !matches!(self.next(), Some(Tok::RParen)) {
                    return Err(KitError::ParseError("Missing closing ')'".to_string()));
                }
                Ok(inner)
            }
            Some(Tok::Ident(name)) => {
                if !matches!(self.peek(), Some(Tok::LParen)) {
                    return match name.as_str() {
                        "pi" => Ok(std::f64::consts::PI),
                        "e" => Ok(std::f64::consts::E),
                        "tau" => Ok(std::f64::consts::TAU),
                        _ => Err(KitError::ParseError(format!("Unknown identifier '{name}'"))),
                    };
                }
                self.next(); // consume '('
                let mut args = Vec::new();
                if !matches!(self.peek(), Some(Tok::RParen)) {
                    loop {
                        args.push(self.parse_expr()?);
                        if matches!(self.peek(), Some(Tok::Comma)) {
                            self.next();
                        } else {
                            break;
                        }
                    }
                }
                if !matches!(self.next(), Some(Tok::RParen)) {
                    return Err(KitError::ParseError(format!(
                        "Missing ')' after call to {name}"
                    )));
                }
                if args.is_empty() {
                    return Err(KitError::InvalidInput(format!(
                        "Function '{name}' requires at least 1 argument"
                    )));
                }
                let x = args[0];
                let res = match name.as_str() {
                    "sqrt" => {
                        if x < 0.0 {
                            return Err(KitError::InvalidInput("sqrt of negative number".to_string()));
                        }
                        x.sqrt()
                    }
                    "abs" => x.abs(),
                    "sin" => self.to_rad(x).sin(),
                    "cos" => self.to_rad(x).cos(),
                    "tan" => self.to_rad(x).tan(),
                    "asin" => {
                        if !(-1.0..=1.0).contains(&x) {
                            return Err(KitError::InvalidInput("asin domain is [-1, 1]".to_string()));
                        }
                        self.from_rad(x.asin())
                    }
                    "acos" => {
                        if !(-1.0..=1.0).contains(&x) {
                            return Err(KitError::InvalidInput("acos domain is [-1, 1]".to_string()));
                        }
                        self.from_rad(x.acos())
                    }
                    "atan" => self.from_rad(x.atan()),
                    "ln" => {
                        if x <= 0.0 {
                            return Err(KitError::InvalidInput("ln domain is > 0".to_string()));
                        }
                        x.ln()
                    }
                    "log10" | "log" => {
                        if x <= 0.0 {
                            return Err(KitError::InvalidInput("log10 domain is > 0".to_string()));
                        }
                        if args.len() == 2 {
                            let base = args[1];
                            if base <= 0.0 || (base - 1.0).abs() < f64::EPSILON {
                                return Err(KitError::InvalidInput("Invalid logarithm base".to_string()));
                            }
                            x.log(base)
                        } else {
                            x.log10()
                        }
                    }
                    "exp" => x.exp(),
                    "floor" => x.floor(),
                    "ceil" => x.ceil(),
                    "round" => x.round(),
                    "pow" => {
                        if args.len() != 2 {
                            return Err(KitError::InvalidInput("pow requires 2 arguments".to_string()));
                        }
                        x.powf(args[1])
                    }
                    "min" => args.into_iter().fold(f64::INFINITY, f64::min),
                    "max" => args.into_iter().fold(f64::NEG_INFINITY, f64::max),
                    _ => return Err(KitError::ParseError(format!("Unknown function '{name}'"))),
                };
                Ok(res)
            }
            other => Err(KitError::ParseError(format!(
                "Unexpected token in expression: {other:?}"
            ))),
        }
    }
}

pub fn eval_expression(expr: &str, deg_mode: bool) -> KitResult<f64> {
    let tokens = tokenize_expr(expr)?;
    if tokens.is_empty() {
        return Err(KitError::InvalidInput("Empty expression".to_string()));
    }
    let mut parser = ExprParser {
        tokens,
        pos: 0,
        deg_mode,
    };
    let val = parser.parse_expr()?;
    if parser.pos != parser.tokens.len() {
        return Err(KitError::ParseError(format!(
            "Unexpected trailing token: {:?}",
            parser.tokens[parser.pos]
        )));
    }
    if !val.is_finite() {
        return Err(KitError::ExecutionFailed("Result is not finite".to_string()));
    }
    Ok(val)
}

fn scientific_calculator(params: &Value) -> KitResult<Value> {
    let expr = get_str(params, &["expression", "input", "formula"])?;
    let angle_unit = get_opt_str(params, &["angle_unit", "mode"]).unwrap_or("rad");
    let deg_mode = get_bool(params, &["degrees", "deg"], false)
        || angle_unit.eq_ignore_ascii_case("deg")
        || angle_unit.eq_ignore_ascii_case("degrees");
    let result = eval_expression(expr, deg_mode)?;
    Ok(json!({
        "expression": expr,
        "angle_unit": if deg_mode { "deg" } else { "rad" },
        "result": result,
    }))
}

fn percentage_calculator(params: &Value) -> KitResult<Value> {
    let op = get_opt_str(params, &["operation", "mode"]).unwrap_or("percent_of");
    let a = get_f64(params, &["percent", "a", "x", "part", "value"], 25.0);
    let b = get_f64(params, &["of", "b", "y", "total", "whole"], 200.0);

    let result = match op {
        "what_percent" => {
            if b == 0.0 {
                return Err(KitError::InvalidInput("Total cannot be zero".to_string()));
            }
            (a / b) * 100.0
        }
        "increase" => b * (1.0 + a / 100.0),
        "decrease" => b * (1.0 - a / 100.0),
        _ => (a / 100.0) * b,
    };

    Ok(json!({
        "operation": op,
        "a": a,
        "b": b,
        "result": result,
    }))
}

fn percentage_change(params: &Value) -> KitResult<Value> {
    let from = get_f64(params, &["from", "old", "initial", "a"], 100.0);
    let to = get_f64(params, &["to", "new", "final", "b"], 125.0);
    if from == 0.0 {
        return Err(KitError::InvalidInput("Initial value cannot be zero".to_string()));
    }
    let diff = to - from;
    let pct = (diff / from.abs()) * 100.0;
    Ok(json!({
        "from": from,
        "to": to,
        "difference": diff,
        "percentage_change": pct,
        "direction": if diff > 0.0 { "increase" } else if diff < 0.0 { "decrease" } else { "unchanged" },
    }))
}

fn gcd_i64(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a
}

fn ratio_calculator(params: &Value) -> KitResult<Value> {
    let a = get_i64(params, &["a", "left", "width"], 16);
    let b = get_i64(params, &["b", "right", "height"], 9);
    if b == 0 {
        return Err(KitError::InvalidInput("Right side of ratio cannot be zero".to_string()));
    }
    let d = gcd_i64(a, b).max(1);
    let sa = a / d;
    let sb = b / d;
    let scaled = params.get("scale_a").and_then(|v| v.as_f64()).map(|na| na * (b as f64) / (a as f64));

    Ok(json!({
        "a": a,
        "b": b,
        "simplified": format!("{sa}:{sb}"),
        "simplified_a": sa,
        "simplified_b": sb,
        "decimal": a as f64 / b as f64,
        "scaled_b": scaled,
    }))
}

fn proportion_calculator(params: &Value) -> KitResult<Value> {
    // Solve a / b = c / d where one of a,b,c,d may be null/omitted
    let a = params.get("a").and_then(|v| v.as_f64());
    let b = params.get("b").and_then(|v| v.as_f64());
    let c = params.get("c").and_then(|v| v.as_f64());
    let d = params.get("d").and_then(|v| v.as_f64());

    match (a, b, c, d) {
        (Some(va), Some(vb), Some(vc), None) => {
            if va == 0.0 {
                return Err(KitError::InvalidInput("'a' cannot be zero".to_string()));
            }
            let vd = (vb * vc) / va;
            Ok(json!({ "solved": "d", "value": vd, "a": va, "b": vb, "c": vc, "d": vd }))
        }
        (Some(va), Some(vb), None, Some(vd)) => {
            if vb == 0.0 {
                return Err(KitError::InvalidInput("'b' cannot be zero".to_string()));
            }
            let vc = (va * vd) / vb;
            Ok(json!({ "solved": "c", "value": vc, "a": va, "b": vb, "c": vc, "d": vd }))
        }
        (Some(va), None, Some(vc), Some(vd)) => {
            if vc == 0.0 {
                return Err(KitError::InvalidInput("'c' cannot be zero".to_string()));
            }
            let vb = (va * vd) / vc;
            Ok(json!({ "solved": "b", "value": vb, "a": va, "b": vb, "c": vc, "d": vd }))
        }
        (None, Some(vb), Some(vc), Some(vd)) => {
            if vd == 0.0 {
                return Err(KitError::InvalidInput("'d' cannot be zero".to_string()));
            }
            let va = (vb * vc) / vd;
            Ok(json!({ "solved": "a", "value": va, "a": va, "b": vb, "c": vc, "d": vd }))
        }
        _ => Err(KitError::InvalidInput(
            "Provide exactly 3 of a, b, c, d to solve a/b = c/d".to_string(),
        )),
    }
}

fn is_prime_u64(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 {
        return true;
    }
    if n.is_multiple_of(2) || n.is_multiple_of(3) {
        return false;
    }
    let mut i = 5u64;
    while i * i <= n {
        if n.is_multiple_of(i) || n.is_multiple_of(i + 2) {
            return false;
        }
        i += 6;
    }
    true
}

fn prime_factors(mut n: u64) -> Vec<u64> {
    let mut factors = Vec::new();
    while n.is_multiple_of(2) {
        factors.push(2);
        n /= 2;
    }
    let mut d = 3u64;
    while d * d <= n {
        while n.is_multiple_of(d) {
            factors.push(d);
            n /= d;
        }
        d += 2;
    }
    if n > 1 {
        factors.push(n);
    }
    factors
}

fn prime_checker(params: &Value) -> KitResult<Value> {
    let n = get_u64(params, &["number", "n", "input", "value"], 29);
    let prime = is_prime_u64(n);
    let factors = if n >= 2 { prime_factors(n) } else { Vec::new() };
    let mut next_prime = n.saturating_add(1);
    while !is_prime_u64(next_prime) {
        next_prime += 1;
    }
    Ok(json!({
        "number": n,
        "is_prime": prime,
        "prime_factors": factors,
        "next_prime": next_prime,
    }))
}

fn gcd_lcm(params: &Value) -> KitResult<Value> {
    let nums: Vec<i64> = if let Some(arr) = params.get("numbers").and_then(|v| v.as_array()) {
        arr.iter().filter_map(|v| v.as_i64()).collect()
    } else {
        let a = get_i64(params, &["a", "x"], 24);
        let b = get_i64(params, &["b", "y"], 36);
        vec![a, b]
    };
    if nums.is_empty() {
        return Err(KitError::InvalidInput("Provide at least one integer".to_string()));
    }
    let mut g = nums[0].abs();
    let mut l = nums[0].abs() as i128;
    for &n in &nums[1..] {
        let abs_n = n.abs();
        g = gcd_i64(g, abs_n);
        if abs_n == 0 || l == 0 {
            l = 0;
        } else {
            let step_g = gcd_i64(l as i64, abs_n) as i128;
            l = (l / step_g) * (abs_n as i128);
        }
    }
    Ok(json!({
        "numbers": nums,
        "gcd": g,
        "lcm": l.to_string(),
    }))
}

fn factorial_calculator(params: &Value) -> KitResult<Value> {
    let n = get_u64(params, &["n", "number", "input", "value"], 10);
    if n > 2000 {
        return Err(KitError::InvalidInput(
            "n must be <= 2000 to avoid excessive output".to_string(),
        ));
    }
    let mut acc = BigUint::from(1u32);
    for k in 2..=n {
        acc *= k;
    }
    let s = acc.to_string();
    Ok(json!({
        "n": n,
        "factorial": s,
        "digits": s.len(),
    }))
}

fn exponent_calculator(params: &Value) -> KitResult<Value> {
    let base = get_f64(params, &["base", "x", "a"], 2.0);
    let exp = get_f64(params, &["exponent", "exp", "y", "b"], 10.0);
    let result = base.powf(exp);
    if !result.is_finite() {
        return Err(KitError::InvalidInput("Exponent result overflows float".to_string()));
    }
    Ok(json!({
        "base": base,
        "exponent": exp,
        "result": result,
    }))
}

fn logarithm_calculator(params: &Value) -> KitResult<Value> {
    let value = get_f64(params, &["value", "x", "input"], 100.0);
    let base = get_f64(params, &["base"], 10.0);
    if value <= 0.0 || base <= 0.0 || (base - 1.0).abs() < f64::EPSILON {
        return Err(KitError::InvalidInput(
            "Value must be > 0 and base must be > 0 and != 1".to_string(),
        ));
    }
    Ok(json!({
        "value": value,
        "base": base,
        "log_base": value.log(base),
        "ln": value.ln(),
        "log10": value.log10(),
        "log2": value.log2(),
    }))
}

fn modulo_calculator(params: &Value) -> KitResult<Value> {
    let a = get_f64(params, &["dividend", "a", "x"], 17.0);
    let b = get_f64(params, &["divisor", "b", "y"], 5.0);
    if b == 0.0 {
        return Err(KitError::InvalidInput("Divisor cannot be zero".to_string()));
    }
    let remainder = a % b;
    let euclidean_mod = ((a % b) + b.abs()) % b.abs();
    let quotient = (a / b).trunc();
    Ok(json!({
        "dividend": a,
        "divisor": b,
        "quotient": quotient,
        "remainder": remainder,
        "euclidean_mod": euclidean_mod,
    }))
}

fn quadratic_solver(params: &Value) -> KitResult<Value> {
    let a = get_f64(params, &["a"], 1.0);
    let b = get_f64(params, &["b"], -3.0);
    let c = get_f64(params, &["c"], 2.0);
    if a == 0.0 {
        if b == 0.0 {
            return Err(KitError::InvalidInput("'a' and 'b' cannot both be zero".to_string()));
        }
        let root = -c / b;
        return Ok(json!({
            "linear": true,
            "roots": [root],
        }));
    }
    let disc = b * b - 4.0 * a * c;
    let vertex_x = -b / (2.0 * a);
    let vertex_y = a * vertex_x * vertex_x + b * vertex_x + c;
    if disc > 0.0 {
        let s = disc.sqrt();
        let r1 = (-b + s) / (2.0 * a);
        let r2 = (-b - s) / (2.0 * a);
        Ok(json!({
            "discriminant": disc,
            "nature": "two_real_roots",
            "roots": [r1, r2],
            "vertex": [vertex_x, vertex_y],
        }))
    } else if disc == 0.0 {
        let r = -b / (2.0 * a);
        Ok(json!({
            "discriminant": 0.0,
            "nature": "one_real_root",
            "roots": [r],
            "vertex": [vertex_x, vertex_y],
        }))
    } else {
        let real = -b / (2.0 * a);
        let imag = (-disc).sqrt() / (2.0 * a).abs();
        Ok(json!({
            "discriminant": disc,
            "nature": "complex_roots",
            "roots": [format!("{real} + {imag}i"), format!("{real} - {imag}i")],
            "real": real,
            "imaginary": imag,
            "vertex": [vertex_x, vertex_y],
        }))
    }
}

fn fraction_calculator(params: &Value) -> KitResult<Value> {
    let n1 = get_i64(params, &["num1", "n1", "a"], 1);
    let d1 = get_i64(params, &["den1", "d1", "b"], 2);
    let n2 = get_i64(params, &["num2", "n2", "c"], 1);
    let d2 = get_i64(params, &["den2", "d2", "d"], 3);
    let op = get_opt_str(params, &["operation", "op"]).unwrap_or("add");
    if d1 == 0 || d2 == 0 {
        return Err(KitError::InvalidInput("Denominator cannot be zero".to_string()));
    }
    let (raw_n, raw_d) = match op {
        "sub" | "subtract" | "-" => (n1 * d2 - n2 * d1, d1 * d2),
        "mul" | "multiply" | "*" => (n1 * n2, d1 * d2),
        "div" | "divide" | "/" => {
            if n2 == 0 {
                return Err(KitError::InvalidInput("Cannot divide by zero fraction".to_string()));
            }
            (n1 * d2, d1 * n2)
        }
        _ => (n1 * d2 + n2 * d1, d1 * d2),
    };
    let sign = if raw_d < 0 { -1 } else { 1 };
    let g = gcd_i64(raw_n, raw_d).max(1);
    let num = (raw_n * sign) / g;
    let den = (raw_d * sign) / g;

    Ok(json!({
        "numerator": num,
        "denominator": den,
        "formatted": if den == 1 { num.to_string() } else { format!("{num}/{den}") },
        "decimal": num as f64 / den as f64,
    }))
}

fn int_to_roman(mut n: u64) -> KitResult<String> {
    if !(1..=3999).contains(&n) {
        return Err(KitError::InvalidInput(
            "Roman numerals support integers from 1 to 3999".to_string(),
        ));
    }
    let table = [
        (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"),
        (100, "C"), (90, "XC"), (50, "L"), (40, "XL"),
        (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
    ];
    let mut out = String::new();
    for (val, sym) in table {
        while n >= val {
            out.push_str(sym);
            n -= val;
        }
    }
    Ok(out)
}

fn roman_to_int(s: &str) -> KitResult<u64> {
    let val_of = |c: char| -> Option<u64> {
        match c {
            'I' => Some(1),
            'V' => Some(5),
            'X' => Some(10),
            'L' => Some(50),
            'C' => Some(100),
            'D' => Some(500),
            'M' => Some(1000),
            _ => None,
        }
    };
    let chars: Vec<char> = s.trim().to_uppercase().chars().collect();
    if chars.is_empty() {
        return Err(KitError::InvalidInput("Empty Roman numeral".to_string()));
    }
    let mut total = 0u64;
    for i in 0..chars.len() {
        let cur = val_of(chars[i]).ok_or_else(|| {
            KitError::ParseError(format!("Invalid Roman numeral character '{}'", chars[i]))
        })?;
        let next = chars.get(i + 1).and_then(|&c| val_of(c)).unwrap_or(0);
        if cur < next {
            total = total.saturating_sub(cur);
        } else {
            total += cur;
        }
    }
    if int_to_roman(total)? != chars.iter().collect::<String>() {
        return Err(KitError::ParseError(format!("Non-canonical Roman numeral '{s}'")));
    }
    Ok(total)
}

fn roman_numerals(params: &Value) -> KitResult<Value> {
    if let Some(n) = params.get("number").or_else(|| params.get("value")).and_then(|v| v.as_u64()) {
        let roman = int_to_roman(n)?;
        return Ok(json!({ "number": n, "roman": roman, "output": roman }));
    }
    let raw = get_str(params, &["input", "roman", "number"])?.trim();
    if let Ok(n) = raw.parse::<u64>() {
        let roman = int_to_roman(n)?;
        Ok(json!({ "number": n, "roman": roman, "output": roman }))
    } else {
        let n = roman_to_int(raw)?;
        Ok(json!({ "number": n, "roman": raw.to_uppercase(), "output": n }))
    }
}

fn below_thousand_words(n: u64) -> String {
    const ONES: [&str; 20] = [
        "", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
        "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen",
        "seventeen", "eighteen", "nineteen",
    ];
    const TENS: [&str; 10] = [
        "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    let mut parts = Vec::new();
    let hundreds = n / 100;
    let rem = n % 100;
    if hundreds > 0 {
        parts.push(format!("{} hundred", ONES[hundreds as usize]));
    }
    if rem >= 20 {
        let t = TENS[(rem / 10) as usize];
        let o = ONES[(rem % 10) as usize];
        if o.is_empty() {
            parts.push(t.to_string());
        } else {
            parts.push(format!("{t}-{o}"));
        }
    } else if rem > 0 {
        parts.push(ONES[rem as usize].to_string());
    }
    parts.join(" ")
}

pub fn integer_to_words(n: i64) -> String {
    if n == 0 {
        return "zero".to_string();
    }
    let neg = n < 0;
    let mut v = n.unsigned_abs();
    const SCALES: [&str; 6] = ["", "thousand", "million", "billion", "trillion", "quadrillion"];
    let mut groups = Vec::new();
    let mut scale_idx = 0usize;
    while v > 0 {
        let chunk = v % 1000;
        if chunk > 0 {
            let words = below_thousand_words(chunk);
            if SCALES[scale_idx].is_empty() {
                groups.push(words);
            } else {
                groups.push(format!("{words} {}", SCALES[scale_idx]));
            }
        }
        v /= 1000;
        scale_idx += 1;
    }
    groups.reverse();
    let joined = groups.join(" ");
    if neg {
        format!("minus {joined}")
    } else {
        joined
    }
}

fn number_to_words(params: &Value) -> KitResult<Value> {
    let n = get_i64(params, &["number", "input", "value"], 42);
    let words = integer_to_words(n);
    Ok(json!({
        "number": n,
        "output": words,
    }))
}

fn amount_in_words(params: &Value) -> KitResult<Value> {
    let amount = get_f64(params, &["amount", "value", "input"], 1234.56);
    let currency = get_opt_str(params, &["currency"]).unwrap_or("USD");
    let (major_unit, minor_unit) = match currency.to_uppercase().as_str() {
        "INR" => ("rupees", "paise"),
        "EUR" => ("euros", "cents"),
        "GBP" => ("pounds", "pence"),
        _ => ("dollars", "cents"),
    };
    let neg = amount < 0.0;
    let abs = amount.abs();
    let whole = abs.floor() as i64;
    let cents = ((abs - whole as f64) * 100.0).round() as i64;
    let mut parts = vec![format!("{} {major_unit}", integer_to_words(whole))];
    if cents > 0 {
        parts.push(format!("and {} {minor_unit}", integer_to_words(cents)));
    }
    let mut text = parts.join(" ");
    if neg {
        text = format!("minus {text}");
    }
    Ok(json!({
        "amount": amount,
        "currency": currency.to_uppercase(),
        "output": text,
    }))
}
