use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

use crate::{get_bool, get_f64, get_i64, get_opt_str, get_usize};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "loan-calculator" | "mortgage-calculator" | "emi-calculator" => loan_calc(mode, params),
        "compound-interest" => compound_interest(params),
        "simple-interest" => simple_interest(params),
        "sip-calculator" => sip_calculator(params),
        "cagr-calculator" => cagr_calculator(params),
        "inflation-calculator" => inflation_calculator(params),
        "savings-goal" => savings_goal(params),
        "rule-of-72" => rule_of_72(params),
        "roi-calculator" => roi_calculator(params),
        "roas-calculator" => roas_calculator(params),
        "profit-margin" => profit_margin(params),
        "break-even-calculator" => break_even_calculator(params),
        "markup-calculator" => markup_calculator(params),
        "revenue-calculator" => revenue_calculator(params),
        "commission-calculator" => commission_calculator(params),
        "vat-calculator" => vat_calculator(params),
        "discount-calculator" => discount_calculator(params),
        "tip-calculator" => tip_calculator(params),
        "split-bill" => split_bill(params),
        "unit-price" => unit_price(params),
        "salary-calculator" => salary_calculator(params),
        "freelance-rate-calculator" => freelance_rate_calculator(params),
        "invoice-hours" => invoice_hours(params),
        "conversion-rate" => conversion_rate(params),
        "ctr-calculator" => ctr_calculator(params),
        "cpm-calculator" => cpm_calculator(params),
        "cpc-calculator" => cpc_calculator(params),
        "fuel-cost-calculator" => fuel_cost_calculator(params),
        "electricity-cost-calculator" => electricity_cost_calculator(params),
        "bmi-calculator" => bmi_calculator(params),
        "calorie-calculator" => calorie_calculator(params),
        "pace-calculator" => pace_calculator(params),
        "random-number" => random_number(params),
        "random-picker" => random_picker(params),
        "random-color" => random_color(params),
        "random-name" => random_name(params),
        "dice-roller" => dice_roller(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported finance/health/random mode: {mode}"
        ))),
    }
}

fn r2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

fn loan_calc(mode: &str, params: &Value) -> KitResult<Value> {
    let price = get_f64(params, &["principal", "amount", "loan_amount", "home_price"], 100_000.0);
    let down_payment = get_f64(params, &["down_payment"], 0.0);
    let principal = (price - down_payment).max(0.0);
    let annual_rate = get_f64(params, &["annual_rate", "rate", "interest_rate"], 6.0);
    let months = if let Some(m) = params.get("months").and_then(|v| v.as_f64()) {
        m.max(1.0)
    } else {
        get_f64(params, &["years", "tenure_years"], 10.0).max(0.1) * 12.0
    };

    let n = months.round() as usize;
    let r = (annual_rate / 100.0) / 12.0;
    let monthly_payment = if r == 0.0 {
        principal / n as f64
    } else {
        let factor = (1.0 + r).powi(n as i32);
        principal * (r * factor) / (factor - 1.0)
    };
    let total_payment = monthly_payment * n as f64;
    let total_interest = total_payment - principal;

    Ok(json!({
        "mode": mode,
        "principal": r2(principal),
        "annual_rate": annual_rate,
        "months": n,
        "monthly_payment": r2(monthly_payment),
        "emi": r2(monthly_payment),
        "total_payment": r2(total_payment),
        "total_interest": r2(total_interest),
    }))
}

fn compound_interest(params: &Value) -> KitResult<Value> {
    let principal = get_f64(params, &["principal", "amount", "p"], 10_000.0);
    let rate = get_f64(params, &["annual_rate", "rate", "r"], 8.0) / 100.0;
    let years = get_f64(params, &["years", "time", "t"], 5.0);
    let n = get_f64(params, &["compounds_per_year", "n"], 12.0).max(1.0);
    let monthly_contrib = get_f64(params, &["monthly_contribution", "pmt"], 0.0);

    let future_principal = principal * (1.0 + rate / n).powf(n * years);
    let future_contrib = if monthly_contrib > 0.0 {
        let rm = rate / 12.0;
        let m = years * 12.0;
        if rm == 0.0 {
            monthly_contrib * m
        } else {
            monthly_contrib * (((1.0 + rm).powf(m) - 1.0) / rm)
        }
    } else {
        0.0
    };
    let total = future_principal + future_contrib;
    let total_contributed = principal + monthly_contrib * years * 12.0;
    let interest_earned = total - total_contributed;

    Ok(json!({
        "principal": r2(principal),
        "total_contributed": r2(total_contributed),
        "future_value": r2(total),
        "interest_earned": r2(interest_earned),
        "years": years,
    }))
}

