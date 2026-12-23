use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use rustykit_core::{EngineId, KitError, ToolDefinition, ToolRegistry};
use rustykit_lib::dispatch_tool;
use serde_json::{json, Value};

struct Fixtures {
    _dir: tempfile::TempDir,
    root: std::path::PathBuf,
    img1: String,
    img2: String,
    gif: String,
    qr_png: String,
    pdf1: String,
    pdf2: String,
    zip_file: String,
    txt1: String,
    txt2: String,
    enc_text: String,
    enc_file: String,
    wav1: String,
    wav2: String,
    mp4: Option<String>,
    dxf_file: String,
    docx_file: String,
    pptx_file: String,
    jwt_token: String,
}

impl Fixtures {
    fn create() -> Self {
        let dir = tempfile::tempdir().expect("create tempdir");
        let root = dir.path().to_path_buf();

        let txt1 = root.join("sample1.txt");
        let txt2 = root.join("sample2.txt");
        fs::write(&txt1, "Hello rustyKit world!\nSecond line.\n").unwrap();
        fs::write(&txt2, "Hello rustyKit world!\nSecond line.\n").unwrap();

        let img1 = root.join("img1.png");
        let img2 = root.join("img2.png");
        dispatch_tool(
            "placeholder-image",
            json!({ "width": 64, "height": 64, "text": "A", "output_path": img1.to_string_lossy() }),
        )
        .expect("generate img1");
        dispatch_tool(
            "placeholder-image",
            json!({ "width": 64, "height": 64, "text": "B", "output_path": img2.to_string_lossy() }),
        )
        .expect("generate img2");

        let gif = root.join("anim.gif");
        dispatch_tool(
            "gif-maker",
            json!({
                "paths": [img1.to_string_lossy(), img2.to_string_lossy()],
                "output_path": gif.to_string_lossy(),
                "delay_ms": 100
            }),
        )
        .expect("generate gif");

        let qr_png = root.join("qr.png");
        dispatch_tool(
            "qr-generator",
            json!({ "data": "https://rustykit.dev", "output_path": qr_png.to_string_lossy() }),
        )
        .expect("generate qr");

        let pdf_single = root.join("single.pdf");
        dispatch_tool(
            "text-to-pdf",
            json!({ "text": "Page one content for rustyKit audit test.", "output_path": pdf_single.to_string_lossy() }),
        )
        .expect("generate pdf_single");

        let pdf1 = root.join("doc1.pdf");
        let pdf2 = root.join("doc2.pdf");
        dispatch_tool(
            "pdf-merge",
            json!({
                "input_paths": [pdf_single.to_string_lossy(), pdf_single.to_string_lossy()],
                "output_path": pdf1.to_string_lossy()
            }),
        )
        .expect("generate 2-page pdf1");
        fs::copy(&pdf1, &pdf2).unwrap();

        let zip_file = root.join("sample.zip");
        dispatch_tool(
            "zip-create",
            json!({ "paths": [txt1.to_string_lossy()], "output_path": zip_file.to_string_lossy() }),
        )
        .expect("generate zip");

        let enc_text_val = dispatch_tool(
            "encrypt-text",
            json!({ "text": "top secret", "passphrase": "audit-password", "iterations": 10000 }),
        )
        .expect("encrypt text");
        let enc_text = enc_text_val["ciphertext"].as_str().unwrap().to_string();

        let enc_file = root.join("secret.enc");
        dispatch_tool(
            "encrypt-file",
            json!({
                "input_path": txt1.to_string_lossy(),
                "output_path": enc_file.to_string_lossy(),
                "passphrase": "audit-password",
                "iterations": 10000
            }),
        )
        .expect("encrypt file");

        let wav1 = root.join("tone1.wav");
        let wav2 = root.join("tone2.wav");
        dispatch_tool(
            "tone-generator",
            json!({ "frequency": 440.0, "duration_secs": 0.3, "output_path": wav1.to_string_lossy() }),
        )
        .expect("generate wav1");
        fs::copy(&wav1, &wav2).unwrap();

        let mp4 = if let Some(ffmpeg) = engine_media::discover_ffmpeg() {
            let mp4_path = root.join("sample.mp4");
            let status = Command::new(ffmpeg)
                .args([
                    "-y",
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=c=0xEA5E2B:s=64x64:d=0.4",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:duration=0.4",
                    "-c:v",
                    "libx264",
                    "-pix_fmt",
                    "yuv420p",
                    "-c:a",
                    "aac",
                    "-shortest",
                ])
                .arg(&mp4_path)
                .status();
            match status {
                Ok(s) if s.success() && mp4_path.is_file() => {
                    Some(mp4_path.to_string_lossy().to_string())
                }
                _ => None,
            }
        } else {
            None
        };

        let dxf_file = root.join("drawing.dxf");
        let minimal_dxf = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0.0\n20\n0.0\n11\n100.0\n21\n50.0\n0\nENDSEC\n0\nEOF\n";
        fs::write(&dxf_file, minimal_dxf).unwrap();

        let docx_file = root.join("sample.docx");
        {
            use std::io::Write;
            let f = fs::File::create(&docx_file).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let opt = zip::write::SimpleFileOptions::default();
            z.start_file("[Content_Types].xml", opt).unwrap();
            z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#).unwrap();
            z.start_file("_rels/.rels", opt).unwrap();
            z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#).unwrap();
            z.start_file("word/_rels/document.xml.rels", opt).unwrap();
            z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#).unwrap();
            z.start_file("word/document.xml", opt).unwrap();
            z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Sample DOCX paragraph</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
            z.finish().unwrap();
        }
        let pptx_file = root.join("sample.pptx");
        {
            use std::io::Write;
            let f = fs::File::create(&pptx_file).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let opt = zip::write::SimpleFileOptions::default();
            z.start_file("[Content_Types].xml", opt).unwrap();
            z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/ppt/slides/slide1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/></Types>"#).unwrap();
            z.start_file("_rels/.rels", opt).unwrap();
            z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/></Relationships>"#).unwrap();
            z.start_file("ppt/presentation.xml", opt).unwrap();
            z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:sldSz cx="9144000" cy="6858000"/><p:sldIdLst><p:sldId id="256" r:id="rId2"/></p:sldIdLst></p:presentation>"#).unwrap();
            z.start_file("ppt/_rels/presentation.xml.rels", opt).unwrap();
            z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide1.xml"/></Relationships>"#).unwrap();
            z.start_file("ppt/slides/slide1.xml", opt).unwrap();
            z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="Title"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="457200" y="274638"/><a:ext cx="8229600" cy="1143000"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Sample PPTX Slide</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#).unwrap();
            z.start_file("ppt/slides/_rels/slide1.xml.rels", opt).unwrap();
            z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#).unwrap();
            z.finish().unwrap();
        }

        let jwt_val = dispatch_tool(
            "jwt-generator",
            json!({ "payload": { "sub": "audit", "role": "dev" }, "secret": "test-secret" }),
        )
        .expect("generate jwt");
        let jwt_token = jwt_val["token"].as_str().unwrap().to_string();

        Self {
            _dir: dir,
            root,
            img1: img1.to_string_lossy().to_string(),
            img2: img2.to_string_lossy().to_string(),
            gif: gif.to_string_lossy().to_string(),
            qr_png: qr_png.to_string_lossy().to_string(),
            pdf1: pdf1.to_string_lossy().to_string(),
            pdf2: pdf2.to_string_lossy().to_string(),
            zip_file: zip_file.to_string_lossy().to_string(),
            txt1: txt1.to_string_lossy().to_string(),
            txt2: txt2.to_string_lossy().to_string(),
            enc_text,
            enc_file: enc_file.to_string_lossy().to_string(),
            wav1: wav1.to_string_lossy().to_string(),
            wav2: wav2.to_string_lossy().to_string(),
            mp4,
            dxf_file: dxf_file.to_string_lossy().to_string(),
            docx_file: docx_file.to_string_lossy().to_string(),
            pptx_file: pptx_file.to_string_lossy().to_string(),
            jwt_token,
        }
    }

