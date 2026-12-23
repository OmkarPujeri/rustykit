import {
  ANY_FILTER,
  chk,
  clr,
  fileContract,
  formContract,
  num,
  pw,
  rng,
  seg,
  sel,
  textContract,
  txt,
  type FieldSpec,
  type ToolContract,
} from "../toolContract";

const T = (
  action: string,
  fields: FieldSpec[] = [],
  extra: Partial<ToolContract> = {}
): ToolContract => textContract(action, fields, { outputExt: "txt", ...extra });

const C = (
  action: string,
  fields: FieldSpec[],
  extra: Partial<ToolContract> = {}
): ToolContract => formContract(action, fields, { ...extra });

const FMT_DELIM = (extra: FieldSpec[] = []): FieldSpec[] => [
  sel("delimiter", "Delimiter", [
    [",", "Comma ( , )"],
    ["\t", "Tab"],
    [";", "Semicolon ( ; )"],
    ["|", "Pipe ( | )"],
  ], { defaultValue: "," }),
  ...extra,
];

const HAS_HEADERS = chk("has_headers", "First row is a header", true);

const CASE_MODES = [
  "camel-case",
  "pascal-case",
  "snake-case",
  "kebab-case",
  "constant-case",
  "dot-case",
  "path-case",
  "lowercase",
  "uppercase",
  "title-case",
  "sentence-case",
];

const CASE_LABELS: Record<string, string> = {
  "camel-case": "camelCase",
  "pascal-case": "PascalCase",
  "snake-case": "snake_case",
  "kebab-case": "kebab-case",
  "constant-case": "CONSTANT_CASE",
  "dot-case": "dot.case",
  "path-case": "path/case",
  lowercase: "lowercase",
  uppercase: "UPPERCASE",
  "title-case": "Title Case",
  "sentence-case": "Sentence case",
};

const caseContracts = Object.fromEntries(
  CASE_MODES.map((mode) => [
    mode,
    T(`Convert to ${CASE_LABELS[mode]}`, [], {
      example: { label: "Sample text", value: "hello rustyKit tool" },
    }),
  ])
) as Record<string, ToolContract>;

const DATA_HEADER_OPTIONS = (extra: FieldSpec[] = []): FieldSpec[] => FMT_DELIM([HAS_HEADERS, ...extra]);

