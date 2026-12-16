import {
  chk,
  date,
  formContract,
  num,
  seg,
  sel,
  txt,
  type FieldSpec,
  type ToolContract,
} from "../toolContract";

const MONEY = { min: 0, step: 0.01 };
const PERCENT = { min: 0, max: 100, step: 0.01, unit: "%" };

const LENGTH_UNITS: [string, string][] = [
  ["mm", "Millimeters"], ["cm", "Centimeters"], ["m", "Meters"], ["km", "Kilometers"],
  ["in", "Inches"], ["ft", "Feet"], ["yd", "Yards"], ["mi", "Miles"],
];
const WEIGHT_UNITS: [string, string][] = [
  ["mg", "Milligrams"], ["g", "Grams"], ["kg", "Kilograms"], ["t", "Tonnes"],
  ["oz", "Ounces"], ["lb", "Pounds"], ["st", "Stone"],
];
const SPEED_UNITS: [string, string][] = [
  ["m/s", "m/s"], ["km/h", "km/h"], ["mph", "mph"], ["knots", "Knots"], ["ft/s", "ft/s"],
];
const AREA_UNITS: [string, string][] = [
  ["mm2", "mm²"], ["cm2", "cm²"], ["m2", "m²"], ["km2", "km²"], ["ha", "Hectares"],
  ["ft2", "ft²"], ["ac", "Acres"],
];
const VOLUME_UNITS: [string, string][] = [
  ["ml", "Milliliters"], ["l", "Liters"], ["m3", "m³"], ["tsp", "Teaspoons"],
  ["tbsp", "Tablespoons"], ["cup", "Cups"], ["gal", "Gallons"],
];
const TEMP_UNITS: [string, string][] = [["c", "Celsius"], ["f", "Fahrenheit"], ["k", "Kelvin"], ["r", "Rankine"]];
const BYTE_UNITS = ["B", "KB", "MB", "GB", "TB", "KiB", "MiB", "GiB"];
const NUMBER_UNITS = (units: (string | [string, string])[], defFrom: string, defTo: string): FieldSpec[] => [
  num("value", "Value", { defaultValue: 1, step: 0.0001 }),
  sel("from_unit", "From", units, { defaultValue: defFrom }),
  sel("to_unit", "To", units, { defaultValue: defTo }),
];

const loanFields = (): FieldSpec[] => [
  num("principal", "Loan amount", { defaultValue: 100000, ...MONEY }),
  num("annual_rate", "Annual interest rate", { defaultValue: 6, ...PERCENT }),
  num("years", "Term", { defaultValue: 10, min: 0.1, step: 0.5, unit: "yrs" }),
  num("down_payment", "Down payment", { defaultValue: 0, ...MONEY }),
];