fn simple_interest(params: &Value) -> KitResult<Value> {
    let principal = get_f64(params, &["principal", "amount", "p"], 10_000.0);
    let rate = get_f64(params, &["annual_rate", "rate", "r"], 5.0);
    let years = get_f64(params, &["years", "time", "t"], 3.0);
    let interest = principal * (rate / 100.0) * years;
    let total = principal + interest;
    Ok(json!({
        "principal": r2(principal),
        "rate": rate,
        "years": years,
        "interest": r2(interest),
        "total_amount": r2(total),
    }))
}

fn sip_calculator(params: &Value) -> KitResult<Value> {
    let monthly = get_f64(params, &["monthly_investment", "monthly", "amount"], 500.0);
    let annual_rate = get_f64(params, &["annual_rate", "rate", "return_rate"], 12.0);
    let years = get_f64(params, &["years", "duration"], 10.0);
    let months = (years * 12.0).round() as i32;
    let r = (annual_rate / 100.0) / 12.0;
    let invested = monthly * months as f64;
    let future_value = if r == 0.0 {
        invested
    } else {
        monthly * (((1.0 + r).powi(months) - 1.0) / r) * (1.0 + r)
    };
    let wealth_gain = future_value - invested;
    Ok(json!({
        "monthly_investment": r2(monthly),
        "years": years,
        "invested_amount": r2(invested),
        "estimated_returns": r2(wealth_gain),
        "future_value": r2(future_value),
    }))
}

fn cagr_calculator(params: &Value) -> KitResult<Value> {
    let start = get_f64(params, &["start_value", "initial", "beginning"], 10_000.0);
    let end = get_f64(params, &["end_value", "final", "ending"], 20_000.0);
    let years = get_f64(params, &["years", "periods", "n"], 5.0);
    if start <= 0.0 || years <= 0.0 {
        return Err(KitError::InvalidInput(
            "start_value and years must be positive".to_string(),
        ));
    }
    let cagr = (end / start).powf(1.0 / years) - 1.0;
    Ok(json!({
        "start_value": start,
        "end_value": end,
        "years": years,
        "cagr_percent": r2(cagr * 100.0),
        "cagr_decimal": cagr,
        "total_growth_percent": r2(((end - start) / start) * 100.0),
    }))
}

fn inflation_calculator(params: &Value) -> KitResult<Value> {
    let amount = get_f64(params, &["amount", "value", "present_value"], 1000.0);
    let rate = get_f64(params, &["inflation_rate", "rate"], 3.0) / 100.0;
    let years = get_f64(params, &["years"], 10.0);
    let future_cost = amount * (1.0 + rate).powf(years);
    let purchasing_power = amount / (1.0 + rate).powf(years);
    Ok(json!({
        "amount": r2(amount),
        "inflation_rate_percent": rate * 100.0,
        "years": years,
        "future_equivalent_cost": r2(future_cost),
        "future_purchasing_power": r2(purchasing_power),
    }))
}

fn savings_goal(params: &Value) -> KitResult<Value> {
    let goal = get_f64(params, &["goal", "target", "amount"], 50_000.0);
    let current = get_f64(params, &["current_savings", "initial"], 5_000.0);
    let annual_rate = get_f64(params, &["annual_rate", "rate"], 5.0) / 100.0;
    let years = get_f64(params, &["years"], 5.0).max(0.1);
    let months = years * 12.0;
    let r = annual_rate / 12.0;
    let future_current = current * (1.0 + r).powf(months);
    let shortfall = (goal - future_current).max(0.0);
    let required_monthly = if r == 0.0 {
        shortfall / months
    } else {
        shortfall * r / ((1.0 + r).powf(months) - 1.0)
    };
    Ok(json!({
        "goal": r2(goal),
        "current_savings": r2(current),
        "years": years,
        "required_monthly_savings": r2(required_monthly),
    }))
}

