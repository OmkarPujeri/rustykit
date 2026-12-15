mod csv_ops;
mod json_ops;
mod sql_stats_mock;
mod yaml_xml;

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
        KitError::InvalidInput(format!("Missing required string parameter ({})", keys.join(" | ")))
    })
}

pub(crate) fn get_bool(params: &Value, keys: &[&str], default: bool) -> bool {
    for k in keys {
        if let Some(b) = params.get(*k).and_then(|v| v.as_bool()) {
            return b;
        }
    }
    default
}

pub(crate) fn get_usize(params: &Value, keys: &[&str], default: usize) -> usize {
    for k in keys {
        if let Some(u) = params.get(*k).and_then(|v| v.as_u64()) {
            return u as usize;
        }
    }
    default
}

/// Execute any data, CSV/TSV, JSON, YAML, XML, SQL, statistics, or mock-data operation.
pub fn execute(mode: &str, params: Value) -> KitResult<Value> {
    match mode {
        "json-studio"
        | "json-formatter"
        | "json-minifier"
        | "json-validator"
        | "json-viewer"
        | "json-diff"
        | "json-sort-keys"
        | "json-flatten"
        | "json-unflatten"
        | "json-escape"
        | "json-unescape"
        | "json-path"
        | "json-to-typescript"
        | "json-schema"
        | "json-to-csv"
        | "json-to-sql"
        | "yaml-json" => json_ops::handle(mode, &params),

        "yaml-formatter" | "xml-formatter" | "xml-validator" => yaml_xml::handle(mode, &params),

        "csv-studio"
        | "csv-to-json"
        | "tsv-to-csv"
        | "csv-to-tsv"
        | "csv-delimiter-converter"
        | "csv-validator"
        | "csv-formatter"
        | "csv-analyzer"
        | "csv-cleaner"
        | "csv-chart"
        | "csv-duplicates"
        | "csv-missing"
        | "csv-split-column"
        | "csv-merge-columns"
        | "csv-sort-filter"
        | "csv-to-sql" => csv_ops::handle(mode, &params),

        "sql-formatter"
        | "sql-minifier"
        | "sql-insert-generator"
        | "sql-in-clause"
        | "statistics-calculator"
        | "standard-deviation"
        | "percentile-calculator"
        | "average-calculator"
        | "weighted-average"
        | "mock-data-generator"
        | "mock-json"
        | "mock-csv" => sql_stats_mock::handle(mode, &params),

        _ => Err(KitError::UnsupportedFormat(format!(
            "Unknown engine-data mode: {mode}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_json_format_minify_validate_view() {
        let formatted = execute("json-formatter", json!({ "input": "{\"b\":1,\"a\":2}", "indent": 2 })).unwrap();
        assert!(formatted["output"].as_str().unwrap().contains("\n"));

        let minified = execute("json-minifier", json!({ "input": "{\n  \"a\": 1,\n  \"b\": 2\n}" })).unwrap();
        assert_eq!(minified["output"], "{\"a\":1,\"b\":2}");

        let valid = execute("json-validator", json!({ "input": "{\"ok\":true}" })).unwrap();
        assert_eq!(valid["valid"], true);

        let invalid = execute("json-validator", json!({ "input": "{\n  \"ok\": \n}" })).unwrap();
        assert_eq!(invalid["valid"], false);
        assert!(invalid["line"].as_u64().unwrap() >= 2);
        assert!(invalid["column"].as_u64().unwrap() >= 1);

        let viewer = execute("json-viewer", json!({ "input": "{\"users\":[{\"name\":\"Ada\"}]}" })).unwrap();
        assert_eq!(viewer["root_type"], "object");
        assert!(viewer["stats"]["max_depth"].as_u64().unwrap() >= 3);

        let studio = execute("json-studio", json!({ "input": "{\"z\":1,\"a\":2}", "sort_keys": true })).unwrap();
        assert_eq!(studio["valid"], true);
    }

    #[test]
    fn test_json_diff_sort_flatten_escape_path() {
        let diff = execute(
            "json-diff",
            json!({
                "input": "{\"a\":1,\"b\":2,\"c\":3}",
                "compare_to": "{\"a\":1,\"b\":99,\"d\":4}"
            }),
        )
        .unwrap();
        assert_eq!(diff["equal"], false);
        assert_eq!(diff["changed"], 1);
        assert_eq!(diff["removed"], 1);
        assert_eq!(diff["added"], 1);

        let sorted = execute("json-sort-keys", json!({ "input": "{\"b\":1,\"a\":2}", "order": "asc" })).unwrap();
        let out_str = sorted["output"].as_str().unwrap();
        assert!(out_str.find("\"a\"").unwrap() < out_str.find("\"b\"").unwrap());

        let flat = execute("json-flatten", json!({ "input": "{\"user\":{\"name\":\"Ada\",\"tags\":[\"rust\",\"wasm\"]}}" })).unwrap();
        assert_eq!(flat["parsed"]["user.name"], "Ada");
        assert_eq!(flat["parsed"]["user.tags.1"], "wasm");

        let unflat = execute("json-unflatten", json!({ "input": flat["output"] })).unwrap();
        assert_eq!(unflat["parsed"]["user"]["name"], "Ada");
        assert_eq!(unflat["parsed"]["user"]["tags"][1], "wasm");

        let esc = execute("json-escape", json!({ "input": "hello\n\"world\"" })).unwrap();
        let unesc = execute("json-unescape", json!({ "input": esc["output"] })).unwrap();
        assert_eq!(unesc["output"], "hello\n\"world\"");

        let jp = execute(
            "json-path",
            json!({
                "input": "{\"store\":{\"books\":[{\"title\":\"Rust\",\"price\":30},{\"title\":\"C\",\"price\":20}]}}",
                "path": "$.store.books[*].title"
            }),
        )
        .unwrap();
        assert_eq!(jp["count"], 2);
        assert_eq!(jp["matches"][0], "Rust");

        let jp_rec = execute(
            "json-path",
            json!({
                "input": "{\"a\":{\"price\":10},\"b\":[{\"price\":20}]}",
                "path": "$..price"
            }),
        )
        .unwrap();
        assert_eq!(jp_rec["count"], 2);

        let jp_idx = execute(
            "json-path",
            json!({ "input": "{\"items\":[10,20,30]}", "path": "$.items[1]" }),
        )
        .unwrap();
        assert_eq!(jp_idx["matches"][0], 20);
    }

    #[test]
    fn test_json_ts_schema_csv_sql_yaml() {
        let ts = execute("json-to-typescript", json!({ "input": "{\"id\":1,\"name\":\"Ada\"}", "root_name": "User" })).unwrap();
        assert!(ts["output"].as_str().unwrap().contains("export interface User"));

        let inferred = execute("json-schema", json!({ "input": "{\"id\":1,\"name\":\"Ada\"}" })).unwrap();
        assert_eq!(inferred["schema"]["type"], "object");

        let validated = execute(
            "json-schema",
            json!({
                "input": "{\"id\":1}",
                "schema": {"type":"object","required":["id","name"],"properties":{"id":{"type":"integer"}}}
            }),
        )
        .unwrap();
        assert_eq!(validated["valid"], false);

        let csv_res = execute("json-to-csv", json!({ "input": "[{\"a\":1,\"b\":\"x\"},{\"a\":2,\"b\":\"y\"}]" })).unwrap();
        assert_eq!(csv_res["row_count"], 2);
        assert!(csv_res["output"].as_str().unwrap().contains("a,b"));

        let sql_res = execute("json-to-sql", json!({ "input": "[{\"id\":1,\"name\":\"O'Brien\"}]", "table": "users" })).unwrap();
        assert!(sql_res["output"].as_str().unwrap().contains("O''Brien"));

        let yaml = execute("yaml-json", json!({ "input": "name: RustyKit\nversion: 1" })).unwrap();
        assert_eq!(yaml["direction"], "yaml-to-json");
        assert_eq!(yaml["parsed"]["name"], "RustyKit");
    }

    #[test]
    fn test_yaml_and_xml() {
        let yf = execute("yaml-formatter", json!({ "input": "b:  2\na:\n  - x\n  - y" })).unwrap();
        assert_eq!(yf["valid"], true);

        let xf = execute("xml-formatter", json!({ "input": "<root><item id=\"1\">hi</item></root>" })).unwrap();
        assert_eq!(xf["valid"], true);
        assert!(xf["output"].as_str().unwrap().contains('\n'));

        let xv_ok = execute("xml-validator", json!({ "input": "<root><a/></root>" })).unwrap();
        assert_eq!(xv_ok["valid"], true);

        let xv_bad = execute("xml-validator", json!({ "input": "<root><a></root>" })).unwrap();
        assert_eq!(xv_bad["valid"], false);
    }

    #[test]
    fn test_csv_suite() {
        let sample = "name,age,city\nAlice,30,NYC\nBob,25,LA\nAlice,30,NYC\n";
        let studio = execute("csv-studio", json!({ "input": sample })).unwrap();
        assert_eq!(studio["row_count"], 3);

        let to_json = execute("csv-to-json", json!({ "input": "name,age\nAlice,30" })).unwrap();
        assert_eq!(to_json["records"][0]["age"], 30);

        let tsv = execute("csv-to-tsv", json!({ "input": "a,b\n1,2" })).unwrap();
        assert!(tsv["output"].as_str().unwrap().contains('\t'));

        let back_csv = execute("tsv-to-csv", json!({ "input": tsv["output"] })).unwrap();
        assert!(back_csv["output"].as_str().unwrap().contains("a,b"));

        let delim = execute("csv-delimiter-converter", json!({ "input": "a,b\n1,2", "to_delimiter": ";" })).unwrap();
        assert!(delim["output"].as_str().unwrap().contains("a;b"));

        let val_ok = execute("csv-validator", json!({ "input": "a,b\n1,2" })).unwrap();
        assert_eq!(val_ok["valid"], true);

        let val_bad = execute("csv-validator", json!({ "input": "a,b\n1,2,3" })).unwrap();
        assert_eq!(val_bad["valid"], false);

        let fmt = execute("csv-formatter", json!({ "input": "a,b\n1,2", "align": true })).unwrap();
        assert!(fmt["output"].as_str().unwrap().contains(" | "));

        let analyzer = execute("csv-analyzer", json!({ "input": "name,score\nA,10\nB,20\nC," })).unwrap();
        assert_eq!(analyzer["columns"][1]["missing"], 1);

        let cleaner = execute("csv-cleaner", json!({ "input": " name , age \n Alice , 30 \n , \n Alice , 30 ", "deduplicate": true })).unwrap();
        assert_eq!(cleaner["row_count"], 1);

        let chart = execute("csv-chart", json!({ "input": "month,sales\nJan,100\nFeb,200" })).unwrap();
        assert_eq!(chart["labels"][0], "Jan");
        assert_eq!(chart["series"][0]["data"][1], 200.0);

        let dupes = execute("csv-duplicates", json!({ "input": sample })).unwrap();
        assert_eq!(dupes["duplicate_count"], 1);

        let missing = execute("csv-missing", json!({ "input": "a,b\n1,\n2,ok", "strategy": "fill", "fill_value": "N/A" })).unwrap();
        assert_eq!(missing["total_missing"], 1);
        assert!(missing["output"].as_str().unwrap().contains("N/A"));

        let split = execute("csv-split-column", json!({ "input": "full_name,age\nAda Lovelace,36", "column": "full_name" })).unwrap();
        assert!(split["output"].as_str().unwrap().contains("Ada,Lovelace,36"));

        let merge = execute("csv-merge-columns", json!({ "input": "first,last,age\nAda,Lovelace,36", "columns": ["first", "last"], "new_column": "name" })).unwrap();
        assert!(merge["output"].as_str().unwrap().contains("Ada Lovelace"));

        let sort_f = execute("csv-sort-filter", json!({ "input": "name,score\nA,10\nB,30\nC,20", "filter_column": "score", "filter_op": "gt", "filter_value": "15", "sort_column": "score", "order": "desc" })).unwrap();
        assert_eq!(sort_f["row_count"], 2);

        let sql = execute("csv-to-sql", json!({ "input": "id,name\n1,Ada", "table": "users" })).unwrap();
        assert!(sql["output"].as_str().unwrap().contains("INSERT INTO users"));
    }

    #[test]
    fn test_sql_stats_and_mock() {
        let fmt = execute("sql-formatter", json!({ "input": "select id, name from users where active = 1" })).unwrap();
        assert!(fmt["output"].as_str().unwrap().contains("SELECT"));

        let min = execute("sql-minifier", json!({ "input": "SELECT *\n-- comment\nFROM   users /* block */ WHERE id = 1;" })).unwrap();
        assert_eq!(min["output"], "SELECT * FROM users WHERE id = 1;");

        let ins = execute("sql-insert-generator", json!({ "table": "items", "rows": [{"id":1,"name":"Pen"}] })).unwrap();
        assert!(ins["output"].as_str().unwrap().contains("INSERT INTO items"));

        let inc = execute("sql-in-clause", json!({ "column": "user_id", "input": "10, 20, 10, 30" })).unwrap();
        assert_eq!(inc["output"], "user_id IN (10, 20, 30)");

        let stats = execute("statistics-calculator", json!({ "input": "2, 4, 4, 4, 5, 5, 7, 9" })).unwrap();
        assert_eq!(stats["mean"], 5.0);
        assert_eq!(stats["population_std_dev"], 2.0);

        let sd = execute("standard-deviation", json!({ "numbers": [2, 4, 4, 4, 5, 5, 7, 9] })).unwrap();
        assert_eq!(sd["population_std_dev"], 2.0);

        let pct = execute("percentile-calculator", json!({ "numbers": [10, 20, 30, 40, 50], "percentile": 50 })).unwrap();
        assert_eq!(pct["value"], 30.0);

        let avg = execute("average-calculator", json!({ "numbers": [4, 16] })).unwrap();
        assert_eq!(avg["arithmetic_mean"], 10.0);
        assert!((avg["geometric_mean"].as_f64().unwrap() - 8.0).abs() < 1e-9);

        let wavg = execute("weighted-average", json!({ "values": [80, 90], "weights": [1, 3] })).unwrap();
        assert_eq!(wavg["weighted_average"], 87.5);

        let mock_j = execute("mock-json", json!({ "count": 5, "seed": 42 })).unwrap();
        assert_eq!(mock_j["count"], 5);

        let mock_c = execute("mock-csv", json!({ "count": 4, "seed": 42 })).unwrap();
        assert_eq!(mock_c["count"], 4);

        let mock_d = execute("mock-data-generator", json!({ "count": 3, "format": "csv", "seed": 1 })).unwrap();
        assert_eq!(mock_d["count"], 3);
    }
}