export const CALC_CONTRACTS: Record<string, ToolContract> = {
  "aspect-ratio": formContract("Calculate aspect ratio", [
    num("width", "Width", { defaultValue: 1920, min: 1, unit: "px" }),
    num("height", "Height", { defaultValue: 1080, min: 1, unit: "px" }),
    num("target_width", "New width", { placeholder: "Optional", min: 1, unit: "px" }),
    num("target_height", "New height", { placeholder: "Optional", min: 1, unit: "px" }),
  ]),
  "dpi-calculator": formContract("Calculate DPI", [
    num("width_px", "Width", { defaultValue: 1920, min: 1, unit: "px" }),
    num("height_px", "Height", { defaultValue: 1080, min: 1, unit: "px" }),
    num("diagonal", "Screen diagonal", { defaultValue: 27, min: 0.1, unit: "in" }),
  ]),
  "unit-converter": formContract("Convert units", [
    sel("category", "Measurement", [
      ["length", "Length"], ["weight", "Weight"], ["temperature", "Temperature"],
      ["speed", "Speed"], ["area", "Area"], ["volume", "Volume"], ["bytes", "Data size"],
    ], { defaultValue: "length" }),
    num("value", "Value", { defaultValue: 1, step: 0.0001 }),
    txt("from", "From unit", { defaultValue: "km", placeholder: "km" }),
    txt("to", "To unit", { defaultValue: "mi", placeholder: "mi" }),
  ]),
  "percentage-calculator": formContract("Calculate percentage", [
    num("percent", "Percent", { defaultValue: 20, unit: "%" }),
    num("of", "Of value", { defaultValue: 150 }),
  ]),
  "percentage-change": formContract("Calculate change", [
    num("old", "Original value", { defaultValue: 100 }),
    num("new", "New value", { defaultValue: 125 }),
  ]),
  "age-calculator": formContract("Calculate age", [
    date("birth_date", "Date of birth", { required: true }),
    date("as_of", "As of", { helper: "Empty uses today." }),
  ]),
  "scientific-calculator": formContract("Evaluate expression", [
    txt("expression", "Expression", { defaultValue: "(2 + 3) * 4^2 - sqrt(16)", required: true, placeholder: "e.g. (2 + 3) * 4^2 - sqrt(16)" }),
    sel("angle_unit", "Angles", [["deg", "Degrees"], ["rad", "Radians"]], { defaultValue: "deg" }),
  ]),
  "scientific-calculator-pro": formContract("Evaluate expression", [
    txt("expression", "Expression", { defaultValue: "(2 + 3) * 4^2 - sqrt(16)", required: true }),
    sel("angle_unit", "Angles", [["deg", "Degrees"], ["rad", "Radians"]], { defaultValue: "deg" }),
  ]),
  "loan-calculator": formContract("Calculate loan", loanFields()),
  "mortgage-calculator": formContract("Calculate mortgage", loanFields()),
  "emi-calculator": formContract("Calculate EMI", loanFields()),
  "compound-interest": formContract("Calculate interest", [
    num("principal", "Principal", { defaultValue: 10000, ...MONEY }),
    num("annual_rate", "Annual rate", { defaultValue: 8, ...PERCENT }),
    num("years", "Years", { defaultValue: 5, min: 0, step: 0.5 }),
    num("compounds_per_year", "Compounds per year", { defaultValue: 12, min: 1, max: 365 }),
    num("monthly_contribution", "Monthly contribution", { defaultValue: 0, ...MONEY }),
  ]),
  "simple-interest": formContract("Calculate interest", [
    num("principal", "Principal", { defaultValue: 10000, ...MONEY }),
    num("annual_rate", "Annual rate", { defaultValue: 6, ...PERCENT }),
    num("years", "Years", { defaultValue: 3, min: 0, step: 0.5 }),
  ]),
  "sip-calculator": formContract("Calculate SIP", [
    num("monthly_investment", "Monthly investment", { defaultValue: 5000, ...MONEY }),
    num("annual_rate", "Expected return", { defaultValue: 12, ...PERCENT }),
    num("years", "Years", { defaultValue: 10, min: 0.1, step: 0.5 }),
  ]),
  "cagr-calculator": formContract("Calculate CAGR", [
    num("initial", "Initial value", { defaultValue: 10000, ...MONEY }),
    num("final", "Final value", { defaultValue: 20000, ...MONEY }),
    num("years", "Years", { defaultValue: 5, min: 0.1, step: 0.5 }),
  ]),
  "inflation-calculator": formContract("Calculate inflation", [
    num("present_value", "Amount", { defaultValue: 10000, ...MONEY }),
    num("inflation_rate", "Inflation rate", { defaultValue: 3, ...PERCENT }),
    num("years", "Years", { defaultValue: 10, min: 0, step: 0.5 }),
  ]),
  "savings-goal": formContract("Plan savings", [
    num("goal", "Goal", { defaultValue: 100000, ...MONEY }),
    num("current_savings", "Current savings", { defaultValue: 10000, ...MONEY }),
    num("annual_rate", "Annual return", { defaultValue: 5, ...PERCENT }),
    num("years", "Years", { defaultValue: 5, min: 0.1, step: 0.5 }),
  ]),
  "rule-of-72": formContract("Estimate doubling time", [
    num("annual_rate", "Annual return", { defaultValue: 8, ...PERCENT }),
  ]),
  "bmi-calculator": formContract("Calculate BMI", [
    num("weight_kg", "Weight", { defaultValue: 70, min: 1, step: 0.1, unit: "kg" }),
    num("height_cm", "Height", { defaultValue: 175, min: 30, step: 0.1, unit: "cm" }),
  ]),
  "calorie-calculator": formContract("Calculate calories", [
    num("weight_kg", "Weight", { defaultValue: 70, min: 1, unit: "kg" }),
    num("height_cm", "Height", { defaultValue: 175, min: 30, unit: "cm" }),
    num("age", "Age", { defaultValue: 30, min: 1, max: 120 }),
    sel("gender", "Sex", [["male", "Male"], ["female", "Female"]], { defaultValue: "male" }),
    sel("activity_level", "Activity", [
      ["sedentary", "Sedentary"],
      ["light", "Lightly active"],
      ["moderate", "Moderately active"],
      ["active", "Very active"],
      ["extra", "Extra active"],
    ], { defaultValue: "moderate" }),
  ]),
  "pace-calculator": formContract("Calculate pace", [
    num("distance_km", "Distance", { defaultValue: 5, min: 0.1, step: 0.1, unit: "km" }),
    num("duration_minutes", "Duration", { defaultValue: 30, min: 0.1, step: 0.5, unit: "min" }),
  ]),
  "timezone-converter": formContract("Convert timezone", [
    txt("datetime", "Date and time", { defaultValue: "2026-12-16T09:00", placeholder: "2026-12-16T09:00" }),
    txt("from_tz", "From timezone", { defaultValue: "UTC", placeholder: "UTC" }),
    txt("to_tz", "To timezone", { defaultValue: "America/New_York", placeholder: "America/New_York" }),
  ]),
  "world-clock": formContract("Show world clock", [
    txt("datetime", "Reference time", { placeholder: "Now" }),
  ], { resultKind: "table" }),
  "countdown-timer": formContract("Start countdown", [
    txt("target", "Target date and time", { placeholder: "2027-01-01T00:00", required: true }),
  ]),
  "pomodoro-timer": formContract("Plan pomodoro", [
    num("focus_minutes", "Focus minutes", { defaultValue: 25, min: 1, max: 120 }),
    num("short_break_minutes", "Short break", { defaultValue: 5, min: 1, max: 60 }),
    num("long_break_minutes", "Long break", { defaultValue: 15, min: 1, max: 120 }),
    num("cycles", "Cycles", { defaultValue: 4, min: 1, max: 24 }),
  ]),
  "date-difference": formContract("Calculate difference", [
    date("start", "Start date", { required: true }),
    date("end", "End date", { required: true }),
  ]),
  "working-days": formContract("Count working days", [
    date("start", "Start date", { required: true }),
    date("end", "End date", { required: true }),
    chk("inclusive", "Include both end dates"),
  ]),
  "add-days": formContract("Add days", [
    date("date", "Start date", { required: true }),
    num("days", "Days to add", { defaultValue: 7, step: 1 }),
  ]),
  "week-number": formContract("Find week number", [date("date", "Date")]),
  "iso-8601-formatter": formContract("Format ISO 8601", [
    txt("datetime", "Date and time", { placeholder: "2026-12-16T09:00", defaultValue: "2026-12-16T09:00" }),
  ]),
  "relative-time": formContract("Describe relative time", [
    txt("target", "Target date and time", { placeholder: "2027-01-01T00:00", required: true }),
  ]),
  "time-calculator": formContract("Calculate time", [
    txt("time1", "First time", { defaultValue: "09:30" }),
    txt("time2", "Second time", { defaultValue: "17:45" }),
    seg("operation", "Operation", [["add", "Add"], ["sub", "Subtract"]], { defaultValue: "add" }),
  ]),
  "duration-calculator": formContract("Calculate duration", [
    txt("start", "Start", { defaultValue: "09:00" }),
    txt("end", "End", { defaultValue: "17:30" }),
  ]),
  "stopwatch": formContract("Read stopwatch", [], {
    interactive: true,
    note: "The stopwatch runs inside the desktop studio; results appear live.",
    resultKind: "keyvalue",
  }),
  timer: formContract("Set timer", [
    num("seconds", "Duration", { defaultValue: 300, min: 1, unit: "sec" }),
  ]),
  "tip-calculator": formContract("Split tip", [
    num("bill", "Bill", { defaultValue: 80, ...MONEY }),
    num("tip_percent", "Tip", { defaultValue: 18, ...PERCENT }),
    num("people", "People", { defaultValue: 2, min: 1 }),
  ]),
  "discount-calculator": formContract("Calculate discount", [
    num("price", "Original price", { defaultValue: 100, ...MONEY }),
    num("discount_percent", "Discount", { defaultValue: 25, ...PERCENT }),
    num("tax_percent", "Tax", { defaultValue: 0, ...PERCENT }),
  ]),
  "split-bill": formContract("Split bill", [
    num("bill", "Bill", { defaultValue: 120, ...MONEY }),
    num("people", "People", { defaultValue: 4, min: 1 }),
    num("tip_percent", "Tip", { defaultValue: 15, ...PERCENT }),
    num("tax_percent", "Tax", { defaultValue: 0, ...PERCENT }),
  ]),
  "random-number": formContract("Generate numbers", [
    num("min", "Minimum", { defaultValue: 1 }),
    num("max", "Maximum", { defaultValue: 100 }),
    num("count", "How many", { defaultValue: 5, min: 1, max: 100 }),
  ]),
  "random-picker": formContract("Pick one", [
    txt("items", "Options", { placeholder: "One per line or comma-separated", required: true }),
  ], { resultKind: "text", outputExt: "txt" }),
  "random-color": formContract("Generate colors", [
    num("count", "How many", { defaultValue: 5, min: 1, max: 50 }),
  ], { resultKind: "text", outputExt: "txt" }),
  "random-name": formContract("Generate names", [
    num("count", "How many", { defaultValue: 5, min: 1, max: 50 }),
  ], { resultKind: "text", outputExt: "txt" }),
  "dice-roller": formContract("Roll dice", [
    num("count", "Dice", { defaultValue: 2, min: 1, max: 20 }),
    num("sides", "Sides", { defaultValue: 6, min: 2, max: 100 }),
    num("modifier", "Modifier", { defaultValue: 0, step: 1 }),
  ]),
  "resolution-calculator": formContract("Calculate resolution", [
    num("width", "Width", { defaultValue: 1920, min: 1, unit: "px" }),
    num("height", "Height", { defaultValue: 1080, min: 1, unit: "px" }),
  ]),
  "roman-numerals": formContract("Convert Roman numerals", [
    txt("input", "Number or Roman numeral", { defaultValue: "2026", required: true }),
  ]),
  "number-to-words": formContract("Convert to words", [
    num("number", "Number", { defaultValue: 2026 }),
  ]),
  "amount-in-words": formContract("Convert amount to words", [
    num("amount", "Amount", { defaultValue: 1250.5, ...MONEY }),
    txt("currency", "Currency", { defaultValue: "USD" }),
  ]),
  "prime-checker": formContract("Check prime", [num("number", "Number", { defaultValue: 29, min: 1 })]),
  "gcd-lcm": formContract("Find GCD and LCM", [
    num("a", "First number", { defaultValue: 24 }),
    num("b", "Second number", { defaultValue: 36 }),
  ]),
  "factorial-calculator": formContract("Calculate factorial", [num("n", "Number", { defaultValue: 10, min: 0, max: 2000 })]),
  "exponent-calculator": formContract("Calculate power", [
    num("base", "Base", { defaultValue: 2 }),
    num("exponent", "Exponent", { defaultValue: 10 }),
  ]),
  "logarithm-calculator": formContract("Calculate logarithm", [
    num("value", "Value", { defaultValue: 1000, min: 0 }),
    num("base", "Base", { defaultValue: 10, min: 0.0001 }),
  ]),
  "modulo-calculator": formContract("Calculate modulo", [
    num("a", "Dividend", { defaultValue: 17 }),
    num("b", "Divisor", { defaultValue: 5 }),
  ]),
  "quadratic-solver": formContract("Solve quadratic", [
    num("a", "a", { defaultValue: 1 }),
    num("b", "b", { defaultValue: -3 }),
    num("c", "c", { defaultValue: 2 }),
  ]),
  "fraction-calculator": formContract("Calculate fractions", [
    num("n1", "Numerator 1", { defaultValue: 1 }),
    num("d1", "Denominator 1", { defaultValue: 2 }),
    num("n2", "Numerator 2", { defaultValue: 1 }),
    num("d2", "Denominator 2", { defaultValue: 3 }),
    seg("operation", "Operation", [["add", "+"], ["sub", "−"], ["mul", "×"], ["div", "÷"]], { defaultValue: "add" }),
  ]),
  "ratio-calculator": formContract("Simplify ratio", [
    num("a", "Left", { defaultValue: 16, min: 0 }),
    num("b", "Right", { defaultValue: 9, min: 1 }),
  ]),
  "proportion-calculator": formContract("Solve proportion", [
    num("a", "a", { defaultValue: 4 }),
    num("b", "b", { defaultValue: 6 }),
    num("c", "c", { defaultValue: 8 }),
    num("d", "d", { placeholder: "Solve for d" }),
  ]),
  "profit-margin": formContract("Calculate margin", [
    num("revenue", "Revenue", { defaultValue: 1000, ...MONEY }),
    num("cost", "Cost", { defaultValue: 600, ...MONEY }),
  ]),
  "break-even-calculator": formContract("Find break-even", [
    num("fixed_costs", "Fixed costs", { defaultValue: 5000, ...MONEY }),
    num("unit_price", "Unit price", { defaultValue: 50, ...MONEY }),
    num("unit_cost", "Unit cost", { defaultValue: 30, ...MONEY }),
  ]),
  "roas-calculator": formContract("Calculate ROAS", [
    num("ad_spend", "Ad spend", { defaultValue: 1000, ...MONEY }),
    num("ad_revenue", "Ad revenue", { defaultValue: 4000, ...MONEY }),
  ]),
  "markup-calculator": formContract("Calculate markup", [
    num("cost", "Cost", { defaultValue: 50, ...MONEY }),
    num("markup_percent", "Markup", { defaultValue: 40, ...PERCENT }),
  ]),
  "revenue-calculator": formContract("Calculate revenue", [
    num("units", "Units sold", { defaultValue: 100, min: 0 }),
    num("unit_price", "Unit price", { defaultValue: 25, ...MONEY }),
    num("unit_cost", "Unit cost", { defaultValue: 10, ...MONEY }),
  ]),
  "commission-calculator": formContract("Calculate commission", [
    num("sales", "Sales", { defaultValue: 10000, ...MONEY }),
    num("commission_rate", "Commission rate", { defaultValue: 5, ...PERCENT }),
    num("base_pay", "Base pay", { defaultValue: 0, ...MONEY }),
  ]),
  "invoice-hours": formContract("Total hours", [
    num("hours", "Hours", { defaultValue: 40, min: 0 }),
    num("hourly_rate", "Hourly rate", { defaultValue: 75, ...MONEY }),
    num("tax_percent", "Tax", { defaultValue: 0, ...PERCENT }),
  ]),
  "unit-price": formContract("Compare unit price", [
    num("total_price", "Total price", { defaultValue: 12, ...MONEY }),
    num("quantity", "Quantity", { defaultValue: 2, min: 0.01, step: 0.01 }),
  ]),
  "vat-calculator": formContract("Calculate VAT", [
    num("price", "Price", { defaultValue: 100, ...MONEY }),
    num("vat_rate", "VAT rate", { defaultValue: 20, ...PERCENT }),
    chk("inclusive", "Price includes VAT"),
  ]),
  "roi-calculator": formContract("Calculate ROI", [
    num("invested", "Invested", { defaultValue: 1000, ...MONEY }),
    num("returned", "Returned", { defaultValue: 1500, ...MONEY }),
  ]),
  "salary-calculator": formContract("Calculate salary", [
    num("amount", "Amount", { defaultValue: 60000, ...MONEY }),
    sel("period", "Period", [["yearly", "Per year"], ["monthly", "Per month"], ["weekly", "Per week"], ["hourly", "Per hour"]], { defaultValue: "yearly" }),
    num("hours_per_week", "Hours per week", { defaultValue: 40, min: 1, max: 168 }),
    num("weeks_per_year", "Weeks per year", { defaultValue: 52, min: 1, max: 52 }),
  ]),
  "freelance-rate-calculator": formContract("Find your rate", [
    num("target_income", "Target income", { defaultValue: 120000, ...MONEY }),
    num("expenses", "Annual expenses", { defaultValue: 12000, ...MONEY }),
    num("tax_rate", "Tax rate", { defaultValue: 25, ...PERCENT }),
    num("billable_hours_per_week", "Billable hours/week", { defaultValue: 25, min: 1, max: 80 }),
    num("working_weeks", "Working weeks", { defaultValue: 46, min: 1, max: 52 }),
  ]),
  "fuel-cost-calculator": formContract("Calculate fuel cost", [
    num("distance", "Distance", { defaultValue: 500, min: 0, unit: "km" }),
    num("efficiency", "Efficiency", { defaultValue: 15, min: 0.1, unit: "km/L" }),
    num("fuel_price", "Fuel price", { defaultValue: 1.5, ...MONEY }),
  ]),
  "electricity-cost-calculator": formContract("Calculate electricity cost", [
    num("watts", "Power", { defaultValue: 1000, min: 0, unit: "W" }),
    num("hours_per_day", "Hours per day", { defaultValue: 8, min: 0, max: 24 }),
    num("days", "Days", { defaultValue: 30, min: 1 }),
    num("rate_per_kwh", "Rate", { defaultValue: 0.15, ...MONEY }),
  ]),
  "conversion-rate": formContract("Calculate conversion rate", [
    num("conversions", "Conversions", { defaultValue: 50, min: 0 }),
    num("total", "Total visitors", { defaultValue: 1000, min: 1 }),
  ]),
  "ctr-calculator": formContract("Calculate CTR", [
    num("clicks", "Clicks", { defaultValue: 100, min: 0 }),
    num("impressions", "Impressions", { defaultValue: 10000, min: 1 }),
  ]),
  "cpm-calculator": formContract("Calculate CPM", [
    num("spend", "Spend", { defaultValue: 500, ...MONEY }),
    num("impressions", "Impressions", { defaultValue: 100000, min: 1 }),
  ]),
  "cpc-calculator": formContract("Calculate CPC", [
    num("spend", "Spend", { defaultValue: 500, ...MONEY }),
    num("clicks", "Clicks", { defaultValue: 100, min: 1 }),
  ]),

  /* converters */
  "length-converter": formContract("Convert length", NUMBER_UNITS(LENGTH_UNITS, "km", "mi")),
  "weight-converter": formContract("Convert weight", NUMBER_UNITS(WEIGHT_UNITS, "kg", "lb")),
  "temperature-converter": formContract("Convert temperature", NUMBER_UNITS(TEMP_UNITS, "c", "f")),
  "speed-converter": formContract("Convert speed", NUMBER_UNITS(SPEED_UNITS, "km/h", "mph")),
  "area-converter": formContract("Convert area", NUMBER_UNITS(AREA_UNITS, "m2", "ft2")),
  "volume-converter": formContract("Convert volume", NUMBER_UNITS(VOLUME_UNITS, "l", "gal")),
  "bytes-converter": formContract("Convert data size", [
    num("value", "Size", { defaultValue: 1, step: 0.01, min: 0 }),
    sel("from", "From", BYTE_UNITS, { defaultValue: "MB" }),
    sel("to", "To", BYTE_UNITS, { defaultValue: "GB" }),
  ]),
  "number-base-converter": formContract("Convert number base", [
    txt("value", "Number", { defaultValue: "255", required: true }),
    sel("from_base", "From base", [["2", "Binary"], ["8", "Octal"], ["10", "Decimal"], ["16", "Hex"]], { defaultValue: "10" }),
    sel("to_base", "To base", [["2", "Binary"], ["8", "Octal"], ["10", "Decimal"], ["16", "Hex"]], { defaultValue: "16" }),
  ]),
};