fn rule_of_72(params: &Value) -> KitResult<Value> {
    let rate = get_f64(params, &["rate", "annual_rate", "return_rate"], 8.0);
    if rate <= 0.0 {
        return Err(KitError::InvalidInput("Rate must be positive".to_string()));
    }
    let approx_years = 72.0 / rate;
    let exact_years = 2.0_f64.ln() / (1.0 + rate / 100.0).ln();
    Ok(json!({
        "rate_percent": rate,
        "years_to_double_rule72": r2(approx_years),
        "years_to_double_exact": r2(exact_years),
    }))
}

fn roi_calculator(params: &Value) -> KitResult<Value> {
    let invested = get_f64(params, &["cost", "invested", "investment"], 1000.0);
    let returned = get_f64(params, &["returned", "revenue", "final_value"], 1500.0);
    if invested == 0.0 {
        return Err(KitError::InvalidInput("Investment cannot be zero".to_string()));
    }
    let net_profit = returned - invested;
    let roi = (net_profit / invested) * 100.0;
    Ok(json!({
        "invested": r2(invested),
        "returned": r2(returned),
        "net_profit": r2(net_profit),
        "roi_percent": r2(roi),
    }))
}

fn roas_calculator(params: &Value) -> KitResult<Value> {
    let revenue = get_f64(params, &["revenue", "ad_revenue"], 5000.0);
    let ad_spend = get_f64(params, &["ad_spend", "spend", "cost"], 1000.0);
    if ad_spend == 0.0 {
        return Err(KitError::InvalidInput("Ad spend cannot be zero".to_string()));
    }
    let roas = revenue / ad_spend;
    Ok(json!({
        "revenue": r2(revenue),
        "ad_spend": r2(ad_spend),
        "roas": r2(roas),
        "roas_percent": r2(roas * 100.0),
    }))
}

fn profit_margin(params: &Value) -> KitResult<Value> {
    let cost = get_f64(params, &["cost", "cogs"], 60.0);
    let revenue = get_f64(params, &["revenue", "price", "selling_price"], 100.0);
    if revenue == 0.0 {
        return Err(KitError::InvalidInput("Revenue cannot be zero".to_string()));
    }
    let profit = revenue - cost;
    let margin = (profit / revenue) * 100.0;
    let markup = if cost != 0.0 {
        (profit / cost) * 100.0
    } else {
        0.0
    };
    Ok(json!({
        "cost": r2(cost),
        "revenue": r2(revenue),
        "gross_profit": r2(profit),
        "profit_margin_percent": r2(margin),
        "markup_percent": r2(markup),
    }))
}

fn break_even_calculator(params: &Value) -> KitResult<Value> {
    let fixed_costs = get_f64(params, &["fixed_costs", "fixed"], 10_000.0);
    let price = get_f64(params, &["price", "unit_price"], 50.0);
    let variable_cost = get_f64(params, &["variable_cost", "unit_cost"], 30.0);
    let contribution = price - variable_cost;
    if contribution <= 0.0 {
        return Err(KitError::InvalidInput(
            "Price per unit must exceed variable cost per unit".to_string(),
        ));
    }
    let units = fixed_costs / contribution;
    let revenue = units * price;
    Ok(json!({
        "fixed_costs": r2(fixed_costs),
        "contribution_margin_per_unit": r2(contribution),
        "break_even_units": units.ceil(),
        "break_even_units_exact": r2(units),
        "break_even_revenue": r2(revenue),
    }))
}