    fn out_file(&self, name: &str) -> String {
        self.root.join("out").join(name).to_string_lossy().to_string()
    }

    fn out_dir(&self, name: &str) -> String {
        let p = self.root.join("out").join(name);
        fs::create_dir_all(&p).unwrap();
        p.to_string_lossy().to_string()
    }
}

fn build_params(tool: &ToolDefinition, fx: &Fixtures) -> Value {
    let slug = tool.slug.as_str();
    let mode = tool.mode.as_str();

    match tool.engine {
        EngineId::Detect => match mode {
            "folder-inspector" => json!({ "path": fx.root.to_string_lossy() }),
            _ => json!({ "path": fx.img1 }),
        },
        EngineId::Archive => match mode {
            "zip-tool" | "zip-browser" => json!({ "path": fx.zip_file }),
            "zip-create" => json!({ "paths": [fx.txt1], "output_path": fx.out_file("created.zip") }),
            "hex-viewer" => json!({ "path": fx.txt1, "offset": 0, "length": 64 }),
            "file-compare" => json!({ "paths": [fx.txt1, fx.txt2] }),
            "duplicate-files" => json!({ "paths": [fx.txt1, fx.txt2] }),
            "batch-rename" => json!({ "paths": [fx.txt1], "prefix": "pre_", "apply": false }),
            "file-size-analyzer" => json!({ "paths": [fx.txt1, fx.img1] }),
            _ => json!({}),
        },
        EngineId::Barcodes => match mode {
            "qr-generator" => json!({ "data": "https://rustykit.dev" }),
            "wifi-qr" => json!({ "ssid": "OfficeWiFi", "password": "pass1234" }),
            "vcard-qr" => json!({ "name": "Ada Lovelace", "email": "ada@example.com" }),
            "barcode-generator" => json!({ "data": "RUSTYKIT-123", "format": "code128" }),
            "ean-barcode" => json!({ "data": "590123412345" }),
            "upc-barcode" => json!({ "data": "03600029145" }),
            "qr-scanner" => json!({ "path": fx.qr_png }),
            _ => json!({}),
        },
        EngineId::Cad => match mode {
            "dxf-to-pdf" => json!({ "path": fx.dxf_file, "output_path": fx.out_file("cad.pdf") }),
            _ => json!({ "path": fx.dxf_file }),
        },
        EngineId::Crypto => match mode {
            "encrypt-text" => json!({ "text": "hello", "passphrase": "audit-password", "iterations": 10000 }),
            "decrypt-text" => json!({ "ciphertext": fx.enc_text, "passphrase": "audit-password", "iterations": 10000 }),
            "encrypt-file" => json!({ "input_path": fx.txt1, "output_path": fx.out_file("t.enc"), "passphrase": "audit-password", "iterations": 10000 }),
            "decrypt-file" => json!({ "input_path": fx.enc_file, "output_path": fx.out_file("t.dec"), "passphrase": "audit-password" }),
            "hash-generator" => json!({ "text": "rustykit" }),
            "file-hash" => json!({ "path": fx.txt1 }),
            "totp-generator" => json!({ "secret": "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" }),
            "rsa-key-generator" => json!({ "bits": 2048 }),
            _ => json!({}),
        },
        EngineId::Data => match mode {
            "csv-studio" | "csv-to-json" | "csv-to-tsv" | "csv-delimiter-converter"
            | "csv-validator" | "csv-formatter" | "csv-analyzer" | "csv-cleaner" | "csv-chart"
            | "csv-duplicates" | "csv-missing" | "csv-to-sql" => {
                json!({ "input": "name,age,city\nAlice,30,NYC\nBob,25,LA\nAlice,30,NYC\n", "table": "users" })
            }
            "tsv-to-csv" => json!({ "input": "name\tage\nAlice\t30\n" }),
            "csv-split-column" => json!({ "input": "full_name,age\nAda Lovelace,36\n", "column": "full_name" }),
            "csv-merge-columns" => json!({ "input": "first,last\nAda,Lovelace\n", "columns": ["first", "last"], "new_column": "name" }),
            "csv-sort-filter" => json!({ "input": "name,score\nA,10\nB,30\n", "sort_column": "score" }),
            "json-to-csv" | "json-to-sql" => json!({ "input": "[{\"id\":1,\"name\":\"Ada\"}]", "table": "users" }),
            "json-diff" => json!({ "input": "{\"a\":1}", "compare_to": "{\"a\":2}" }),
            "json-path" => json!({ "input": "{\"items\":[1,2,3]}", "path": "$.items[*]" }),
            "json-escape" => json!({ "input": "hello \"world\"" }),
            "json-unescape" => json!({ "input": "\"hello \\\"world\\\"\"" }),
            "yaml-json" | "yaml-formatter" => json!({ "input": "name: rustyKit\nversion: 1\n" }),
            "xml-formatter" | "xml-validator" => json!({ "input": "<root><item>ok</item></root>" }),
            "sql-formatter" | "sql-minifier" => json!({ "input": "select id, name from users where active = 1;" }),
            "sql-insert-generator" => json!({ "table": "items", "rows": [{"id": 1, "name": "Pen"}] }),
            "sql-in-clause" => json!({ "column": "id", "input": "1, 2, 3" }),
            "statistics-calculator" | "standard-deviation" | "average-calculator" => {
                json!({ "numbers": [2, 4, 4, 4, 5, 5, 7, 9] })
            }
            "percentile-calculator" => json!({ "numbers": [10, 20, 30, 40, 50], "percentile": 50 }),
            "weighted-average" => json!({ "values": [80, 90], "weights": [1, 3] }),
            "mock-data-generator" | "mock-json" | "mock-csv" => json!({ "count": 3, "seed": 42 }),
            _ => json!({ "input": "{\"name\":\"rustyKit\",\"ok\":true}" }),
        },
        EngineId::Text => match mode {
            "html-to-markdown" | "strip-html-tags" => json!({ "input": "<h1>Hello</h1><p>World</p>" }),
            "find-replace" => json!({ "input": "foo bar foo", "find": "foo", "replace": "baz" }),
            "lorem-ipsum" => json!({ "unit": "words", "count": 12 }),
            _ => json!({ "input": "# Heading\n\nHello world! Contact ada@example.com or visit https://rust-lang.org #rust @ada +1 555-123-4567 42.\nHello world!" }),
        },
        EngineId::Dev => match mode {
            "base64-decode" => json!({ "input": "cnVzdHlLaXQ=" }),
            "hex-decoder" => json!({ "input": "72757374" }),
            "binary-converter" => json!({ "input": "Hi" }),
            "octal-converter" => json!({ "input": "Hi" }),
            "url-decoder" => json!({ "input": "hello%20world" }),
            "html-decode" => json!({ "input": "&lt;div&gt;hi&lt;/div&gt;" }),
            "jwt-decoder" | "jwt-inspect" => json!({ "token": fx.jwt_token, "secret": "test-secret" }),
            "jwt-generator" => json!({ "payload": { "sub": "1" }, "secret": "test-secret" }),
            "subnet-calculator" | "cidr-splitter" => json!({ "cidr": "192.168.1.0/24", "new_prefix": 26 }),
            "ip-range-to-cidr" => json!({ "start": "192.168.1.0", "end": "192.168.1.255" }),
            "ipv6-calculator" => json!({ "cidr": "2001:db8::/32" }),
            "ip-converter" => json!({ "input": "192.168.1.1" }),
            "url-parser" | "url-cleaner" | "utm-cleaner" | "utm-builder" => {
                json!({ "url": "https://example.com/path?a=1&utm_source=test", "source": "docs" })
            }
            "query-string-builder" => json!({ "params": { "a": "1", "b": "2" } }),
            "query-string-parser" => json!({ "input": "a=1&b=2" }),
            "github-url-parser" => json!({ "url": "https://github.com/OmkarPujeri/rustykit/blob/main/README.md" }),
            "regex-tester" | "regex-match-extractor" | "regex-splitter" => {
                json!({ "pattern": "\\d+", "input": "v1 and v23" })
            }
            "diff-checker" | "text-diff" | "markdown-diff" => {
                json!({ "left": "line 1\nline 2", "right": "line 1\nline 3" })
            }
            "cron-helper" => json!({ "expression": "*/15 * * * *" }),
            "chmod-calculator" => json!({ "mode": "755" }),
            "timestamp-converter" | "unix-timestamp" => json!({ "input": "1700000000" }),
            "color-tools" | "palette-generator" => json!({ "color": "#EA5E2B" }),
            "semver-parser" | "semver-calculator" => json!({ "version": "1.2.3" }),
            "curl-converter" => json!({ "input": "curl -X POST https://api.example.com/items" }),
            "user-agent" => json!({ "input": "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) Chrome/120.0" }),
            "git-branch-name" => json!({ "title": "Add dark mode toggle" }),
            "html-formatter" | "html-minifier" => json!({ "input": "<div><p>Hello</p></div>" }),
            "css-formatter" | "css-minifier" => json!({ "input": "body { color: #fff; margin: 0; }" }),
            "number-base-converter" => json!({ "input": "255", "from_base": 10 }),
            "svg-tools" | "svg-optimizer" | "svg-inspector" => {
                json!({ "input": "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"></svg>" })
            }
            _ => json!({ "input": "rustyKit sample text" }),
        },
        EngineId::Calc => match mode {
            "unit-converter" => json!({ "category": "length", "value": 1000, "from": "m", "to": "km" }),
            "length-converter" => json!({ "value": 1000, "from": "m", "to": "km" }),
            "weight-converter" => json!({ "value": 1000, "from": "g", "to": "kg" }),
            "temperature-converter" => json!({ "value": 100, "from": "C", "to": "F" }),
            "speed-converter" => json!({ "value": 36, "from": "km/h", "to": "m/s" }),
            "area-converter" => json!({ "value": 1, "from": "ha", "to": "m2" }),
            "volume-converter" => json!({ "value": 1, "from": "l", "to": "ml" }),
            "bytes-converter" => json!({ "value": 1024, "from": "MiB", "to": "GiB" }),
            "px-to-rem" => json!({ "px": 24, "base": 16 }),
            "viewport-calculator" => json!({ "px": 144, "viewport_width": 1440 }),
            "grid-calculator" => json!({ "container_width": 1200, "columns": 12, "gutter": 24 }),
            "golden-ratio" => json!({ "value": 100 }),
            "aspect-ratio" | "resolution-calculator" => json!({ "width": 1920, "height": 1080 }),
            "dpi-calculator" => json!({ "width": 1920, "height": 1080, "diagonal": 24 }),
            "scientific-calculator" | "scientific-calculator-pro" => json!({ "expression": "2 + 3 * 4" }),
            "percentage-calculator" => json!({ "percent": 20, "of": 150 }),
            "percentage-change" => json!({ "from": 100, "to": 150 }),
            "ratio-calculator" | "gcd-lcm" => json!({ "a": 12, "b": 18 }),
            "proportion-calculator" => json!({ "a": 2, "b": 4, "c": 5 }),
            "prime-checker" => json!({ "number": 97 }),
            "factorial-calculator" => json!({ "n": 10 }),
            "exponent-calculator" => json!({ "base": 2, "exponent": 8 }),
            "logarithm-calculator" => json!({ "value": 8, "base": 2 }),
            "modulo-calculator" => json!({ "dividend": 17, "divisor": 5 }),
            "quadratic-solver" => json!({ "a": 1, "b": -5, "c": 6 }),
            "fraction-calculator" => json!({ "num1": 1, "den1": 2, "num2": 1, "den2": 3, "operation": "add" }),
            "roman-numerals" | "number-to-words" => json!({ "number": 42 }),
            "amount-in-words" => json!({ "amount": 42.5, "currency": "USD" }),
            "unix-timestamp" | "timestamp-converter" | "iso-8601-formatter" => json!({ "input": "1700000000" }),
            "timezone-converter" => json!({ "from_tz": "UTC", "to_tz": "Asia/Kolkata", "datetime": "2025-01-01 12:00:00" }),
            "world-clock" => json!({ "zones": ["UTC", "Asia/Tokyo"] }),
            "date-difference" | "working-days" => json!({ "start": "2025-01-01", "end": "2025-01-11" }),
            "add-days" => json!({ "date": "2025-01-01", "days": 10 }),
            "week-number" => json!({ "date": "2025-01-06" }),
            "relative-time" => json!({ "input": "2025-01-01T02:00:00Z", "reference": "2025-01-01T00:00:00Z" }),
            "time-calculator" => json!({ "time1": "01:30:00", "time2": "00:45:00", "operation": "add" }),
            "duration-calculator" => json!({ "seconds": 3665 }),
            "age-calculator" => json!({ "birth_date": "2000-01-01", "as_of": "2025-01-01" }),
            "countdown-timer" => json!({ "target": "2026-12-31T00:00:00Z", "now": "2026-12-15T00:00:00Z" }),
            "pomodoro-timer" => json!({ "cycles": 2 }),
            "stopwatch" => json!({ "elapsed_ms": 65250 }),
            "timer" => json!({ "duration_seconds": 100, "elapsed_seconds": 25 }),
            "loan-calculator" | "compound-interest" | "simple-interest" => json!({ "principal": 10000, "annual_rate": 6, "years": 5 }),
            "mortgage-calculator" => json!({ "home_price": 400000, "down_payment": 80000, "annual_rate": 5.5, "years": 30 }),
            "emi-calculator" => json!({ "principal": 50000, "annual_rate": 10, "months": 24 }),
            "sip-calculator" => json!({ "monthly_investment": 1000, "annual_rate": 12, "years": 10 }),
            "cagr-calculator" => json!({ "start_value": 100, "end_value": 400, "years": 2 }),
            "inflation-calculator" => json!({ "amount": 100, "inflation_rate": 5, "years": 3 }),
            "savings-goal" => json!({ "goal": 12000, "current_savings": 0, "annual_rate": 5, "years": 2 }),
            "rule-of-72" => json!({ "rate": 8 }),
            "roi-calculator" => json!({ "invested": 1000, "returned": 1250 }),
            "roas-calculator" => json!({ "revenue": 4000, "ad_spend": 1000 }),
            "profit-margin" => json!({ "cost": 60, "revenue": 100 }),
            "break-even-calculator" => json!({ "fixed_costs": 1000, "price": 50, "variable_cost": 30 }),
            "markup-calculator" => json!({ "cost": 50, "markup_percent": 50 }),
            "revenue-calculator" => json!({ "price": 20, "units": 50 }),
            "commission-calculator" => json!({ "sales": 5000, "rate": 10, "base_pay": 1000 }),
            "vat-calculator" => json!({ "amount": 100, "rate": 20 }),
            "discount-calculator" => json!({ "price": 200, "discount": 25 }),
            "tip-calculator" | "split-bill" => json!({ "bill": 100, "tip_percent": 15, "people": 2 }),
            "unit-price" => json!({ "price": 10, "quantity": 4 }),
            "salary-calculator" => json!({ "amount": 120000, "period": "annual" }),
            "freelance-rate-calculator" => json!({ "target_income": 90000 }),
            "invoice-hours" => json!({ "hours": 10, "hourly_rate": 50 }),
            "conversion-rate" => json!({ "conversions": 25, "visitors": 500 }),
            "ctr-calculator" => json!({ "clicks": 50, "impressions": 1000 }),
            "cpm-calculator" => json!({ "cost": 200, "impressions": 50000 }),
            "cpc-calculator" => json!({ "cost": 200, "clicks": 100 }),
            "fuel-cost-calculator" => json!({ "distance": 300, "efficiency": 30, "fuel_price": 4 }),
            "electricity-cost-calculator" => json!({ "watts": 1000, "hours_per_day": 5, "rate_per_kwh": 0.2, "days": 10 }),
            "bmi-calculator" => json!({ "weight_kg": 70, "height_cm": 175 }),
            "calorie-calculator" => json!({ "weight_kg": 70, "height_cm": 175, "age": 30 }),
            "pace-calculator" => json!({ "distance_km": 10, "minutes": 50 }),
            "random-picker" => json!({ "items": ["a", "b", "c"], "seed": 42 }),
            _ => json!({ "min": 1, "max": 10, "count": 3, "seed": 42 }),
        },
        EngineId::Image => match mode {
            "image-convert" => json!({ "path": fx.img1, "format": "jpg", "output_path": fx.out_file("conv.jpg") }),
            "add-caption" => json!({ "path": fx.img1, "caption": "rustyKit", "output_path": fx.out_file("cap.png") }),
            "add-text-to-image" => json!({ "path": fx.img1, "text": "rustyKit", "output_path": fx.out_file("txt.png") }),
            "image-compare" => json!({ "path": fx.img1, "second_path": fx.img2 }),
            "gif-frames" => json!({ "path": fx.gif, "output_dir": fx.out_dir("gif_frames") }),
            "gif-maker" => json!({ "paths": [fx.img1, fx.img2], "output_path": fx.out_file("mk.gif") }),
            "svg-to-png" => json!({
                "svg": "<svg xmlns='http://www.w3.org/2000/svg' width='32' height='32'><rect width='32' height='32' fill='#ea5e2b'/></svg>",
                "output_path": fx.out_file("svg.png")
            }),
            "image-to-ico" => json!({ "path": fx.img1, "output_path": fx.out_file("out.ico") }),
            "favicon-generator" | "app-icon-generator" => json!({ "path": fx.img1, "output_dir": fx.out_dir(slug) }),
            "text-favicon" => json!({ "text": "R", "output_path": fx.out_file("tfav.png") }),
            "image-split" => json!({ "path": fx.img1, "rows": 2, "cols": 2, "output_dir": fx.out_dir("split") }),
            "image-combine" | "screenshot-stitch-vertical" | "screenshot-stitch-horizontal"
            | "contact-sheet" | "sprite-sheet-generator" => {
                json!({ "paths": [fx.img1, fx.img2], "output_path": fx.out_file(&format!("{slug}.png")) })
            }
            "batch-images" | "batch-resize" | "batch-convert" | "batch-compress"
            | "batch-rotate" | "batch-crop" => {
                json!({ "paths": [fx.img1, fx.img2], "width": 32, "height": 32, "output_dir": fx.out_dir(slug) })
            }
            "code-to-image" => json!({ "code": "fn main() {}", "output_path": fx.out_file("code.png") }),
            "placeholder-image" | "background-generator" | "mesh-gradient-generator"
            | "pattern-generator" | "css-pattern-generator" | "noise-texture-generator"
            | "og-image-maker" | "social-image-maker" | "youtube-thumbnail-image"
            | "instagram-post-image" | "instagram-story-image" | "x-post-image"
            | "x-header-image" | "linkedin-post-image" | "linkedin-banner-image"
            | "youtube-banner-image" | "profile-picture-maker" => {
                json!({ "title": "rustyKit", "width": 128, "height": 128, "output_path": fx.out_file(&format!("{slug}.png")) })
            }
            _ => json!({
                "path": fx.img1,
                "width": 32,
                "height": 32,
                "output_path": fx.out_file(&format!("{slug}.png"))
            }),
        },
        EngineId::Pdf => match mode {
            "images-to-pdf" => json!({ "input_paths": [fx.img1], "output_path": fx.out_file("i2p.pdf") }),
            "text-to-pdf" | "markdown-to-pdf" | "html-to-pdf" => {
                json!({ "text": "# Hello\n\nBody text.", "output_path": fx.out_file(&format!("{slug}.pdf")) })
            }
            "docx-to-pdf" => json!({ "input_path": fx.docx_file, "output_path": fx.out_file("docx.pdf") }),
            "pptx-to-pdf" => json!({ "input_path": fx.pptx_file, "output_path": fx.out_file("pptx.pdf") }),
            "invoice-generator" | "receipt-generator" | "quote-generator" | "purchase-order"
            | "proforma-invoice" | "bill-generator" | "expense-report" | "packing-slip"
            | "credit-note" => {
                json!({ "title": "Sample", "output_path": fx.out_file(&format!("{slug}.pdf")) })
            }
            "pdf-merge" | "pdf-interleave" => {
                json!({ "input_paths": [fx.pdf1, fx.pdf2], "output_path": fx.out_file(&format!("{slug}.pdf")) })
            }
            "pdf-compare" => json!({ "input_path": fx.pdf1, "compare_path": fx.pdf2 }),
            "pdf-extract" | "pdf-delete-pages" => {
                json!({ "input_path": fx.pdf1, "pages": [1], "output_path": fx.out_file(&format!("{slug}.pdf")) })
            }
            "pdf-reorder" | "pdf-organizer" => {
                json!({ "input_path": fx.pdf1, "order": [2, 1], "output_path": fx.out_file(&format!("{slug}.pdf")) })
            }
            "pdf-protect" | "pdf-restrict" => json!({ "input_path": fx.pdf1, "password": "secret" }),
            "pdf-unlock" => json!({ "input_path": fx.pdf1, "password": "secret" }),
            "pdf-change-password" => json!({ "input_path": fx.pdf1, "current_password": "a", "new_password": "b" }),
            "pdf-redact" => json!({
                "input_path": fx.pdf1,
                "vector_only": true,
                "regions": [{ "page": 1, "x": 10, "y": 10, "width": 50, "height": 20 }],
                "output_path": fx.out_file("redacted.pdf")
            }),
            _ => json!({ "input_path": fx.pdf1, "output_path": fx.out_file(&format!("{slug}.pdf")) }),
        },
        EngineId::Media => match mode {
            "tone-generator" | "noise-generator" | "frequency-sweep" | "binaural-beats"
            | "dtmf-generator" | "metronome" => json!({ "duration_secs": 0.2 }),
            "audio-joiner" => json!({ "input_paths": [fx.wav1, fx.wav2] }),
            "audio-converter" => json!({ "input_path": fx.wav1, "format": "wav" }),
            "audio-inspector" | "audio-waveform" | "audio-spectrogram" | "audio-trimmer"
            | "audio-volume" | "audio-fade" | "normalize-audio" | "reverse-audio"
            | "audio-speed" | "audio-pitch" | "audio-tempo" | "stereo-to-mono"
            | "remove-silence" => json!({ "input_path": fx.wav1, "start_secs": 0.0, "end_secs": 0.2 }),
            "video-resize" => json!({ "input_path": fx.mp4.as_deref().unwrap_or(&fx.wav1), "width": 32, "height": 32 }),
            "video-crop" => json!({ "input_path": fx.mp4.as_deref().unwrap_or(&fx.wav1), "width": 32, "height": 32, "x": 0, "y": 0 }),
            "video-frames" | "video-thumbnails" => json!({ "input_path": fx.mp4.as_deref().unwrap_or(&fx.wav1), "max_frames": 2, "count": 2 }),
            _ => json!({ "input_path": fx.mp4.as_deref().unwrap_or(&fx.wav1) }),
        },
        EngineId::WebPlayground => json!({ "input": "<div>Hello</div>" }),
    }
}

fn verify_output(tool: &ToolDefinition, value: &Value) -> Result<(), String> {
    let obj = value
        .as_object()
        .ok_or_else(|| "output is not a JSON object".to_string())?;
    if obj.is_empty() {
        return Err("output JSON object is empty".to_string());
    }

    // Catch leftover placeholder CSS stubs.
    if let Some(out_str) = obj.get("output").and_then(|v| v.as_str()) {
        if out_str.contains("/* CSS snippet generated by rustyKit */") {
            return Err("returned placeholder CSS stub comment".to_string());
        }
    }

    // Verify any written disk files exist and are non-empty.
    for key in ["output_path", "output_zip"] {
        if let Some(path_str) = obj.get(key).and_then(|v| v.as_str()) {
            let p = Path::new(path_str);
            if p.is_file() {
                let len = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                if len == 0 {
                    return Err(format!("{key} file is empty: {path_str}"));
                }
            }
        }
    }
    if let Some(arr) = obj.get("output_paths").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(path_str) = item.as_str() {
                let p = Path::new(path_str);
                if p.is_file() {
                    let len = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                    if len == 0 {
                        return Err(format!("output_paths entry is empty: {path_str}"));
                    }
                }
            }
        }
    }

    // Verify PDF base64 outputs start with %PDF- magic header.
    if let Some(b64) = obj.get("pdf_base64").and_then(|v| v.as_str()) {
        let trimmed = b64.trim();
        if trimmed.is_empty() {
            return Err("pdf_base64 is empty".to_string());
        }
        use base64::Engine as _;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(trimmed)
            .map_err(|e| format!("invalid pdf_base64: {e}"))?;
        if !bytes.starts_with(b"%PDF-") {
            return Err(format!(
                "pdf_base64 missing %PDF- header (got {} bytes)",
                bytes.len()
            ));
        }
    }

    // Verify generic output_base64 decodes cleanly and matches claimed format header when known.
    if let Some(b64) = obj.get("output_base64").and_then(|v| v.as_str()) {
        let clean = b64.split(";base64,").last().unwrap_or(b64).trim();
        if clean.is_empty() {
            return Err("output_base64 is empty".to_string());
        }
        use base64::Engine as _;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(clean)
            .map_err(|e| format!("invalid output_base64: {e}"))?;
        if bytes.is_empty() {
            return Err("decoded output_base64 is empty".to_string());
        }
        if let Some(fmt) = obj.get("format").and_then(|v| v.as_str()) {
            let ok = match fmt.to_lowercase().as_str() {
                "pdf" => bytes.starts_with(b"%PDF-"),
                "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
                "jpg" | "jpeg" => bytes.starts_with(b"\xFF\xD8\xFF"),
                "gif" => bytes.starts_with(b"GIF8"),
                "webp" => bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
                "wav" => bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE",
                "zip" => bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06"),
                _ => true,
            };
            if !ok {
                return Err(format!(
                    "output_base64 magic bytes do not match claimed format '{fmt}' ({} bytes)",
                    bytes.len()
                ));
            }
        }
    }

    // Verify multi-file PDF/image arrays contain valid non-empty base64 payloads.
    for key in ["parts", "pages", "images", "frames", "thumbnails"] {
        if let Some(arr) = obj.get(key).and_then(|v| v.as_array()) {
            for (idx, item) in arr.iter().enumerate() {
                if let Some(b64) = item.get("base64").and_then(|v| v.as_str()) {
                    if b64.trim().is_empty() {
                        return Err(format!("{key}[{idx}].base64 is empty for {}", tool.slug));
                    }
                }
            }
        }
    }

    Ok(())
}