export const DEV_DATA_TEXT_CONTRACTS: Record<string, ToolContract> = {
  /* --------------------------------- Dev --------------------------------- */
  "jwt-decoder": T("Decode JWT", [
    pw("secret", "Verification key", { placeholder: "Optional" }),
  ], {
    resultKind: "json",
    outputExt: "json",
    textPlaceholder: "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9…",
    example: {
      label: "Sample JWT",
      value: "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJkZW1vIiwibmFtZSI6InJ1c3R5S2l0IERlbW8iLCJyb2xlIjoiZGV2ZWxvcGVyIiwiaWF0IjoxNzM0MzAwMDAwLCJleHAiOjE5MDAwMDAwMDB9.demo-signature-placeholder",
    },
  }),
  "jwt-inspect": T("Inspect JWT", [
    pw("secret", "Verification key", { placeholder: "Optional" }),
  ], {
    resultKind: "json",
    outputExt: "json",
    textPlaceholder: "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9…",
    example: {
      label: "Sample JWT",
      value: "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJkZW1vIiwibmFtZSI6InJ1c3R5S2l0IERlbW8iLCJyb2xlIjoiZGV2ZWxvcGVyIiwiaWF0IjoxNzM0MzAwMDAwLCJleHAiOjE5MDAwMDAwMDB9.demo-signature-placeholder",
    },
  }),
  "jwt-generator": textContract("Sign JWT", [
    pw("secret", "Signing secret", { placeholder: "At least one character", required: true }),
    sel("algorithm", "Algorithm", ["HS256", "HS384", "HS512"], { defaultValue: "HS256" }),
    txt("kid", "Key ID", { placeholder: "Optional" }),
    num("expires_in_seconds", "Expires in", { defaultValue: 3600, min: 1, unit: "s" }),
  ], {
    textParamKey: "payload",
    textPlaceholder: '{\n  "sub": "user_123",\n  "name": "RustyKit"\n}',
    resultKind: "text",
    outputExt: "txt",
    example: { label: "Sample payload", value: '{\n  "sub": "user_123",\n  "name": "RustyKit",\n  "role": "admin"\n}' },
  }),
  "regex-tester": textContract("Test regex", [
    txt("pattern", "Pattern", { placeholder: "\\d+", required: true }),
    txt("flags", "Flags", { placeholder: "gim" }),
    txt("replacement", "Replace with", { placeholder: "Optional" }),
  ], {
    textPlaceholder: "Paste the test string here…",
    resultKind: "table",
    example: { label: "Sample lines", value: "Order 1024 shipped\nOrder 2048 pending\nInvoice 7, total $19.99" },
  }),
  "regex-match-extractor": textContract("Extract matches", [
    txt("pattern", "Pattern", { placeholder: "\\d+", required: true }),
    txt("flags", "Flags", { placeholder: "g" }),
    num("group", "Capture group", { defaultValue: 0, min: 0 }),
    chk("unique", "Unique matches"),
  ], { textPlaceholder: "Paste text to scan…", resultKind: "text" }),
  "regex-splitter": textContract("Split with regex", [
    txt("pattern", "Pattern", { placeholder: "\\s+", required: true }),
    txt("flags", "Flags", { placeholder: "Optional" }),
    chk("remove_empty", "Drop empty parts"),
  ], { textPlaceholder: "Paste text to split…", resultKind: "text" }),
  "regex-escape": T("Escape regex", [], { resultKind: "text" }),
  "regex-library": C("Search regex library", [
    txt("query", "Search", { placeholder: "email, URL, date…" }),
    sel("category", "Category", [["", "All"], "validation", "web", "text", "numbers"], { defaultValue: "" }),
  ], { resultKind: "table", outputExt: "txt" }),
  "diff-checker": textContract("Compare text", [
    { key: "right", label: "Modified text", type: "textarea", placeholder: "Paste the modified version…" },
  ], {
    textParamKey: "left",
    textPlaceholder: "Paste the original version…",
    resultKind: "text",
    outputExt: "txt",
    example: { label: "Sample pair", value: "The quick brown fox\njumps over the lazy dog." },
  }),
  "text-diff": textContract("Compare text", [
    { key: "right", label: "Modified text", type: "textarea", placeholder: "Paste the modified version…" },
  ], { textParamKey: "left", textPlaceholder: "Paste the original version…", resultKind: "text" }),
  "markdown-diff": textContract("Compare Markdown", [
    { key: "right", label: "Modified Markdown", type: "textarea", placeholder: "Paste the modified Markdown…" },
  ], { textParamKey: "left", textPlaceholder: "Paste the original Markdown…", resultKind: "text" }),
  base64: textContract("Encode Base64", [
    seg("action", "Direction", [["encode", "Encode"], ["decode", "Decode"]], { defaultValue: "encode" }),
    chk("url_safe", "URL-safe alphabet"),
    chk("no_pad", "No padding"),
  ], { textPlaceholder: "Paste text or Base64…", resultKind: "text", example: { label: "Sample text", value: "rustyKit runs offline" } }),
  "base64-decode": T("Decode Base64", [], { textPlaceholder: "Paste Base64…", example: { label: "Sample Base64", value: "cnVzdHlLaXQgcnVucyBvZmZsaW5l" } }),
  "base32-encoder": textContract("Encode Base32", [
    seg("action", "Direction", [["encode", "Encode"], ["decode", "Decode"]], { defaultValue: "encode" }),
  ], { resultKind: "text" }),
  "hex-encoder": textContract("Encode hex", [
    chk("uppercase", "Uppercase"),
    chk("spaced", "Space between bytes"),
  ], { resultKind: "text" }),
  "hex-decoder": T("Decode hex", [], { resultKind: "text" }),
  "binary-converter": textContract("Convert binary", [
    seg("action", "Direction", [["encode", "Text → binary"], ["decode", "Binary → text"]], { defaultValue: "encode" }),
  ], { resultKind: "text" }),
  "ascii-converter": textContract("Convert ASCII", [
    seg("action", "Direction", [["encode", "Text → ASCII"], ["decode", "ASCII → text"]], { defaultValue: "encode" }),
  ], { resultKind: "text" }),
  "octal-converter": textContract("Convert octal", [
    seg("action", "Direction", [["encode", "Text → octal"], ["decode", "Octal → text"]], { defaultValue: "encode" }),
  ], { resultKind: "text" }),
  "unicode-converter": textContract("Convert Unicode", [
    seg("action", "Direction", [["encode", "Text → escapes"], ["decode", "Escapes → text"]], { defaultValue: "encode" }),
  ], { resultKind: "text" }),
  "code-point-converter": textContract("Convert code points", [
    seg("action", "Direction", [["encode", "Text → code points"], ["decode", "Code points → text"]], { defaultValue: "encode" }),
  ], { resultKind: "text" }),
  "unicode-inspector": T("Inspect Unicode", [], { resultKind: "table" }),
  "url-encoder": T("Encode URL", [], { textPlaceholder: "Paste text or a URL…", resultKind: "text" }),
  "url-decoder": textContract("Decode URL", [chk("plus_as_space", "Treat + as space", true)], { resultKind: "text" }),
  "html-entities": textContract("Encode HTML entities", [chk("encode_all", "Encode all characters")], { resultKind: "text" }),
  "html-decode": T("Decode HTML entities", [], { resultKind: "text" }),
  "rot13": textContract("Apply ROT13", [num("shift", "Shift", { defaultValue: 13, min: 1, max: 25 })], { resultKind: "text" }),
  "morse-code": textContract("Convert Morse code", [
    seg("action", "Direction", [["encode", "Text → Morse"], ["decode", "Morse → text"]], { defaultValue: "encode" }),
  ], { resultKind: "text" }),
  "camel-case": caseContracts["camel-case"],
  "pascal-case": caseContracts["pascal-case"],
  "snake-case": caseContracts["snake-case"],
  "kebab-case": caseContracts["kebab-case"],
  "constant-case": caseContracts["constant-case"],
  "dot-case": caseContracts["dot-case"],
  "path-case": caseContracts["path-case"],
  lowercase: caseContracts["lowercase"],
  uppercase: caseContracts["uppercase"],
  "title-case": caseContracts["title-case"],
  "sentence-case": caseContracts["sentence-case"],
  "slug-generator": textContract("Create slug", [
    txt("separator", "Separator", { defaultValue: "-" }),
    chk("lowercase", "Lowercase", true),
  ], { resultKind: "text" }),
  "whitespace-visualizer": T("Visualize whitespace", [], { resultKind: "text" }),
  "uuid-generator": C("Generate UUIDs", [
    num("count", "How many", { defaultValue: 5, min: 1, max: 1000 }),
    sel("version", "Version", ["v4", "v7"], { defaultValue: "v4" }),
    chk("uppercase", "Uppercase"),
    chk("no_hyphens", "No hyphens"),
  ], { resultKind: "text", outputExt: "txt" }),
  "nanoid-generator": C("Generate NanoIDs", [
    num("count", "How many", { defaultValue: 5, min: 1, max: 1000 }),
    num("length", "Length", { defaultValue: 21, min: 4, max: 128 }),
    txt("alphabet", "Alphabet", { placeholder: "Default URL-safe alphabet" }),
  ], { resultKind: "text", outputExt: "txt" }),
  "timestamp-converter": C("Convert timestamp", [
    txt("input", "Timestamp or date", { defaultValue: "2026-12-16T09:00:00Z", placeholder: "Unix seconds, ms, or ISO date" }),
  ], { resultKind: "keyvalue" }),
  "unix-timestamp": C("Convert timestamp", [
    txt("input", "Timestamp or date", { placeholder: "Unix seconds, ms, or ISO date" }),
  ], { resultKind: "keyvalue" }),
  "cron-helper": C("Explain cron", [
    txt("expression", "Cron expression", { defaultValue: "*/15 * * * *", required: true }),
    num("count", "Upcoming runs", { defaultValue: 5, min: 1, max: 20 }),
  ], { resultKind: "table" }),
  "chmod-calculator": C("Explain permissions", [
    txt("mode", "Octal mode", { defaultValue: "755", placeholder: "755" }),
  ], { resultKind: "keyvalue" }),
  "semver-parser": C("Parse semver", [
    txt("version", "Version", { defaultValue: "1.4.2", placeholder: "1.4.2" }),
  ], { resultKind: "keyvalue" }),
  "semver-calculator": C("Calculate semver", [
    txt("version", "Version", { defaultValue: "1.4.2" }),
    sel("bump", "Bump", [["major", "Major"], ["minor", "Minor"], ["patch", "Patch"]], { defaultValue: "patch" }),
    txt("range", "Range", { placeholder: "^1.0.0" }),
  ], { resultKind: "keyvalue" }),
  "curl-converter": T("Convert cURL", [], {
    textPlaceholder: "curl -X POST https://api.example.com -d '{\"hello\":\"world\"}'",
    resultKind: "text",
    example: { label: "Sample cURL", value: "curl -X POST https://api.example.com/v1 -H 'Content-Type: application/json' -d '{\"hello\":\"world\"}'" },
  }),
  "curl-generator": C("Generate cURL", [
    sel("method", "Method", ["GET", "POST", "PUT", "PATCH", "DELETE"], { defaultValue: "GET" }),
    txt("url", "URL", { placeholder: "https://api.example.com/v1", required: true }),
    { key: "body", label: "Body", type: "textarea", placeholder: '{"hello":"world"}' },
  ], { resultKind: "code", outputExt: "sh" }),
  "fetch-generator": C("Generate fetch", [
    sel("method", "Method", ["GET", "POST", "PUT", "PATCH", "DELETE"], { defaultValue: "GET" }),
    txt("url", "URL", { placeholder: "https://api.example.com/v1", required: true }),
    { key: "body", label: "Body", type: "textarea", placeholder: '{"hello":"world"}' },
  ], { resultKind: "code", outputExt: "js" }),
  "axios-generator": C("Generate axios", [
    sel("method", "Method", ["GET", "POST", "PUT", "PATCH", "DELETE"], { defaultValue: "GET" }),
    txt("url", "URL", { placeholder: "https://api.example.com/v1", required: true }),
    { key: "body", label: "Body", type: "textarea", placeholder: '{"hello":"world"}' },
  ], { resultKind: "code", outputExt: "js" }),
  "httpie-generator": C("Generate HTTPie", [
    sel("method", "Method", ["GET", "POST", "PUT", "PATCH", "DELETE"], { defaultValue: "GET" }),
    txt("url", "URL", { placeholder: "https://api.example.com/v1", required: true }),
    { key: "body", label: "Body", type: "textarea", placeholder: '{"hello":"world"}' },
  ], { resultKind: "code", outputExt: "sh" }),
  "http-client": C("Send request", [
    sel("method", "Method", ["GET", "POST", "PUT", "PATCH", "DELETE"], { defaultValue: "GET" }),
    txt("url", "URL", { placeholder: "https://api.example.com/v1", required: true }),
    { key: "body", label: "Body", type: "textarea", placeholder: '{"hello":"world"}' },
  ], { resultKind: "json", outputExt: "json", note: "Only http and https are allowed. Responses are capped at 10 MiB." }),
  "subnet-calculator": C("Calculate subnet", [
    txt("cidr", "IP or CIDR", { defaultValue: "192.168.1.0/24", required: true }),
  ], { resultKind: "keyvalue" }),
  "cidr-splitter": C("Split CIDR", [
    txt("cidr", "CIDR", { defaultValue: "10.0.0.0/16", required: true }),
    num("new_prefix", "Target prefix", { defaultValue: 20, min: 1, max: 32 }),
    num("limit", "Maximum subnets", { defaultValue: 256, min: 1 }),
  ], { resultKind: "table" }),
  "ip-range-to-cidr": C("Convert IP range", [
    txt("start_ip", "Start IP", { defaultValue: "192.168.1.10", required: true }),
    txt("end_ip", "End IP", { defaultValue: "192.168.1.50", required: true }),
  ], { resultKind: "table" }),
  "ipv6-calculator": C("Calculate IPv6", [
    txt("cidr", "IPv6 or CIDR", { defaultValue: "2001:db8::/32", required: true }),
  ], { resultKind: "keyvalue" }),
  "ip-converter": C("Convert IP", [
    txt("ip", "IP address", { defaultValue: "192.168.1.1", required: true }),
  ], { resultKind: "keyvalue" }),
  "url-parser": T("Parse URL", [], { resultKind: "keyvalue", example: { label: "Sample URL", value: "https://example.com/path?utm_source=kit#top" } }),
  "url-cleaner": T("Clean URL", [], { resultKind: "text" }),
  "utm-cleaner": T("Remove UTM tags", [], { resultKind: "text" }),
  "query-string-builder": C("Build query string", [
    txt("base_url", "Base URL", { placeholder: "https://example.com" }),
    { key: "params", label: "Parameters", type: "textarea", placeholder: 'key=value\npage=2', helper: "One key=value pair per line." },
  ], { resultKind: "text", coerce: { params: "key-value" } }),
  "query-string-parser": T("Parse query string", [], { resultKind: "keyvalue" }),
  "utm-builder": textContract("Build UTM URL", [
    txt("base_url", "Base URL", { placeholder: "https://example.com" }),
    txt("utm_source", "Source", { placeholder: "newsletter" }),
    txt("utm_medium", "Medium", { placeholder: "email" }),
    txt("utm_campaign", "Campaign", { placeholder: "launch" }),
    txt("utm_term", "Term", { placeholder: "Optional" }),
    txt("utm_content", "Content", { placeholder: "Optional" }),
  ], { resultKind: "text" }),
  "github-url-parser": T("Parse GitHub URL", [], { resultKind: "keyvalue" }),
  "http-status": C("Look up status", [num("code", "Status code", { defaultValue: 404, min: 100, max: 599 })]),
  "mime-lookup": C("Look up MIME type", [txt("query", "Extension or MIME type", { defaultValue: "json" })]),
  "user-agent": T("Parse user agent", [], { resultKind: "keyvalue", textPlaceholder: "Paste a User-Agent string…" }),
  "http-headers-reference": C("Search HTTP headers", [txt("query", "Search", { placeholder: "cache, auth, CORS…" })], { resultKind: "table" }),
  "git-commands": C("Search Git commands", [txt("query", "Search", { placeholder: "rebase, stash, reset…" })], { resultKind: "table" }),
  "ascii-table": C("Show ASCII table", [], { resultKind: "table", note: "Reference table — no input needed." }),
  "gitignore-generator": C("Generate .gitignore", [
    txt("stack", "Stack", { defaultValue: "node", placeholder: "node, python, rust, go…" }),
  ], { resultKind: "text", outputExt: "gitignore" }),
  "conventional-commit": C("Build commit message", [
    sel("type", "Type", ["feat", "fix", "refactor", "docs", "test", "chore", "perf", "build", "ci"], { defaultValue: "feat" }),
    txt("scope", "Scope", { placeholder: "ui" }),
    txt("description", "Description", { placeholder: "describe the change", required: true }),
    chk("breaking", "Breaking change"),
  ], { resultKind: "text" }),
  "git-branch-name": textContract("Create branch name", [
    sel("type", "Type", ["feature", "fix", "hotfix", "chore"], { defaultValue: "feature" }),
    txt("prefix", "Prefix", { placeholder: "Optional" }),
  ], { textPlaceholder: "Describe the branch…", resultKind: "text" }),
  "html-formatter": T("Format HTML", [], { resultKind: "code", outputExt: "html" }),
  "html-minifier": T("Minify HTML", [], { resultKind: "code", outputExt: "html" }),
  "css-formatter": T("Format CSS", [], { resultKind: "code", outputExt: "css" }),
  "css-minifier": T("Minify CSS", [], { resultKind: "code", outputExt: "css" }),
  "color-tools": C("Convert color", [
    clr("color", "Color", { defaultValue: "#e85d2a", placeholder: "#e85d2a" }),
  ], { resultKind: "keyvalue" }),
  "palette-generator": C("Generate palette", [
    clr("color", "Base color", { defaultValue: "#e85d2a" }),
  ], { resultKind: "keyvalue" }),
  "contrast-checker": C("Check contrast", [
    clr("fg", "Foreground", { defaultValue: "#fafafa" }),
    clr("bg", "Background", { defaultValue: "#09090b" }),
  ], { resultKind: "keyvalue" }),
  "clamp-generator": C("Generate clamp()", [
    num("min_px", "Min", { defaultValue: 16, min: 0, unit: "px" }),
    num("max_px", "Max", { defaultValue: 32, min: 0, unit: "px" }),
    num("min_vw", "Viewport min", { defaultValue: 420, min: 1, unit: "px" }),
    num("max_vw", "Viewport max", { defaultValue: 1200, min: 1, unit: "px" }),
  ], { resultKind: "code", outputExt: "css" }),
  "responsive-font-calculator": C("Calculate responsive font", [
    num("min_px", "Min size", { defaultValue: 16, min: 1, unit: "px" }),
    num("max_px", "Max size", { defaultValue: 32, min: 1, unit: "px" }),
    num("min_vw", "Viewport min", { defaultValue: 420, min: 1, unit: "px" }),
    num("max_vw", "Viewport max", { defaultValue: 1200, min: 1, unit: "px" }),
  ], { resultKind: "code", outputExt: "css" }),
  "px-to-rem": C("Convert px to rem", [
    num("px", "Pixels", { defaultValue: 16, step: 0.1, unit: "px" }),
    num("base", "Root font size", { defaultValue: 16, min: 1, unit: "px" }),
  ], { resultKind: "keyvalue" }),
  "viewport-calculator": C("Calculate viewport", [
    num("value", "Value", { defaultValue: 16, step: 0.1 }),
    num("viewport_width", "Viewport width", { defaultValue: 1440, min: 1, unit: "px" }),
  ], { resultKind: "keyvalue" }),
  "grid-calculator": C("Calculate grid", [
    num("columns", "Columns", { defaultValue: 12, min: 1, max: 24 }),
    num("container_width", "Container width", { defaultValue: 1200, min: 1, unit: "px" }),
    num("gap", "Gap", { defaultValue: 24, min: 0, unit: "px" }),
    num("padding", "Padding", { defaultValue: 0, min: 0, unit: "px" }),
  ], { resultKind: "keyvalue" }),
  "golden-ratio": C("Calculate golden ratio", [
    num("base", "Base size", { defaultValue: 16, min: 0.1 }),
  ], { resultKind: "keyvalue" }),
  "type-scale": C("Generate type scale", [
    num("base", "Base size", { defaultValue: 16, min: 1, unit: "px" }),
    num("ratio", "Ratio", { defaultValue: 1.25, min: 1.01, step: 0.01 }),
  ], { resultKind: "table" }),
  "spacing-calculator": C("Generate spacing scale", [
    num("base", "Base spacing", { defaultValue: 4, min: 1, unit: "px" }),
    num("ratio", "Ratio", { defaultValue: 2, min: 1.01, step: 0.01 }),
  ], { resultKind: "table" }),
  "svg-tools": T("Process SVG", [
    chk("strip_comments", "Remove comments", true),
    chk("strip_metadata", "Remove metadata & title/desc", true),
  ], { resultKind: "code", outputExt: "svg", textPlaceholder: "<svg>…</svg>" }),
  "svg-optimizer": T("Optimize SVG", [
    chk("strip_comments", "Remove comments", true),
    chk("strip_metadata", "Remove metadata & title/desc", true),
  ], { resultKind: "code", outputExt: "svg", textPlaceholder: "<svg>…</svg>", example: { label: "Sample SVG", value: '<?xml version="1.0" encoding="UTF-8"?>\n<!-- icon comment -->\n<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24">\n  <metadata>Generated by designer</metadata>\n  <path d="M12 2L2 22h20L12 2z" fill="#e85d2a" />\n</svg>' } }),
  "svg-inspector": T("Inspect SVG", [], { resultKind: "keyvalue", textPlaceholder: "<svg>…</svg>", example: { label: "Sample SVG", value: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><circle cx="12" cy="12" r="10" fill="#e85d2a"/><path d="M8 12l3 3 5-6" stroke="#fafafa" stroke-width="2" fill="none"/></svg>' } }),
  "gradient-generator": C("Generate gradient", [
    seg("type", "Type", [["linear", "Linear"], ["radial", "Radial"], ["conic", "Conic"]], { defaultValue: "linear" }),
    rng("angle", "Angle", 0, 360, { defaultValue: 135, unit: "°", showIf: (v) => v.type !== "radial" }),
    clr("color1", "Start color", { defaultValue: "#e85d2a" }),
    clr("color2", "End color", { defaultValue: "#f59e0b" }),
    clr("color3", "Third stop (optional)", { defaultValue: "", placeholder: "Optional" }),
  ], { resultKind: "code", outputExt: "css" }),
  "css-shadow": C("Generate shadow", [
    rng("x", "Offset X", -60, 60, { defaultValue: 0, unit: "px" }),
    rng("y", "Offset Y", -60, 60, { defaultValue: 12, unit: "px" }),
    rng("blur", "Blur", 0, 120, { defaultValue: 32, unit: "px" }),
    rng("spread", "Spread", -40, 40, { defaultValue: -8, unit: "px" }),
    rng("opacity", "Opacity", 0, 1, { defaultValue: 0.35, step: 0.01 }),
    clr("color", "Shadow color", { defaultValue: "#000000" }),
    chk("inset", "Inset shadow"),
  ], { resultKind: "code", outputExt: "css" }),
  "border-radius": C("Generate border radius", [
    rng("tl", "Top left", 0, 120, { defaultValue: 16, unit: "px" }),
    rng("tr", "Top right", 0, 120, { defaultValue: 16, unit: "px" }),
    rng("br", "Bottom right", 0, 120, { defaultValue: 16, unit: "px" }),
    rng("bl", "Bottom left", 0, 120, { defaultValue: 16, unit: "px" }),
    seg("unit", "Unit", [["px", "px"], ["%", "%"], ["rem", "rem"]], { defaultValue: "px" }),
  ], { resultKind: "code", outputExt: "css" }),
  "font-pairing": C("Suggest font pairing", [
    sel("style", "Mood", [["modern", "Modern UI"], ["editorial", "Editorial"], ["tech", "Technical"], ["humanist", "Humanist"], ["brutalist", "Expressive"]], { defaultValue: "modern" }),
  ], { resultKind: "code", outputExt: "css" }),
  "font-inspector": C("Inspect font stack", [
    seg("family", "Category", [["sans", "Sans-serif"], ["serif", "Serif"], ["mono", "Monospace"]], { defaultValue: "sans" }),
  ], { resultKind: "keyvalue" }),
  "text-shadow-generator": C("Generate text shadow", [
    rng("x", "Offset X", -30, 30, { defaultValue: 0, unit: "px" }),
    rng("y", "Offset Y", -30, 30, { defaultValue: 4, unit: "px" }),
    rng("blur", "Blur", 0, 48, { defaultValue: 14, unit: "px" }),
    rng("opacity", "Opacity", 0, 1, { defaultValue: 0.45, step: 0.01 }),
    clr("color", "Color", { defaultValue: "#000000" }),
  ], { resultKind: "code", outputExt: "css" }),
  "glassmorphism-generator": C("Generate glassmorphism", [
    rng("blur", "Backdrop blur", 0, 40, { defaultValue: 16, unit: "px" }),
    rng("opacity", "Fill opacity", 0, 0.8, { defaultValue: 0.14, step: 0.01 }),
    rng("border_opacity", "Border opacity", 0, 0.8, { defaultValue: 0.22, step: 0.01 }),
    rng("saturation", "Saturation", 100, 250, { defaultValue: 160, unit: "%" }),
    clr("color", "Tint color", { defaultValue: "#ffffff" }),
  ], { resultKind: "code", outputExt: "css" }),
  "neumorphism-generator": C("Generate neumorphism", [
    clr("color", "Base surface", { defaultValue: "#e0e5ec" }),
    rng("distance", "Distance", 2, 32, { defaultValue: 10, unit: "px" }),
    rng("blur", "Blur", 0, 64, { defaultValue: 20, unit: "px" }),
    rng("intensity", "Intensity", 0.05, 0.35, { defaultValue: 0.15, step: 0.01 }),
    seg("shape", "Shape", [["flat", "Flat"], ["pressed", "Pressed"], ["concave", "Concave"], ["convex", "Convex"]], { defaultValue: "flat" }),
  ], { resultKind: "code", outputExt: "css" }),
  "neo-brutalism-generator": C("Generate neo-brutalism", [
    clr("bg_color", "Background", { defaultValue: "#fde047" }),
    clr("border_color", "Border", { defaultValue: "#111111" }),
    clr("shadow_color", "Hard shadow", { defaultValue: "#111111" }),
    rng("border_width", "Border width", 1, 10, { defaultValue: 3, unit: "px" }),
    rng("offset", "Shadow offset", 0, 20, { defaultValue: 6, unit: "px" }),
    rng("radius", "Radius", 0, 24, { defaultValue: 8, unit: "px" }),
  ], { resultKind: "code", outputExt: "css" }),
  "css-button-generator": C("Generate button CSS", [
    clr("bg_color", "Background", { defaultValue: "#e85d2a" }),
    clr("text_color", "Text color", { defaultValue: "#ffffff" }),
    rng("padding_x", "Horizontal padding", 8, 48, { defaultValue: 20, unit: "px" }),
    rng("padding_y", "Vertical padding", 4, 24, { defaultValue: 10, unit: "px" }),
    rng("radius", "Radius", 0, 48, { defaultValue: 8, unit: "px" }),
    rng("font_size", "Font size", 11, 24, { defaultValue: 14, unit: "px" }),
  ], { resultKind: "code", outputExt: "css" }),
  "css-blob-generator": C("Generate blob CSS", [
    rng("tl", "Top curve", 10, 90, { defaultValue: 62, unit: "%" }),
    rng("tr", "Right curve", 10, 90, { defaultValue: 38, unit: "%" }),
    rng("br", "Bottom curve", 10, 90, { defaultValue: 46, unit: "%" }),
    rng("bl", "Left curve", 10, 90, { defaultValue: 54, unit: "%" }),
    clr("color", "Fill color", { defaultValue: "#e85d2a" }),
  ], { resultKind: "code", outputExt: "css" }),
  "css-noise-generator": C("Generate noise CSS", [
    rng("opacity", "Opacity", 0.02, 0.5, { defaultValue: 0.14, step: 0.01 }),
    rng("frequency", "Grain frequency", 0.1, 2, { defaultValue: 0.8, step: 0.05 }),
    rng("size", "Tile size", 64, 512, { defaultValue: 200, unit: "px" }),
  ], { resultKind: "code", outputExt: "css" }),
  "browser-info": C("Read browser info", [], { interactive: true, resultKind: "keyvalue" }),
  "keyboard-tester": C("Test keyboard", [], { interactive: true, resultKind: "keyvalue" }),

  /* -------------------------------- Data --------------------------------- */
  "csv-to-json": T("Convert to JSON", DATA_HEADER_OPTIONS([chk("infer_types", "Infer numbers and booleans")]), { resultKind: "json", outputExt: "json", textPlaceholder: "name,role\nAda,engineer\nGrace,admiral" }),
  "json-to-csv": T("Convert to CSV", [sel("delimiter", "Delimiter", [[",", "Comma"], ["\t", "Tab"], [";", "Semicolon"]], { defaultValue: "," })], { resultKind: "table", outputExt: "csv" }),
  "csv-to-tsv": T("Convert to TSV", [], { resultKind: "table", outputExt: "tsv" }),
  "tsv-to-csv": T("Convert to CSV", [], { resultKind: "table", outputExt: "csv" }),
  "csv-delimiter-converter": textContract("Change delimiter", [
    sel("from_delimiter", "From", [[",", "Comma"], ["\t", "Tab"], [";", "Semicolon"], ["|", "Pipe"]], { defaultValue: "," }),
    sel("to_delimiter", "To", [[",", "Comma"], ["\t", "Tab"], [";", "Semicolon"], ["|", "Pipe"]], { defaultValue: ";" }),
  ], { resultKind: "table", outputExt: "csv" }),
  "csv-validator": T("Validate CSV", FMT_DELIM(), { resultKind: "keyvalue" }),
  "csv-formatter": textContract("Format CSV", FMT_DELIM([chk("pretty_table", "Align as a table")]), { resultKind: "table", outputExt: "csv" }),
  "csv-analyzer": T("Analyze CSV", FMT_DELIM(), { resultKind: "keyvalue" }),
  "csv-studio": T("Inspect CSV", DATA_HEADER_OPTIONS(), { resultKind: "table" }),
  "csv-cleaner": textContract("Clean CSV", DATA_HEADER_OPTIONS([
    chk("trim", "Trim whitespace", true),
    chk("drop_empty_rows", "Drop empty rows", true),
    chk("normalize_headers", "Normalize headers", true),
    chk("dedupe", "Remove duplicate rows"),
  ]), { resultKind: "table", outputExt: "csv" }),
  "csv-chart": T("Build chart data", FMT_DELIM([
    txt("x_column", "X column", { placeholder: "First column" }),
    txt("y_column", "Y column", { placeholder: "Numeric column" }),
  ]), { resultKind: "table" }),
  "csv-duplicates": textContract("Handle duplicates", FMT_DELIM([
    txt("column", "Key column", { placeholder: "All columns" }),
    sel("action", "Action", [["report", "Report duplicates"], ["remove", "Remove duplicates"]], { defaultValue: "report" }),
  ]), { resultKind: "table" }),
  "csv-missing": textContract("Handle missing values", FMT_DELIM([
    sel("strategy", "Strategy", [["report", "Report only"], ["fill", "Fill empty cells"]], { defaultValue: "report" }),
    txt("fill_value", "Fill with", { placeholder: "0", showIf: (v) => v.strategy === "fill" }),
  ]), { resultKind: "keyvalue" }),
  "csv-split-column": T("Split column", FMT_DELIM([
    txt("column", "Column", { placeholder: "Column name", required: true }),
    txt("separator", "Separator", { defaultValue: "," }),
  ]), { resultKind: "table", outputExt: "csv" }),
  "csv-merge-columns": T("Merge columns", FMT_DELIM([
    txt("new_column", "New column name", { placeholder: "Full name" }),
    txt("separator", "Join with", { defaultValue: " " }),
    chk("drop_source", "Remove source columns"),
  ]), { resultKind: "table", outputExt: "csv" }),
  "csv-sort-filter": textContract("Sort and filter", FMT_DELIM([
    txt("sort_column", "Sort by", { placeholder: "Column name" }),
    sel("direction", "Direction", [["asc", "Ascending"], ["desc", "Descending"]], { defaultValue: "asc", showIf: (v) => Boolean(String(v.sort_column ?? "").trim()) }),
    txt("filter_column", "Filter column", { placeholder: "Optional" }),
    sel("filter_op", "Operator", [["contains", "Contains"], ["eq", "Equals"], ["ne", "Does not equal"], ["starts_with", "Starts with"], ["ends_with", "Ends with"], ["gt", "Greater than"], ["lt", "Less than"]], { defaultValue: "contains", showIf: (v) => Boolean(String(v.filter_column ?? "").trim()) }),
    txt("filter_value", "Filter value", { placeholder: "Value to match", required: true, showIf: (v) => Boolean(String(v.filter_column ?? "").trim()) }),
  ]), { resultKind: "table", outputExt: "csv" }),
  "csv-to-sql": T("Convert to SQL", DATA_HEADER_OPTIONS([
    txt("table_name", "Table name", { defaultValue: "records" }),
    chk("infer_types", "Infer column types", true),
  ]), { resultKind: "code", outputExt: "sql" }),
  "json-formatter": T("Format JSON", [num("indent", "Indent spaces", { defaultValue: 2, min: 0, max: 8 })], { resultKind: "json", outputExt: "json", example: { label: "Sample JSON", value: '{"name":"rustyKit","offline":true,"tools":547}' } }),
  "json-minifier": T("Minify JSON", [], { resultKind: "json", outputExt: "json" }),
  "json-validator": T("Validate JSON", [], { resultKind: "keyvalue", outputExt: "json" }),
  "json-viewer": T("View JSON tree", [], { resultKind: "json", outputExt: "json" }),
  "json-schema": T("Generate JSON schema", [], { resultKind: "json", outputExt: "json" }),
  "json-studio": T("Process JSON", [
    sel("action", "Action", [["format", "Format"], ["minify", "Minify"], ["validate", "Validate"], ["sort", "Sort keys"], ["flatten", "Flatten"], ["unflatten", "Unflatten"], ["view", "Tree view"]], { defaultValue: "format" }),
    num("indent", "Indent spaces", { defaultValue: 2, min: 0, max: 8, showIf: (v) => ["format", "sort", "flatten", "unflatten"].includes(String(v.action)) }),
    { key: "sort_keys", label: "Sort keys", type: "checkbox", defaultValue: false, showIf: (v) => v.action === "format" },
  ], { resultKind: "json", outputExt: "json" }),
  "json-sort-keys": T("Sort JSON keys", [
    sel("direction", "Direction", [["asc", "Ascending"], ["desc", "Descending"]], { defaultValue: "asc" }),
    num("indent", "Indent spaces", { defaultValue: 2, min: 0, max: 8 }),
  ], { resultKind: "json", outputExt: "json" }),
  "json-flatten": T("Flatten JSON", [
    txt("separator", "Separator", { defaultValue: "." }),
    num("indent", "Indent spaces", { defaultValue: 2, min: 0, max: 8 }),
  ], { resultKind: "json", outputExt: "json" }),
  "json-unflatten": T("Unflatten JSON", [
    txt("separator", "Separator", { defaultValue: "." }),
    num("indent", "Indent spaces", { defaultValue: 2, min: 0, max: 8 }),
  ], { resultKind: "json", outputExt: "json" }),
  "json-escape": textContract("Escape JSON string", [chk("strip_quotes", "Remove outer quotes")], { resultKind: "text" }),
  "json-unescape": T("Unescape JSON string", [], { resultKind: "text" }),
  "json-path": textContract("Query JSON path", [
    txt("path", "Path", { placeholder: "$.items[0].name", required: true }),
  ], { textPlaceholder: '{"items":[{"name":"rustyKit"}]}', resultKind: "json", outputExt: "json", example: { label: "Sample document", value: '{\n  "tools": [\n    {"name": "PDF Merge", "engine": "Pdf"},\n    {"name": "Image Compress", "engine": "Image"}\n  ]\n}' } }),
  "json-to-typescript": T("Generate TypeScript", [
    txt("interface_name", "Root name", { defaultValue: "Root" }),
  ], { resultKind: "code", outputExt: "ts", textPlaceholder: '{"id":1,"name":"rustyKit"}' }),
  "json-diff": textContract("Compare JSON", [
    { key: "right", label: "Modified JSON", type: "textarea", placeholder: "Paste the modified JSON…" },
  ], { textParamKey: "left", textPlaceholder: "Paste the original JSON…", resultKind: "table", outputExt: "json" }),
  "json-to-sql": T("Convert to SQL", [txt("table_name", "Table name", { defaultValue: "records" })], { resultKind: "code", outputExt: "sql" }),
  "sql-formatter": T("Format SQL", [
    num("indent", "Indent spaces", { defaultValue: 2, min: 0, max: 8 }),
    chk("uppercase", "Uppercase keywords", true),
  ], { resultKind: "code", outputExt: "sql" }),
  "sql-minifier": T("Minify SQL", [], { resultKind: "code", outputExt: "sql" }),
  "sql-insert-generator": T("Generate INSERT", [txt("table_name", "Table name", { defaultValue: "records" })], { resultKind: "code", outputExt: "sql", textPlaceholder: '[{"id":1,"name":"Ada"}]' }),
  "sql-in-clause": T("Build IN clause", [
    txt("column", "Column", { defaultValue: "id" }),
    sel("quote_mode", "Quoting", [["auto", "Auto"], ["single", "Single quotes"], ["none", "No quotes"]], { defaultValue: "auto" }),
    chk("unique", "Remove duplicates", true),
  ], { resultKind: "text", outputExt: "sql", textPlaceholder: "1, 2, 3, 4" }),
  "yaml-formatter": T("Format YAML", [], { resultKind: "code", outputExt: "yaml" }),
  "xml-formatter": T("Format XML", [num("indent", "Indent spaces", { defaultValue: 2, min: 0, max: 8 })], { resultKind: "code", outputExt: "xml" }),
  "xml-validator": T("Validate XML", [], { resultKind: "keyvalue" }),
  "yaml-json": textContract("Convert YAML ↔ JSON", [
    seg("direction", "Direction", [["json", "YAML → JSON"], ["yaml", "JSON → YAML"]], { defaultValue: "json" }),
    num("indent", "Indent spaces", { defaultValue: 2, min: 0, max: 8 }),
  ], { resultKind: "code", outputExt: "json", textPlaceholder: "name: rustyKit\ntools: 547" }),
  "mock-data-generator": C("Generate mock data", [
    num("count", "Rows", { defaultValue: 10, min: 1, max: 1000 }),
    sel("format", "Format", [["json", "JSON"], ["csv", "CSV"]], { defaultValue: "json" }),
    num("seed", "Seed", { placeholder: "Random" }),
  ], { resultKind: "json", outputExt: "json" }),
  "mock-json": C("Generate mock JSON", [
    num("count", "Rows", { defaultValue: 10, min: 1, max: 1000 }),
    num("seed", "Seed", { placeholder: "Random" }),
  ], { resultKind: "json", outputExt: "json" }),
  "mock-csv": C("Generate mock CSV", [
    num("count", "Rows", { defaultValue: 10, min: 1, max: 1000 }),
    num("seed", "Seed", { placeholder: "Random" }),
  ], { resultKind: "table", outputExt: "csv" }),
  "statistics-calculator": textContract("Calculate statistics", [], { resultKind: "keyvalue", textPlaceholder: "12, 18, 9, 24, 31, 7" }),
  "standard-deviation": textContract("Calculate standard deviation", [], { resultKind: "keyvalue", textPlaceholder: "12, 18, 9, 24, 31, 7" }),
  "percentile-calculator": textContract("Calculate percentile", [
    num("percentile", "Percentile", { defaultValue: 95, min: 0, max: 100, unit: "%" }),
  ], { resultKind: "keyvalue", textPlaceholder: "12, 18, 9, 24, 31, 7" }),
  "average-calculator": textContract("Calculate averages", [], { resultKind: "keyvalue", textPlaceholder: "12, 18, 9, 24, 31, 7" }),
  "weighted-average": textContract("Calculate weighted average", [
    txt("values", "Values", { placeholder: "10, 20, 30", required: true }),
    txt("weights", "Weights", { placeholder: "1, 2, 3", required: true }),
  ], { resultKind: "keyvalue", coerce: { values: "number-list", weights: "number-list" } }),

  /* -------------------------------- Text --------------------------------- */
  "markdown-editor": textContract("Preview Markdown", [], { textPlaceholder: "# Title\n\nWrite Markdown…", resultKind: "code", outputExt: "html", example: { label: "Sample Markdown", value: "# Release notes\n\n**v0.1** ships 547 tools.\n\n- Fast\n- Offline\n- Clean" } }),
  "markdown-preview": textContract("Preview Markdown", [], { textPlaceholder: "# Title\n\nWrite Markdown…", resultKind: "code", outputExt: "html" }),
  "markdown-to-html": textContract("Convert to HTML", [], { resultKind: "code", outputExt: "html", textPlaceholder: "# Title\n\nWrite Markdown…" }),
  "html-to-markdown": textContract("Convert to Markdown", [], { resultKind: "text", outputExt: "md", textPlaceholder: "<h1>Hello</h1><p>World</p>" }),
  "markdown-toc": textContract("Generate table of contents", [num("max_depth", "Heading depth", { defaultValue: 3, min: 1, max: 6 })], { resultKind: "text", outputExt: "md" }),
  "markdown-link-extractor": textContract("Extract links", [], { resultKind: "table" }),
  "markdown-formatter": textContract("Format Markdown", [sel("bullet", "Bullet", [["-", "Dash"], ["*", "Asterisk"], ["+", "Plus"]], { defaultValue: "-" })], { resultKind: "text", outputExt: "md" }),
  "text-cleaner": textContract("Clean text", [
    chk("trim_lines", "Trim each line", true),
    chk("collapse_spaces", "Collapse extra spaces", true),
    chk("remove_empty_lines", "Remove empty lines"),
    chk("strip_html", "Strip HTML tags"),
  ], { resultKind: "text" }),
  "text-analyzer": textContract("Analyze text", [], { resultKind: "keyvalue", example: { label: "Sample text", value: "rustyKit is a private, offline toolkit. It runs every tool on your device." } }),
  "word-counter": textContract("Count words", [], { resultKind: "keyvalue" }),
  "character-counter": textContract("Count characters", [], { resultKind: "keyvalue" }),
  "sentence-counter": textContract("Count sentences", [], { resultKind: "keyvalue" }),
  "paragraph-counter": textContract("Count paragraphs", [], { resultKind: "keyvalue" }),
  "line-counter": textContract("Count lines", [], { resultKind: "keyvalue" }),
  "reading-time": textContract("Estimate reading time", [num("wpm", "Words per minute", { defaultValue: 200, min: 50, max: 1000 })], { resultKind: "keyvalue" }),
  "case-converter": textContract("Convert case", [
    sel("target", "Target case", [
      ["upper", "UPPERCASE"],
      ["lower", "lowercase"],
      ["title", "Title Case"],
      ["sentence", "Sentence case"],
      ["camel", "camelCase"],
      ["pascal", "PascalCase"],
      ["snake", "snake_case"],
      ["kebab", "kebab-case"],
    ], { defaultValue: "upper" }),
  ], { resultKind: "text" }),
  "find-replace": textContract("Replace text", [
    txt("find", "Find", { placeholder: "Search term", required: true }),
    txt("replacement", "Replace with", { placeholder: "Replacement" }),
    chk("case_sensitive", "Match case"),
    chk("is_regex", "Regular expression"),
  ], { resultKind: "text", example: { label: "Sample text", value: "The cat sat on the mat. The cat slept." } }),
  "remove-duplicate-lines": textContract("Remove duplicate lines", [chk("case_sensitive", "Match case"), chk("trim", "Trim lines", true)], { resultKind: "text" }),
  "sort-lines": textContract("Sort lines", [
    sel("direction", "Order", [["asc", "Ascending"], ["desc", "Descending"]], { defaultValue: "asc" }),
    chk("case_sensitive", "Match case"),
    chk("numeric", "Numeric sort"),
  ], { resultKind: "text" }),
  "reverse-lines": textContract("Reverse lines", [], { resultKind: "text" }),
  "remove-empty-lines": textContract("Remove empty lines", [chk("whitespace_only", "Treat whitespace-only lines as empty", true)], { resultKind: "text" }),
  "shuffle-lines": textContract("Shuffle lines", [num("seed", "Seed", { placeholder: "Random" })], { resultKind: "text" }),
  "trim-whitespace": textContract("Trim whitespace", [chk("per_line", "Trim each line", true)], { resultKind: "text" }),
  "remove-extra-spaces": textContract("Collapse spaces", [chk("collapse_newlines", "Also collapse blank lines")], { resultKind: "text" }),
  "strip-html-tags": textContract("Strip HTML", [], { resultKind: "text", textPlaceholder: "<p>Hello <strong>world</strong></p>" }),
  "smart-quotes": textContract("Convert quotes", [
    seg("direction", "Direction", [["to-smart", "Straight → smart"], ["to-straight", "Smart → straight"]], { defaultValue: "to-smart" }),
  ], { resultKind: "text" }),
  "line-numbers": textContract("Number lines", [
    num("start", "Start at", { defaultValue: 1, min: 0 }),
    txt("separator", "Separator", { defaultValue: ". " }),
  ], { resultKind: "text" }),
  "extract-urls": textContract("Extract URLs", [chk("unique", "Remove duplicates", true)], { resultKind: "text" }),
  "extract-emails": textContract("Extract emails", [chk("unique", "Remove duplicates", true)], { resultKind: "text" }),
  "extract-hashtags": textContract("Extract hashtags", [chk("unique", "Remove duplicates", true)], { resultKind: "text" }),
  "extract-mentions": textContract("Extract mentions", [chk("unique", "Remove duplicates", true)], { resultKind: "text" }),
  "extract-numbers": textContract("Extract numbers", [chk("unique", "Remove duplicates", true)], { resultKind: "text" }),
  "extract-phone-numbers": textContract("Extract phone numbers", [chk("unique", "Remove duplicates", true)], { resultKind: "text" }),
  "duplicate-word-finder": textContract("Find duplicate words", [
    chk("case_sensitive", "Match case"),
    num("min_count", "Minimum occurrences", { defaultValue: 2, min: 2 }),
  ], { resultKind: "table" }),
  "repeated-phrase-finder": textContract("Find repeated phrases", [
    num("min_words", "Minimum words", { defaultValue: 2, min: 2, max: 10 }),
    num("max_words", "Maximum words", { defaultValue: 4, min: 2, max: 12 }),
    num("min_count", "Minimum occurrences", { defaultValue: 2, min: 2 }),
  ], { resultKind: "table" }),
  "fancy-text-generator": textContract("Generate fancy text", [
    sel("style", "Style", ["bold", "italic", "cursive", "bubble", "small-caps", "strikethrough", "upside-down"], { defaultValue: "bold" }),
  ], { resultKind: "text" }),
  "bold-text-generator": T("Make bold text", [], { resultKind: "text" }),
  "italic-text-generator": T("Make italic text", [], { resultKind: "text" }),
  "cursive-text-generator": T("Make cursive text", [], { resultKind: "text" }),
  "strikethrough-text": T("Strike through text", [], { resultKind: "text" }),
  "upside-down-text": T("Flip text upside down", [], { resultKind: "text" }),
  "small-caps-text": T("Make small caps", [], { resultKind: "text" }),
  "bubble-text": T("Make bubble text", [], { resultKind: "text" }),
  "fancy-to-plain-text": T("Convert fancy text to plain", [], { resultKind: "text" }),
  "text-redactor": textContract("Redact text", [
    chk("emails", "Redact emails", true),
    chk("phones", "Redact phone numbers", true),
    chk("ips", "Redact IP addresses", true),
    txt("replacement", "Replace with", { defaultValue: "[REDACTED]" }),
    txt("pattern", "Custom pattern", { placeholder: "Optional regex" }),
  ], { resultKind: "text" }),
  "social-character-counter": textContract("Count for social", [], { resultKind: "table" }),
  "thread-splitter": textContract("Split into thread", [
    num("max_length", "Characters per post", { defaultValue: 280, min: 20, max: 10000 }),
    chk("numbering", "Number posts", true),
  ], { resultKind: "text" }),
  "caption-formatter": textContract("Format caption", [
    chk("hashtags", "Append hashtags"),
    num("spacer", "Spacer lines", { defaultValue: 1, min: 0, max: 5 }),
  ], { resultKind: "text" }),
  "line-break-formatter": textContract("Format line breaks", [
    sel("platform", "Platform", [["twitter", "X / Twitter"], ["instagram", "Instagram"], ["linkedin", "LinkedIn"], ["generic", "Generic"]], { defaultValue: "generic" }),
  ], { resultKind: "text" }),
  "hashtag-formatter": textContract("Format hashtags", [
    sel("style", "Style", [["pascal", "PascalCase"], ["lower", "lowercase"], ["title", "TitleCase"]], { defaultValue: "pascal" }),
  ], { resultKind: "text" }),
  "lorem-ipsum": C("Generate Lorem Ipsum", [
    sel("unit", "Unit", [["paragraphs", "Paragraphs"], ["sentences", "Sentences"], ["words", "Words"]], { defaultValue: "paragraphs" }),
    num("count", "How many", { defaultValue: 3, min: 1, max: 50 }),
    chk("start_with_lorem", "Start with “Lorem ipsum”", true),
  ], { resultKind: "text", outputExt: "txt" }),

  /* -------------------------------- Crypto ------------------------------- */
  "hash-generator": textContract("Generate hashes", [
    sel("algorithm", "Algorithm", [["all", "All hashes"], "md5", "sha1", "sha256", "sha384", "sha512"], { defaultValue: "all" }),
    pw("hmac_key", "HMAC key", { placeholder: "Optional" }),
    chk("uppercase", "Uppercase hex"),
  ], { resultKind: "keyvalue", textPlaceholder: "Text to hash…", example: { label: "Sample text", value: "abc" } }),
  "file-hash": fileContract(ANY_FILTER, "Hash file", [
    sel("algorithm", "Algorithm", [["all", "All hashes"], "md5", "sha1", "sha256", "sha384", "sha512"], { defaultValue: "sha256" }),
    txt("expected", "Expected checksum", { placeholder: "Optional: verify against this value" }),
    chk("uppercase", "Uppercase hex"),
  ], { resultKind: "keyvalue" }),
  "random-string": C("Generate random string", [
    num("length", "Length", { defaultValue: 24, min: 1, max: 4096 }),
    num("count", "How many", { defaultValue: 1, min: 1, max: 100 }),
    chk("uppercase", "Uppercase", true),
    chk("lowercase", "Lowercase", true),
    chk("numbers", "Numbers", true),
    chk("symbols", "Symbols"),
  ], { resultKind: "text", outputExt: "txt" }),
  "secret-generator": C("Generate secret", [
    num("bytes", "Bytes", { defaultValue: 32, min: 1, max: 4096 }),
    sel("format", "Format", [["hex", "Hex"], ["base64", "Base64"]], { defaultValue: "hex" }),
    num("count", "How many", { defaultValue: 1, min: 1, max: 100 }),
  ], { resultKind: "text", outputExt: "txt" }),
  "totp-generator": C("Generate TOTP", [
    txt("secret", "Base32 secret", { placeholder: "GEZDGNBVGY3TQOJQ…", required: true }),
    num("digits", "Digits", { defaultValue: 6, min: 4, max: 10 }),
    num("step", "Period", { defaultValue: 30, min: 5, max: 300, unit: "s" }),
    txt("issuer", "Issuer", { placeholder: "Optional" }),
    txt("account", "Account", { placeholder: "you@example.com" }),
  ], { resultKind: "keyvalue" }),
  "password-generator": C("Generate passwords", [
    num("length", "Length", { defaultValue: 20, min: 4, max: 256 }),
    num("count", "How many", { defaultValue: 1, min: 1, max: 100 }),
    chk("uppercase", "Uppercase", true),
    chk("lowercase", "Lowercase", true),
    chk("numbers", "Numbers", true),
    chk("symbols", "Symbols", true),
    chk("exclude_ambiguous", "Exclude look-alike characters", true),
  ], { resultKind: "text", outputExt: "txt" }),
  "passphrase-generator": C("Generate passphrase", [
    num("words", "Words", { defaultValue: 5, min: 2, max: 12 }),
    txt("separator", "Separator", { defaultValue: "-" }),
    num("count", "How many", { defaultValue: 1, min: 1, max: 100 }),
    chk("capitalize", "Capitalize words"),
    chk("include_number", "Add a number"),
  ], { resultKind: "text", outputExt: "txt" }),
  "key-pair-generator": C("Generate key pair", [
    sel("algorithm", "Algorithm", ["ed25519", "ecdsa"], { defaultValue: "ed25519" }),
  ], { resultKind: "code", outputExt: "pem" }),
  "ssh-key-generator": C("Generate SSH key", [
    sel("algorithm", "Algorithm", ["ed25519", "rsa"], { defaultValue: "ed25519" }),
    sel("bits", "RSA key size", [["2048", "2048 bit"], ["3072", "3072 bit"], ["4096", "4096 bit"]], { defaultValue: "2048", showIf: (v) => v.algorithm === "rsa" }),
    txt("comment", "Comment", { placeholder: "user@machine" }),
    pw("passphrase", "Passphrase", { placeholder: "Optional" }),
  ], { resultKind: "code", outputExt: "pub" }),
  "rsa-key-generator": C("Generate RSA key", [
    sel("bits", "Key size", [["2048", "2048 bit"], ["3072", "3072 bit"], ["4096", "4096 bit"]], { defaultValue: "2048" }),
    sel("format", "Format", [["pem", "PEM"], ["openssh", "OpenSSH"]], { defaultValue: "pem" }),
  ], { resultKind: "code", outputExt: "pem" }),
  "encrypt-text": textContract("Encrypt text", [pw("passphrase", "Passphrase", { required: true })], { resultKind: "text", textPlaceholder: "Enter plaintext to encrypt…" }),
  "decrypt-text": textContract("Decrypt text", [pw("passphrase", "Passphrase", { required: true })], { resultKind: "text", textPlaceholder: "Paste RKENC1:… ciphertext…" }),
  "encrypt-file": fileContract(ANY_FILTER, "Encrypt file", [pw("passphrase", "Passphrase", { required: true })], { resultKind: "file", outputExt: "rkenc" }),
  "decrypt-file": fileContract(ANY_FILTER, "Decrypt file", [pw("passphrase", "Passphrase", { required: true })], { resultKind: "file" }),
  "random-hex": C("Generate random hex", [
    num("bytes", "Bytes", { defaultValue: 16, min: 1, max: 4096 }),
    num("count", "How many", { defaultValue: 1, min: 1, max: 100 }),
    chk("uppercase", "Uppercase"),
  ], { resultKind: "text", outputExt: "txt" }),
  "random-base64": C("Generate random Base64", [
    num("bytes", "Bytes", { defaultValue: 24, min: 1, max: 4096 }),
    num("count", "How many", { defaultValue: 1, min: 1, max: 100 }),
    chk("url_safe", "URL-safe"),
    chk("no_padding", "No padding"),
  ], { resultKind: "text", outputExt: "txt" }),
  "pin-generator": C("Generate PIN", [
    num("length", "Digits", { defaultValue: 6, min: 1, max: 12 }),
    num("count", "How many", { defaultValue: 1, min: 1, max: 100 }),
    chk("avoid_sequential", "Avoid sequences"),
    chk("unique_digits", "Unique digits"),
  ], { resultKind: "text", outputExt: "txt" }),
};