fn markup_calculator(params: &Value) -> KitResult<Value> {
    let cost = get_f64(params, &["cost"], 50.0);
    let markup_pct = get_f64(params, &["markup_percent", "markup"], 40.0);
    let price = cost * (1.0 + markup_pct / 100.0);
    let profit = price - cost;
    let margin = if price != 0.0 { (profit / price) * 100.0 } else { 0.0 };
    Ok(json!({
        "cost": r2(cost),
        "markup_percent": markup_pct,
        "selling_price": r2(price),
        "profit": r2(profit),
        "profit_margin_percent": r2(margin),
    }))
}

fn revenue_calculator(params: &Value) -> KitResult<Value> {
    let price = get_f64(params, &["price", "unit_price"], 29.0);
    let units = get_f64(params, &["units", "quantity", "customers"], 100.0);
    let cost_per_unit = get_f64(params, &["cost_per_unit", "unit_cost"], 0.0);
    let gross_revenue = price * units;
    let total_cost = cost_per_unit * units;
    let net = gross_revenue - total_cost;
    Ok(json!({
        "price": r2(price),
        "units": units,
        "gross_revenue": r2(gross_revenue),
        "total_cost": r2(total_cost),
        "net_revenue": r2(net),
    }))
}

fn commission_calculator(params: &Value) -> KitResult<Value> {
    let sales = get_f64(params, &["sales", "amount", "revenue"], 10_000.0);
    let rate = get_f64(params, &["rate", "commission_rate"], 10.0);
    let base = get_f64(params, &["base_pay", "base"], 0.0);
    let commission = sales * (rate / 100.0);
    Ok(json!({
        "sales": r2(sales),
        "rate_percent": rate,
        "commission": r2(commission),
        "total_pay": r2(base + commission),
    }))
}

fn vat_calculator(params: &Value) -> KitResult<Value> {
    let amount = get_f64(params, &["amount", "price"], 100.0);
    let rate = get_f64(params, &["rate", "vat_rate", "tax_rate"], 20.0);
    let inclusive = get_bool(params, &["inclusive", "includes_vat"], false);
    if inclusive {
        let net = amount / (1.0 + rate / 100.0);
        let vat = amount - net;
        Ok(json!({
            "gross_amount": r2(amount),
            "net_amount": r2(net),
            "vat_amount": r2(vat),
            "rate_percent": rate,
            "mode": "exclusive_from_inclusive",
        }))
    } else {
        let vat = amount * (rate / 100.0);
        let gross = amount + vat;
        Ok(json!({
            "net_amount": r2(amount),
            "vat_amount": r2(vat),
            "gross_amount": r2(gross),
            "rate_percent": rate,
            "mode": "add_vat",
        }))
    }
}

fn discount_calculator(params: &Value) -> KitResult<Value> {
    let original = get_f64(params, &["price", "original_price", "amount"], 100.0);
    let discount_pct = get_f64(params, &["discount", "discount_percent", "percent"], 20.0);
    let tax_pct = get_f64(params, &["tax_percent", "tax"], 0.0);
    let saved = original * (discount_pct / 100.0);
    let discounted = original - saved;
    let tax = discounted * (tax_pct / 100.0);
    let final_price = discounted + tax;
    Ok(json!({
        "original_price": r2(original),
        "discount_percent": discount_pct,
        "savings": r2(saved),
        "discounted_price": r2(discounted),
        "tax_amount": r2(tax),
        "final_price": r2(final_price),
    }))
}

fn tip_calculator(params: &Value) -> KitResult<Value> {
    let bill = get_f64(params, &["bill", "amount", "subtotal"], 85.0);
    let tip_pct = get_f64(params, &["tip_percent", "tip"], 18.0);
    let people = get_usize(params, &["people", "split"], 1).max(1);
    let tip_amount = bill * (tip_pct / 100.0);
    let total = bill + tip_amount;
    Ok(json!({
        "bill": r2(bill),
        "tip_percent": tip_pct,
        "tip_amount": r2(tip_amount),
        "total": r2(total),
        "people": people,
        "per_person": r2(total / people as f64),
        "tip_per_person": r2(tip_amount / people as f64),
    }))
}