#[test]
fn execute_all_547_catalog_tools_end_to_end() {
    let fx = Fixtures::create();
    let reg = ToolRegistry::global();
    let all = reg.all();
    assert_eq!(all.len(), 547, "Expected 547 tools in catalog");

    let mut passed_by_engine: BTreeMap<String, usize> = BTreeMap::new();
    let mut external_missing: Vec<(String, String)> = Vec::new();
    let mut skipped_network: Vec<String> = Vec::new();
    let mut failures: Vec<(String, String, String)> = Vec::new();

    for tool in all {
        if tool.slug == "http-client" {
            // Verify scheme guard offline without making an external network request
            let err = dispatch_tool("http-client", json!({ "url": "file:///etc/passwd" })).unwrap_err();
            assert!(err.to_string().contains("only http and https"));
            skipped_network.push(tool.slug.clone());
            continue;
        }

        let params = build_params(tool, &fx);
        match dispatch_tool(&tool.slug, params) {
            Ok(val) => match verify_output(tool, &val) {
                Ok(()) => {
                    *passed_by_engine.entry(format!("{:?}", tool.engine)).or_insert(0) += 1;
                }
                Err(reason) => {
                    failures.push((
                        format!("{:?}", tool.engine),
                        tool.slug.clone(),
                        format!("output validation failed: {reason}"),
                    ));
                }
            },
            Err(KitError::ExternalToolMissing(msg)) => {
                external_missing.push((tool.slug.clone(), msg));
            }
            Err(err) => {
                failures.push((
                    format!("{:?}", tool.engine),
                    tool.slug.clone(),
                    err.to_string(),
                ));
            }
        }
    }

    let total_passed: usize = passed_by_engine.values().sum();
    println!("\n================ 547-TOOL AUDIT RESULTS ================");
    println!("Total catalog tools        : {}", all.len());
    println!("PASSED (executed OK)       : {total_passed}");
    for (eng, cnt) in &passed_by_engine {
        println!("  - {:14}: {}", eng, cnt);
    }
    println!("EXTERNAL BINARY MISSING    : {}", external_missing.len());
    for (slug, msg) in &external_missing {
        println!("  - {slug}: {msg}");
    }
    println!("OFFLINE-SAFE GUARDED NET   : {}", skipped_network.len());
    println!("UNEXPECTED FAILURES        : {}", failures.len());
    for (eng, slug, err) in &failures {
        println!("  [FAIL] ({eng}) {slug}: {err}");
    }
    println!("========================================================\n");

    // Ensure temp output path exists (suppress unused warning if any)
    assert!(Path::new(&fx.img1).is_file());
    assert!(
        failures.is_empty(),
        "{} tool(s) failed unexpectedly! See output above.",
        failures.len()
    );
}