fn split_bill(params: &Value) -> KitResult<Value> {
    let bill = get_f64(params, &["bill", "total", "amount"], 120.0);
    let tip_pct = get_f64(params, &["tip_percent", "tip"], 15.0);
    let tax_pct = get_f64(params, &["tax_percent", "tax"], 0.0);
    let people = get_usize(params, &["people", "count", "guests"], 4).max(1);
    let tip = bill * (tip_pct / 100.0);
    let tax = bill * (tax_pct / 100.0);
    let grand_total = bill + tip + tax;
    Ok(json!({
        "subtotal": r2(bill),
        "tip": r2(tip),
        "tax": r2(tax),
        "grand_total": r2(grand_total),
        "people": people,
        "per_person": r2(grand_total / people as f64),
    }))
}

fn unit_price(params: &Value) -> KitResult<Value> {
    let price = get_f64(params, &["price", "total_price"], 12.99);
    let quantity = get_f64(params, &["quantity", "units", "size"], 10.0);
    if quantity <= 0.0 {
        return Err(KitError::InvalidInput("Quantity must be > 0".to_string()));
    }
    let per_unit = price / quantity;
    Ok(json!({
        "price": price,
        "quantity": quantity,
        "unit_price": (per_unit * 10000.0).round() / 10000.0,
    }))
}

fn salary_calculator(params: &Value) -> KitResult<Value> {
    let amount = get_f64(params, &["amount", "salary"], 100_000.0);
    let period = get_opt_str(params, &["period", "from"]).unwrap_or("annual");
    let hours_per_week = get_f64(params, &["hours_per_week"], 40.0).max(1.0);
    let weeks_per_year = get_f64(params, &["weeks_per_year"], 52.0).max(1.0);

    let annual = match period.to_lowercase().as_str() {
        "hourly" => amount * hours_per_week * weeks_per_year,
        "daily" => amount * 5.0 * weeks_per_year,
        "weekly" => amount * weeks_per_year,
        "biweekly" => amount * (weeks_per_year / 2.0),
        "monthly" => amount * 12.0,
        _ => amount,
    };

    Ok(json!({
        "annual": r2(annual),
        "monthly": r2(annual / 12.0),
        "biweekly": r2(annual / (weeks_per_year / 2.0)),
        "weekly": r2(annual / weeks_per_year),
        "daily": r2(annual / (5.0 * weeks_per_year)),
        "hourly": r2(annual / (hours_per_week * weeks_per_year)),
    }))
}

fn freelance_rate_calculator(params: &Value) -> KitResult<Value> {
    let target_annual = get_f64(params, &["target_income", "annual_income"], 100_000.0);
    let expenses = get_f64(params, &["annual_expenses", "expenses"], 10_000.0);
    let tax_pct = get_f64(params, &["tax_rate", "tax_percent"], 25.0);
    let billable_hours_per_week = get_f64(params, &["billable_hours_per_week"], 30.0).max(1.0);
    let working_weeks = get_f64(params, &["working_weeks"], 48.0).max(1.0);

    let tax_mult = (1.0 - tax_pct / 100.0).max(0.1);
    let gross_needed = (target_annual / tax_mult) + expenses;
    let total_hours = billable_hours_per_week * working_weeks;
    let hourly = gross_needed / total_hours;

    Ok(json!({
        "gross_revenue_needed": r2(gross_needed),
        "total_billable_hours": total_hours,
        "hourly_rate": r2(hourly),
        "daily_rate_8h": r2(hourly * 8.0),
        "weekly_rate": r2(hourly * billable_hours_per_week),
    }))
}

fn invoice_hours(params: &Value) -> KitResult<Value> {
    let rate = get_f64(params, &["hourly_rate", "rate"], 100.0);
    let tax_pct = get_f64(params, &["tax_percent", "tax"], 0.0);
    let total_hours = if let Some(entries) = params.get("entries").and_then(|v| v.as_array()) {
        entries.iter().filter_map(|e| e.as_f64()).sum()
    } else {
        let h = get_f64(params, &["hours"], 40.0);
        let m = get_f64(params, &["minutes"], 0.0);
        h + m / 60.0
    };
    let subtotal = total_hours * rate;
    let tax = subtotal * (tax_pct / 100.0);
    Ok(json!({
        "total_hours": r2(total_hours),
        "hourly_rate": r2(rate),
        "subtotal": r2(subtotal),
        "tax": r2(tax),
        "total": r2(subtotal + tax),
    }))
}

fn conversion_rate(params: &Value) -> KitResult<Value> {
    let conversions = get_f64(params, &["conversions", "successes"], 50.0);
    let visitors = get_f64(params, &["visitors", "sessions", "total"], 2000.0);
    if visitors <= 0.0 {
        return Err(KitError::InvalidInput("Visitors must be > 0".to_string()));
    }
    let rate = (conversions / visitors) * 100.0;
    Ok(json!({
        "conversions": conversions,
        "visitors": visitors,
        "conversion_rate_percent": r2(rate),
    }))
}

fn ctr_calculator(params: &Value) -> KitResult<Value> {
    let clicks = get_f64(params, &["clicks"], 150.0);
    let impressions = get_f64(params, &["impressions"], 10_000.0);
    if impressions <= 0.0 {
        return Err(KitError::InvalidInput("Impressions must be > 0".to_string()));
    }
    Ok(json!({
        "clicks": clicks,
        "impressions": impressions,
        "ctr_percent": r2((clicks / impressions) * 100.0),
    }))
}

fn cpm_calculator(params: &Value) -> KitResult<Value> {
    let cost = get_f64(params, &["cost", "spend"], 500.0);
    let impressions = get_f64(params, &["impressions"], 100_000.0);
    if impressions <= 0.0 {
        return Err(KitError::InvalidInput("Impressions must be > 0".to_string()));
    }
    let cpm = (cost / impressions) * 1000.0;
    Ok(json!({
        "cost": r2(cost),
        "impressions": impressions,
        "cpm": r2(cpm),
    }))
}

fn cpc_calculator(params: &Value) -> KitResult<Value> {
    let cost = get_f64(params, &["cost", "spend"], 500.0);
    let clicks = get_f64(params, &["clicks"], 250.0);
    if clicks <= 0.0 {
        return Err(KitError::InvalidInput("Clicks must be > 0".to_string()));
    }
    Ok(json!({
        "cost": r2(cost),
        "clicks": clicks,
        "cpc": r2(cost / clicks),
    }))
}

fn fuel_cost_calculator(params: &Value) -> KitResult<Value> {
    let distance = get_f64(params, &["distance", "miles", "km"], 300.0);
    let efficiency = get_f64(params, &["efficiency", "mpg", "km_per_liter"], 30.0);
    let fuel_price = get_f64(params, &["fuel_price", "price_per_unit"], 3.5);
    if efficiency <= 0.0 {
        return Err(KitError::InvalidInput("Efficiency must be > 0".to_string()));
    }
    let fuel_needed = distance / efficiency;
    let total_cost = fuel_needed * fuel_price;
    Ok(json!({
        "distance": distance,
        "fuel_needed": r2(fuel_needed),
        "total_cost": r2(total_cost),
        "cost_per_unit_distance": (total_cost / distance.max(1.0) * 1000.0).round() / 1000.0,
    }))
}

fn electricity_cost_calculator(params: &Value) -> KitResult<Value> {
    let watts = get_f64(params, &["watts", "power_watts"], 1500.0);
    let hours_per_day = get_f64(params, &["hours_per_day", "hours"], 8.0);
    let rate_per_kwh = get_f64(params, &["rate_per_kwh", "cost_per_kwh"], 0.15);
    let days = get_f64(params, &["days"], 30.0);

    let kwh_per_day = (watts / 1000.0) * hours_per_day;
    let daily_cost = kwh_per_day * rate_per_kwh;
    let period_kwh = kwh_per_day * days;
    let period_cost = daily_cost * days;
    Ok(json!({
        "kwh_per_day": r2(kwh_per_day),
        "daily_cost": r2(daily_cost),
        "period_kwh": r2(period_kwh),
        "period_cost": r2(period_cost),
        "annual_cost": r2(daily_cost * 365.0),
    }))
}

fn bmi_calculator(params: &Value) -> KitResult<Value> {
    let unit = get_opt_str(params, &["unit", "system"]).unwrap_or("metric");
    let (weight_kg, height_m) = if unit.eq_ignore_ascii_case("imperial") {
        let lbs = get_f64(params, &["weight_lbs", "weight"], 160.0);
        let inches = get_f64(params, &["height_in", "height"], 70.0);
        (lbs * 0.45359237, inches * 0.0254)
    } else {
        let kg = get_f64(params, &["weight_kg", "weight"], 70.0);
        let h_cm = get_f64(params, &["height_cm", "height"], 175.0);
        let m = if h_cm > 3.0 { h_cm / 100.0 } else { h_cm };
        (kg, m)
    };
    if height_m <= 0.0 || weight_kg <= 0.0 {
        return Err(KitError::InvalidInput("Height and weight must be > 0".to_string()));
    }
    let bmi = weight_kg / (height_m * height_m);
    let category = if bmi < 18.5 {
        "Underweight"
    } else if bmi < 25.0 {
        "Normal weight"
    } else if bmi < 30.0 {
        "Overweight"
    } else {
        "Obese"
    };
    Ok(json!({
        "bmi": r2(bmi),
        "category": category,
        "healthy_weight_min_kg": r2(18.5 * height_m * height_m),
        "healthy_weight_max_kg": r2(24.9 * height_m * height_m),
    }))
}

fn calorie_calculator(params: &Value) -> KitResult<Value> {
    let weight_kg = get_f64(params, &["weight_kg", "weight"], 70.0);
    let height_cm = get_f64(params, &["height_cm", "height"], 175.0);
    let age = get_f64(params, &["age"], 30.0);
    let sex = get_opt_str(params, &["sex", "gender"]).unwrap_or("male");
    let activity = get_opt_str(params, &["activity", "activity_level"]).unwrap_or("moderate");

    // Mifflin-St Jeor equation
    let base = 10.0 * weight_kg + 6.25 * height_cm - 5.0 * age;
    let bmr = if sex.eq_ignore_ascii_case("female") || sex.eq_ignore_ascii_case("f") {
        base - 161.0
    } else {
        base + 5.0
    };
    let mult = match activity.to_lowercase().as_str() {
        "sedentary" => 1.2,
        "light" => 1.375,
        "active" | "very_active" => 1.725,
        "extra_active" | "athlete" => 1.9,
        _ => 1.55,
    };
    let tdee = bmr * mult;
    Ok(json!({
        "bmr": r2(bmr),
        "tdee": r2(tdee),
        "mild_loss": r2(tdee - 250.0),
        "weight_loss": r2(tdee - 500.0),
        "weight_gain": r2(tdee + 500.0),
    }))
}

fn pace_calculator(params: &Value) -> KitResult<Value> {
    let distance_km = get_f64(params, &["distance_km", "distance"], 10.0);
    let minutes = get_f64(params, &["minutes", "duration_minutes"], 50.0);
    if distance_km <= 0.0 || minutes <= 0.0 {
        return Err(KitError::InvalidInput(
            "distance_km and minutes must be > 0".to_string(),
        ));
    }
    let pace_min_per_km = minutes / distance_km;
    let pace_min_per_mile = minutes / (distance_km * 0.621371);
    let fmt_pace = |p: f64| -> String {
        let total_s = (p * 60.0).round() as i64;
        format!("{}:{:02}", total_s / 60, total_s % 60)
    };
    let speed_kmh = distance_km / (minutes / 60.0);
    Ok(json!({
        "distance_km": distance_km,
        "duration_minutes": minutes,
        "pace_per_km": fmt_pace(pace_min_per_km),
        "pace_per_mile": fmt_pace(pace_min_per_mile),
        "speed_kmh": r2(speed_kmh),
        "speed_mph": r2(speed_kmh * 0.621371),
    }))
}

fn rng_from_params(params: &Value) -> rand::rngs::StdRng {
    match params.get("seed").and_then(|v| v.as_u64()) {
        Some(s) => SeedableRng::seed_from_u64(s),
        None => SeedableRng::from_entropy(),
    }
}

fn random_number(params: &Value) -> KitResult<Value> {
    let min = get_i64(params, &["min", "low"], 1);
    let max = get_i64(params, &["max", "high"], 100);
    if min > max {
        return Err(KitError::InvalidInput("min cannot exceed max".to_string()));
    }
    let count = get_usize(params, &["count"], 1).clamp(1, 500);
    let mut rng = rng_from_params(params);
    let numbers: Vec<i64> = (0..count).map(|_| rng.gen_range(min..=max)).collect();
    Ok(json!({
        "value": numbers[0],
        "numbers": numbers,
        "min": min,
        "max": max,
    }))
}

fn random_picker(params: &Value) -> KitResult<Value> {
    let items: Vec<String> = if let Some(arr) = params.get("items").and_then(|v| v.as_array()) {
        arr.iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect()
    } else if let Some(s) = get_opt_str(params, &["input", "items", "options"]) {
        s.split([',', '\n'])
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect()
    } else {
        return Err(KitError::InvalidInput("Provide 'items' array or 'input' string".to_string()));
    };
    if items.is_empty() {
        return Err(KitError::InvalidInput("No items to pick from".to_string()));
    }
    let count = get_usize(params, &["count"], 1).clamp(1, items.len());
    let mut rng = rng_from_params(params);
    let mut pool = items.clone();
    pool.shuffle(&mut rng);
    let picked: Vec<String> = pool.into_iter().take(count).collect();
    Ok(json!({
        "picked": picked[0],
        "picks": picked,
        "pool_size": items.len(),
    }))
}

fn random_color(params: &Value) -> KitResult<Value> {
    let count = get_usize(params, &["count"], 1).clamp(1, 50);
    let mut rng = rng_from_params(params);
    let colors: Vec<Value> = (0..count)
        .map(|_| {
            let r: u8 = rng.gen();
            let g: u8 = rng.gen();
            let b: u8 = rng.gen();
            json!({
                "hex": format!("#{r:02X}{g:02X}{b:02X}"),
                "rgb": format!("rgb({r}, {g}, {b})"),
                "r": r,
                "g": g,
                "b": b,
            })
        })
        .collect();
    Ok(json!({
        "color": colors[0],
        "colors": colors,
    }))
}

fn random_name(params: &Value) -> KitResult<Value> {
    let count = get_usize(params, &["count"], 5).clamp(1, 100);
    let firsts = [
        "Ada", "Alan", "Grace", "Linus", "Maya", "Liam", "Sophia", "Noah", "Priya", "Ethan",
        "Clara", "Julian", "Nora", "Leo", "Zoe", "Arthur",
    ];
    let lasts = [
        "Lovelace", "Turing", "Hopper", "Torvalds", "Patel", "Chen", "Kim", "Garcia", "Miller",
        "Brooks", "Kowalski", "Tanaka", "Silva", "Bennett", "Wright", "Diaz",
    ];
    let mut rng = rng_from_params(params);
    let names: Vec<String> = (0..count)
        .map(|_| {
            let f = *firsts.choose(&mut rng).unwrap_or(&"Ada");
            let l = *lasts.choose(&mut rng).unwrap_or(&"Lovelace");
            format!("{f} {l}")
        })
        .collect();
    Ok(json!({
        "name": names[0],
        "names": names,
    }))
}

fn dice_roller(params: &Value) -> KitResult<Value> {
    let sides = get_usize(params, &["sides", "faces"], 6).clamp(2, 1000);
    let count = get_usize(params, &["count", "dice"], 2).clamp(1, 100);
    let modifier = get_i64(params, &["modifier", "bonus"], 0);
    let mut rng = rng_from_params(params);
    let rolls: Vec<usize> = (0..count).map(|_| rng.gen_range(1..=sides)).collect();
    let sum: i64 = rolls.iter().map(|&r| r as i64).sum();
    Ok(json!({
        "notation": format!("{count}d{sides}{:+}", modifier),
        "rolls": rolls,
        "sum": sum,
        "modifier": modifier,
        "total": sum + modifier,
    }))
}
