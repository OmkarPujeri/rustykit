use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;

use image::DynamicImage;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use rustykit_core::{KitError, KitResult};
use zip::ZipArchive;

use crate::builder::{to_pdf_winansi_bytes, wrap_text, StdFont, A4_HEIGHT, A4_WIDTH};

const MAX_XML_BYTES: u64 = 16 * 1024 * 1024;
const MAX_IMAGE_BYTES: u64 = 12 * 1024 * 1024;
const MAX_EMBEDDED_IMAGES: usize = 32;
const SLIDE_W: f32 = 792.0;
const SLIDE_H: f32 = 445.5;

#[derive(Debug, Clone)]
enum OfficeBlock {
    Heading {
        level: u8,
        text: String,
    },
    Paragraph {
        text: String,
        bold: bool,
        italic: bool,
        bullet: bool,
    },
    Table(Vec<Vec<String>>),
    Image {
        jpeg: Vec<u8>,
        width: u32,
        height: u32,
    },
    PageBreak,
}

fn decode_xml_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let entity = &after[..semi];
            let replaced = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = replaced {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn read_zip_string(archive: &mut ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let entry = archive.by_name(name).ok()?;
    let mut s = String::new();
    entry.take(MAX_XML_BYTES).read_to_string(&mut s).ok()?;
    Some(s)
}

fn read_zip_bytes(archive: &mut ZipArchive<std::fs::File>, name: &str) -> Option<Vec<u8>> {
    let entry = archive.by_name(name).ok()?;
    let mut buf = Vec::new();
    entry.take(MAX_IMAGE_BYTES).read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn extract_attr(tag_chunk: &str, attr_name: &str) -> Option<String> {
    let needle = format!("{attr_name}=\"");
    if let Some(pos) = tag_chunk.find(&needle) {
        let rest = &tag_chunk[pos + needle.len()..];
        let end = rest.find('"')?;
        return Some(decode_xml_entities(&rest[..end]));
    }
    let needle_sq = format!("{attr_name}='");
    if let Some(pos) = tag_chunk.find(&needle_sq) {
        let rest = &tag_chunk[pos + needle_sq.len()..];
        let end = rest.find('\'')?;
        return Some(decode_xml_entities(&rest[..end]));
    }
    None
}

fn normalize_zip_rel(base_dir: &str, target: &str) -> String {
    if let Some(stripped) = target.strip_prefix('/') {
        return stripped.to_string();
    }
    let mut parts: Vec<&str> = base_dir
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    for seg in target.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn parse_rels_xml(xml: &str, base_dir: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut cursor = xml;
    while let Some(pos) = cursor.find("<Relationship ") {
        let after = &cursor[pos..];
        let Some(gt) = after.find('>') else {
            break;
        };
        let tag = &after[..gt + 1];
        if let (Some(id), Some(target)) = (extract_attr(tag, "Id"), extract_attr(tag, "Target")) {
            let mode = extract_attr(tag, "TargetMode").unwrap_or_default();
            if !mode.eq_ignore_ascii_case("External") {
                map.insert(id, normalize_zip_rel(base_dir, &target));
            }
        }
        cursor = &after[gt + 1..];
    }
    map
}

fn extract_tag_runs(xml: &str, open_tag: &str, close_tag: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = xml;
    while let Some(start) = cursor.find(open_tag) {
        let after_open = &cursor[start + open_tag.len()..];
        // Ensure exact tag name boundary (e.g. `<w:t` shouldn't match `<w:tbl`)
        if let Some(first) = after_open.as_bytes().first() {
            if !matches!(first, b'>' | b' ' | b'\t' | b'\r' | b'\n' | b'/') {
                cursor = after_open;
                continue;
            }
        }
        let Some(gt) = after_open.find('>') else {
            break;
        };
        if gt > 0 && after_open.as_bytes()[gt - 1] == b'/' {
            cursor = &after_open[gt + 1..];
            continue;
        }
        let body_start = &after_open[gt + 1..];
        let Some(end) = body_start.find(close_tag) else {
            break;
        };
        let raw = &body_start[..end];
        if !raw.is_empty() {
            out.push(decode_xml_entities(raw));
        }
        cursor = &body_start[end + close_tag.len()..];
    }
    out
}

fn find_next_element<'a>(xml: &'a str, open_tag: &str, close_tag: &str) -> Option<(usize, usize, &'a str)> {
    let mut search_from = 0usize;
    while let Some(rel) = xml[search_from..].find(open_tag) {
        let start = search_from + rel;
        let after = &xml[start + open_tag.len()..];
        if let Some(first) = after.as_bytes().first() {
            if !matches!(first, b'>' | b' ' | b'\t' | b'\r' | b'\n' | b'/') {
                search_from = start + open_tag.len();
                continue;
            }
        }
        let gt_rel = after.find('>')?;
        if gt_rel > 0 && after.as_bytes()[gt_rel - 1] == b'/' {
            let end = start + open_tag.len() + gt_rel + 1;
            return Some((start, end, &xml[start..end]));
        }
        // Track nesting depth for nested tables/elements
        let mut depth = 1usize;
        let mut scan = start + open_tag.len() + gt_rel + 1;
        while depth > 0 {
            let next_open = xml[scan..].find(open_tag).and_then(|o| {
                let abs = scan + o;
                let ch = xml[abs + open_tag.len()..].as_bytes().first().copied();
                if matches!(ch, Some(b'>' | b' ' | b'\t' | b'\r' | b'\n' | b'/')) {
                    Some(abs)
                } else {
                    None
                }
            });
            let next_close = xml[scan..].find(close_tag).map(|c| scan + c);
            match (next_open, next_close) {
                (Some(o), Some(c)) if o < c => {
                    let after_o = &xml[o + open_tag.len()..];
                    if let Some(g) = after_o.find('>') {
                        let self_closing = g > 0 && after_o.as_bytes()[g - 1] == b'/';
                        if !self_closing {
                            depth += 1;
                        }
                        scan = o + open_tag.len() + g + 1;
                    } else {
                        return None;
                    }
                }
                (_, Some(c)) => {
                    depth -= 1;
                    let end = c + close_tag.len();
                    if depth == 0 {
                        return Some((start, end, &xml[start..end]));
                    }
                    scan = end;
                }
                _ => return None,
            }
        }
    }
    None
}

fn extract_embed_ids(xml: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let mut cursor = xml;
    while let Some(pos) = cursor.find("r:embed=\"") {
        let rest = &cursor[pos + 9..];
        if let Some(end) = rest.find('"') {
            ids.push(rest[..end].to_string());
            cursor = &rest[end + 1..];
        } else {
            break;
        }
    }
    cursor = xml;
    while let Some(pos) = cursor.find("r:id=\"") {
        let before = &xml[..xml.len() - cursor.len() + pos];
        if before.ends_with("imagedata ") || before.contains("<v:imagedata") {
            let rest = &cursor[pos + 6..];
            if let Some(end) = rest.find('"') {
                ids.push(rest[..end].to_string());
                cursor = &rest[end + 1..];
                continue;
            }
        }
        cursor = &cursor[pos + 6..];
    }
    ids
}

fn decode_to_jpeg(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let img: DynamicImage = image::load_from_memory(bytes).ok()?;
    let (mut w, mut h) = (img.width(), img.height());
    if w == 0 || h == 0 {
        return None;
    }
    // Downscale huge images cleanly so embedded PDFs stay fast & compact
    let max_dim = 1400u32;
    let img = if w > max_dim || h > max_dim {
        let resized = img.resize(max_dim, max_dim, image::imageops::FilterType::Triangle);
        w = resized.width();
        h = resized.height();
        resized
    } else {
        img
    };
    let rgb = img.to_rgb8();
    let mut out = Cursor::new(Vec::new());
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82);
    encoder.encode_image(&rgb).ok()?;
    Some((out.into_inner(), w, h))
}

fn parse_docx_style_heading(para_xml: &str) -> Option<u8> {
    let pstyle_pos = para_xml.find("<w:pStyle")?;
    let after = &para_xml[pstyle_pos..];
    let gt = after.find('>')?;
    let val = extract_attr(&after[..gt + 1], "w:val")?;
    let lower = val.to_ascii_lowercase();
    if lower == "title" {
        Some(1)
    } else if lower == "subtitle" || lower.contains("heading1") || lower == "1" {
        Some(2)
    } else if lower.contains("heading2") || lower == "2" {
        Some(3)
    } else if lower.contains("heading") || lower == "3" {
        Some(4)
    } else {
        None
    }
}

fn run_flag_on(xml: &str, tag: &str) -> bool {
    let open = format!("<{tag}");
    let mut cursor = xml;
    while let Some(pos) = cursor.find(&open) {
        let after = &cursor[pos + open.len()..];
        if let Some(first) = after.as_bytes().first() {
            if !matches!(first, b'>' | b' ' | b'/') {
                cursor = after;
                continue;
            }
        }
        let Some(gt) = after.find('>') else {
            break;
        };
        let attrs = &after[..gt];
        if let Some(val) = extract_attr(attrs, "w:val") {
            let l = val.to_ascii_lowercase();
            if l == "0" || l == "false" || l == "none" {
                return false;
            }
        }
        return true;
    }
    false
}

fn parse_docx_table(tbl_xml: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut cursor = tbl_xml;
    while let Some((s, e, tr_xml)) = find_next_element(cursor, "<w:tr", "</w:tr>") {
        let mut cells = Vec::new();
        let mut cell_cursor = tr_xml;
        while let Some((cs, ce, tc_xml)) = find_next_element(cell_cursor, "<w:tc", "</w:tc>") {
            let mut para_texts = Vec::new();
            let mut p_cursor = tc_xml;
            while let Some((ps, pe, p_xml)) = find_next_element(p_cursor, "<w:p", "</w:p>") {
                let txt = extract_tag_runs(p_xml, "<w:t", "</w:t>").join("");
                let trimmed = txt.trim();
                if !trimmed.is_empty() {
                    para_texts.push(trimmed.to_string());
                }
                p_cursor = &p_cursor[pe..];
                if pe <= ps {
                    break;
                }
            }
            cells.push(para_texts.join(" "));
            cell_cursor = &cell_cursor[ce..];
            if ce <= cs {
                break;
            }
        }
        if !cells.is_empty() {
            rows.push(cells);
        }
        cursor = &cursor[e..];
        if e <= s {
            break;
        }
    }
    rows
}

fn parse_docx_blocks(
    archive: &mut ZipArchive<std::fs::File>,
) -> KitResult<Vec<OfficeBlock>> {
    let doc_xml = read_zip_string(archive, "word/document.xml").ok_or_else(|| {
        KitError::UnsupportedFormat("Missing word/document.xml in DOCX container".to_string())
    })?;
    let rels = read_zip_string(archive, "word/_rels/document.xml.rels")
        .map(|x| parse_rels_xml(&x, "word"))
        .unwrap_or_default();

    let body = find_next_element(&doc_xml, "<w:body", "</w:body>")
        .map(|(_, _, b)| b)
        .unwrap_or(&doc_xml);

    let mut blocks = Vec::new();
    let mut embedded_count = 0usize;
    let mut pos = 0usize;

    while pos < body.len() {
        let slice = &body[pos..];
        let next_p = find_next_element(slice, "<w:p", "</w:p>");
        let next_t = find_next_element(slice, "<w:tbl", "</w:tbl>");

        match (next_p, next_t) {
            (Some((ps, pe, p_xml)), Some((ts, _, _))) if ps < ts => {
                process_docx_paragraph(
                    archive,
                    &rels,
                    p_xml,
                    &mut blocks,
                    &mut embedded_count,
                );
                pos += pe.max(ps + 1);
            }
            (_, Some((ts, te, tbl_xml))) => {
                let rows = parse_docx_table(tbl_xml);
                if !rows.is_empty() {
                    blocks.push(OfficeBlock::Table(rows));
                }
                pos += te.max(ts + 1);
            }
            (Some((ps, pe, p_xml)), None) => {
                process_docx_paragraph(
                    archive,
                    &rels,
                    p_xml,
                    &mut blocks,
                    &mut embedded_count,
                );
                pos += pe.max(ps + 1);
            }
            (None, None) => break,
        }
    }

    Ok(blocks)
}

fn process_docx_paragraph(
    archive: &mut ZipArchive<std::fs::File>,
    rels: &HashMap<String, String>,
    p_xml: &str,
    blocks: &mut Vec<OfficeBlock>,
    embedded_count: &mut usize,
) {
    if p_xml.contains("w:type=\"page\"") {
        blocks.push(OfficeBlock::PageBreak);
    }

    let heading_level = parse_docx_style_heading(p_xml);
    let bullet = p_xml.contains("<w:numPr");
    let bold = run_flag_on(p_xml, "w:b");
    let italic = run_flag_on(p_xml, "w:i");

    let text = extract_tag_runs(p_xml, "<w:t", "</w:t>").join("");
    let trimmed = text.trim();
    if !trimmed.is_empty() {
        if let Some(level) = heading_level {
            blocks.push(OfficeBlock::Heading {
                level,
                text: trimmed.to_string(),
            });
        } else {
            blocks.push(OfficeBlock::Paragraph {
                text: trimmed.to_string(),
                bold,
                italic,
                bullet,
            });
        }
    }

    if *embedded_count < MAX_EMBEDDED_IMAGES {
        for rid in extract_embed_ids(p_xml) {
            if *embedded_count >= MAX_EMBEDDED_IMAGES {
                break;
            }
            if let Some(target) = rels.get(&rid) {
                if let Some(raw_bytes) = read_zip_bytes(archive, target) {
                    if let Some((jpeg, width, height)) = decode_to_jpeg(&raw_bytes) {
                        *embedded_count += 1;
                        blocks.push(OfficeBlock::Image {
                            jpeg,
                            width,
                            height,
                        });
                    }
                }
            }
        }
    }
}

fn parse_pptx_table(tbl_xml: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut cursor = tbl_xml;
    while let Some((s, e, tr_xml)) = find_next_element(cursor, "<a:tr", "</a:tr>") {
        let mut cells = Vec::new();
        let mut c_cursor = tr_xml;
        while let Some((cs, ce, tc_xml)) = find_next_element(c_cursor, "<a:tc", "</a:tc>") {
            let txt = extract_tag_runs(tc_xml, "<a:t", "</a:t>").join(" ");
            cells.push(txt.trim().to_string());
            c_cursor = &c_cursor[ce..];
            if ce <= cs {
                break;
            }
        }
        if !cells.is_empty() {
            rows.push(cells);
        }
        cursor = &cursor[e..];
        if e <= s {
            break;
        }
    }
    rows
}

fn parse_pptx_slides(
    archive: &mut ZipArchive<std::fs::File>,
) -> Vec<(usize, Vec<OfficeBlock>)> {
    let mut slide_entries: Vec<(usize, String)> = Vec::new();
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            let name = entry.name().to_string();
            if let Some(rest) = name.strip_prefix("ppt/slides/slide") {
                if let Some(num_str) = rest.strip_suffix(".xml") {
                    if let Ok(num) = num_str.parse::<usize>() {
                        slide_entries.push((num, name));
                    }
                }
            }
        }
    }
    slide_entries.sort_by_key(|(n, _)| *n);

    let mut slides = Vec::new();
    let mut embedded_count = 0usize;
    for (num, path) in slide_entries {
        let Some(xml) = read_zip_string(archive, &path) else {
            continue;
        };
        let rels_path = format!("ppt/slides/_rels/slide{num}.xml.rels");
        let rels = read_zip_string(archive, &rels_path)
            .map(|r| parse_rels_xml(&r, "ppt/slides"))
            .unwrap_or_default();

        let mut blocks = Vec::new();
        let mut first_text_seen = false;

        // Walk `<a:p>` and `<a:tbl>` in document order so table cell paragraphs are NOT duplicated as bullets.
        let mut pos = 0usize;
        while pos < xml.len() {
            let slice = &xml[pos..];
            let next_p = find_next_element(slice, "<a:p", "</a:p>");
            let next_t = find_next_element(slice, "<a:tbl", "</a:tbl>");

            match (next_p, next_t) {
                (Some((ps, pe, p_xml)), Some((ts, _, _))) if ps < ts => {
                    let line = extract_tag_runs(p_xml, "<a:t", "</a:t>").join("");
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        if !first_text_seen {
                            first_text_seen = true;
                            blocks.push(OfficeBlock::Heading {
                                level: 1,
                                text: trimmed.to_string(),
                            });
                        } else {
                            blocks.push(OfficeBlock::Paragraph {
                                text: trimmed.to_string(),
                                bold: p_xml.contains("b=\"1\""),
                                italic: p_xml.contains("i=\"1\""),
                                bullet: true,
                            });
                        }
                    }
                    pos += pe.max(ps + 1);
                }
                (_, Some((ts, te, tbl_xml))) => {
                    let rows = parse_pptx_table(tbl_xml);
                    if !rows.is_empty() {
                        blocks.push(OfficeBlock::Table(rows));
                    }
                    pos += te.max(ts + 1);
                }
                (Some((ps, pe, p_xml)), None) => {
                    let line = extract_tag_runs(p_xml, "<a:t", "</a:t>").join("");
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        if !first_text_seen {
                            first_text_seen = true;
                            blocks.push(OfficeBlock::Heading {
                                level: 1,
                                text: trimmed.to_string(),
                            });
                        } else {
                            blocks.push(OfficeBlock::Paragraph {
                                text: trimmed.to_string(),
                                bold: p_xml.contains("b=\"1\""),
                                italic: p_xml.contains("i=\"1\""),
                                bullet: true,
                            });
                        }
                    }
                    pos += pe.max(ps + 1);
                }
                (None, None) => break,
            }
        }

        // Embedded slide images
        if embedded_count < MAX_EMBEDDED_IMAGES {
            for rid in extract_embed_ids(&xml) {
                if embedded_count >= MAX_EMBEDDED_IMAGES {
                    break;
                }
                if let Some(target) = rels.get(&rid) {
                    if let Some(raw_bytes) = read_zip_bytes(archive, target) {
                        if let Some((jpeg, width, height)) = decode_to_jpeg(&raw_bytes) {
                            embedded_count += 1;
                            blocks.push(OfficeBlock::Image {
                                jpeg,
                                width,
                                height,
                            });
                        }
                    }
                }
            }
        }

        slides.push((num, blocks));
    }

    slides
}

fn font_res(font: StdFont) -> &'static [u8] {
    match font {
        StdFont::Regular => b"F1",
        StdFont::Bold => b"F2",
        StdFont::Italic => b"F3",
        StdFont::Mono => b"F4",
    }
}

fn push_text_op(ops: &mut Vec<Operation>, font: StdFont, size: f32, x: f32, y: f32, text: &str, rgb: [f32; 3]) {
    ops.push(Operation::new("rg", vec![rgb[0].into(), rgb[1].into(), rgb[2].into()]));
    ops.push(Operation::new("BT", vec![]));
    ops.push(Operation::new("Tf", vec![Object::Name(font_res(font).to_vec()), size.into()]));
    ops.push(Operation::new("Td", vec![x.into(), y.into()]));
    ops.push(Operation::new(
        "Tj",
        vec![Object::String(
            to_pdf_winansi_bytes(text),
            lopdf::StringFormat::Literal,
        )],
    ));
    ops.push(Operation::new("ET", vec![]));
}

fn push_rect_fill(ops: &mut Vec<Operation>, x: f32, y: f32, w: f32, h: f32, rgb: [f32; 3]) {
    ops.push(Operation::new("rg", vec![rgb[0].into(), rgb[1].into(), rgb[2].into()]));
    ops.push(Operation::new("re", vec![x.into(), y.into(), w.into(), h.into()]));
    ops.push(Operation::new("f", vec![]));
}

fn push_rect_stroke(ops: &mut Vec<Operation>, x: f32, y: f32, w: f32, h: f32, lw: f32, rgb: [f32; 3]) {
    ops.push(Operation::new("RG", vec![rgb[0].into(), rgb[1].into(), rgb[2].into()]));
    ops.push(Operation::new("w", vec![lw.into()]));
    ops.push(Operation::new("re", vec![x.into(), y.into(), w.into(), h.into()]));
    ops.push(Operation::new("S", vec![]));
}

fn register_base_fonts(doc: &mut Document) -> lopdf::Dictionary {
    let f1 = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" });
    let f2 = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica-Bold", "Encoding" => "WinAnsiEncoding" });
    let f3 = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica-Oblique", "Encoding" => "WinAnsiEncoding" });
    let f4 = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier", "Encoding" => "WinAnsiEncoding" });
    dictionary! {
        "F1" => f1,
        "F2" => f2,
        "F3" => f3,
        "F4" => f4,
    }
}

fn add_jpeg_xobject(doc: &mut Document, jpeg: Vec<u8>, width: u32, height: u32) -> ObjectId {
    let dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => width as i64,
        "Height" => height as i64,
        "ColorSpace" => "DeviceRGB",
        "BitsPerComponent" => 8,
        "Filter" => "DCTDecode",
    };
    doc.add_object(Stream::new(dict, jpeg))
}

fn finish_pdf_doc(
    mut doc: Document,
    pages_data: Vec<(Vec<Operation>, Vec<(String, ObjectId)>)>,
    page_w: f32,
    page_h: f32,
    title: Option<&str>,
) -> KitResult<Vec<u8>> {
    let fonts = register_base_fonts(&mut doc);
    let pages_id = doc.new_object_id();
    let mut kids = Vec::with_capacity(pages_data.len());

    for (ops, xobjs) in pages_data {
        let content_bytes = Content { operations: ops }.encode().unwrap_or_default();
        let content_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));
        let mut resources = dictionary! { "Font" => fonts.clone() };
        if !xobjs.is_empty() {
            let mut xobj_dict = lopdf::Dictionary::new();
            for (name, id) in xobjs {
                xobj_dict.set(name, id);
            }
            resources.set("XObject", xobj_dict);
        }
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
            "Resources" => resources,
            "Contents" => content_id,
        });
        kids.push(page_id.into());
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Count" => kids.len() as i64,
            "Kids" => kids,
        }),
    );

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    if let Some(t) = title.filter(|s| !s.trim().is_empty()) {
        let info_id = doc.add_object(dictionary! {
            "Title" => Object::String(t.as_bytes().to_vec(), lopdf::StringFormat::Literal),
            "Producer" => "rustyKit Native Office PDF Renderer",
        });
        doc.trailer.set("Info", info_id);
    }

    crate::ops::save_doc(&mut doc)
}

fn render_blocks_to_pages(
    doc: &mut Document,
    blocks: Vec<OfficeBlock>,
    page_w: f32,
    page_h: f32,
    margin: f32,
    doc_title: Option<&str>,
    slide_badge: Option<&str>,
) -> Vec<(Vec<Operation>, Vec<(String, ObjectId)>)> {
    let content_w = page_w - margin * 2.0;
    let mut pages: Vec<(Vec<Operation>, Vec<(String, ObjectId)>)> = Vec::new();
    let mut ops: Vec<Operation> = Vec::new();
    let mut xobjs: Vec<(String, ObjectId)> = Vec::new();
    let mut img_idx = 0usize;
    let mut y = page_h - margin;

    let start_slide_chrome = |ops: &mut Vec<Operation>, badge: &str| {
        push_rect_fill(ops, 0.0, page_h - 6.0, page_w, 6.0, [0.91, 0.36, 0.16]);
        push_text_op(ops, StdFont::Bold, 9.0, page_w - margin - 48.0, 18.0, badge, [0.45, 0.45, 0.48]);
    };

    if let Some(badge) = slide_badge {
        start_slide_chrome(&mut ops, badge);
        y = page_h - margin - 8.0;
    } else if let Some(title) = doc_title.filter(|t| !t.trim().is_empty()) {
        push_text_op(&mut ops, StdFont::Bold, 15.0, margin, y - 12.0, title, [0.10, 0.11, 0.13]);
        y -= 22.0;
        push_rect_fill(&mut ops, margin, y, content_w, 1.0, [0.85, 0.85, 0.88]);
        y -= 14.0;
    }

    macro_rules! new_page {
        () => {
            pages.push((std::mem::take(&mut ops), std::mem::take(&mut xobjs)));
            y = page_h - margin;
            if let Some(badge) = slide_badge {
                start_slide_chrome(&mut ops, badge);
                y = page_h - margin - 8.0;
            }
        };
    }

    for block in blocks {
        match block {
            OfficeBlock::PageBreak => {
                if !ops.is_empty() {
                    new_page!();
                }
            }
            OfficeBlock::Heading { level, text } => {
                let (size, gap_before, gap_after) = match level {
                    1 => (18.0, 6.0, 8.0),
                    2 => (14.5, 8.0, 6.0),
                    3 => (12.5, 6.0, 5.0),
                    _ => (11.0, 4.0, 4.0),
                };
                let lh = size * 1.32;
                let lines = wrap_text(&text, content_w, StdFont::Bold, size);
                if y - gap_before - lh < margin {
                    new_page!();
                }
                y -= gap_before;
                for line in lines {
                    if y - lh < margin {
                        new_page!();
                    }
                    push_text_op(&mut ops, StdFont::Bold, size, margin, y - size, &line, [0.09, 0.10, 0.12]);
                    y -= lh;
                }
                y -= gap_after;
            }
            OfficeBlock::Paragraph {
                text,
                bold,
                italic,
                bullet,
            } => {
                let font = if bold {
                    StdFont::Bold
                } else if italic {
                    StdFont::Italic
                } else {
                    StdFont::Regular
                };
                let size = if slide_badge.is_some() { 13.0 } else { 10.5 };
                let lh = size * 1.42;
                let indent = if bullet { 14.0 } else { 0.0 };
                let lines = wrap_text(&text, content_w - indent, font, size);
                for (i, line) in lines.iter().enumerate() {
                    if y - lh < margin {
                        new_page!();
                    }
                    if bullet && i == 0 {
                        push_rect_fill(&mut ops, margin + 3.0, y - size * 0.72, 3.4, 3.4, [0.91, 0.36, 0.16]);
                    }
                    push_text_op(&mut ops, font, size, margin + indent, y - size, line, [0.16, 0.17, 0.20]);
                    y -= lh;
                }
                y -= 5.0;
            }
            OfficeBlock::Table(rows) => {
                let col_count = rows.iter().map(|r| r.len()).max().unwrap_or(0);
                if col_count == 0 {
                    continue;
                }
                let col_w = content_w / col_count as f32;
                let cell_pad = 5.0;
                let size = 9.0;
                let lh = 12.0;

                for (r_idx, row) in rows.iter().enumerate() {
                    let wrapped_cells: Vec<Vec<String>> = (0..col_count)
                        .map(|c| {
                            let val = row.get(c).map(|s| s.as_str()).unwrap_or("");
                            wrap_text(val, (col_w - cell_pad * 2.0).max(20.0), StdFont::Regular, size)
                        })
                        .collect();
                    let max_lines = wrapped_cells.iter().map(|v| v.len().max(1)).max().unwrap_or(1);
                    let row_h = max_lines as f32 * lh + cell_pad * 2.0;

                    if y - row_h < margin {
                        new_page!();
                    }
                    let row_bottom = y - row_h;
                    if r_idx == 0 {
                        push_rect_fill(&mut ops, margin, row_bottom, content_w, row_h, [0.94, 0.94, 0.96]);
                    }
                    for (c_idx, lines) in wrapped_cells.iter().enumerate() {
                        let cx = margin + c_idx as f32 * col_w;
                        push_rect_stroke(&mut ops, cx, row_bottom, col_w, row_h, 0.5, [0.78, 0.80, 0.84]);
                        let font = if r_idx == 0 { StdFont::Bold } else { StdFont::Regular };
                        for (l_idx, line) in lines.iter().enumerate() {
                            let ty = y - cell_pad - (l_idx as f32 * lh) - size;
                            push_text_op(&mut ops, font, size, cx + cell_pad, ty, line, [0.12, 0.13, 0.16]);
                        }
                    }
                    y = row_bottom;
                }
                y -= 10.0;
            }
            OfficeBlock::Image {
                jpeg,
                width,
                height,
            } => {
                if width == 0 || height == 0 {
                    continue;
                }
                let max_h = (page_h - margin * 2.0) * 0.55;
                let aspect = width as f32 / height as f32;
                let mut draw_w = content_w.min(width as f32 * 0.75);
                let mut draw_h = draw_w / aspect;
                if draw_h > max_h {
                    draw_h = max_h;
                    draw_w = draw_h * aspect;
                }
                if y - draw_h < margin {
                    new_page!();
                }
                img_idx += 1;
                let name = format!("Im{img_idx}");
                let obj_id = add_jpeg_xobject(doc, jpeg, width, height);
                xobjs.push((name.clone(), obj_id));

                let draw_x = margin + (content_w - draw_w) * 0.5;
                let draw_y = y - draw_h;
                ops.push(Operation::new("q", vec![]));
                ops.push(Operation::new(
                    "cm",
                    vec![
                        draw_w.into(),
                        0.into(),
                        0.into(),
                        draw_h.into(),
                        draw_x.into(),
                        draw_y.into(),
                    ],
                ));
                ops.push(Operation::new("Do", vec![Object::Name(name.into_bytes())]));
                ops.push(Operation::new("Q", vec![]));
                y = draw_y - 10.0;
            }
        }
    }

    if !ops.is_empty() || pages.is_empty() {
        pages.push((ops, xobjs));
    }
    pages
}

/// Pure-Rust offline DOCX/PPTX → PDF converter supporting headings, bold/italic,
/// bullet lists, tables, page breaks, and embedded raster images.
pub fn office_to_pdf_native(input_path: &Path) -> KitResult<Vec<u8>> {
    let file = std::fs::File::open(input_path)?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| KitError::InvalidInput(format!("Not a valid Office ZIP container: {e}")))?;

    let ext = input_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let title = input_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.replace('_', " "));

    let mut doc = Document::with_version("1.5");

    if ext == "pptx" || archive.by_name("ppt/presentation.xml").is_ok() {
        let slides = parse_pptx_slides(&mut archive);
        if slides.is_empty() {
            let pages = render_blocks_to_pages(
                &mut doc,
                vec![OfficeBlock::Paragraph {
                    text: "(No slides found in presentation)".to_string(),
                    bold: false,
                    italic: true,
                    bullet: false,
                }],
                SLIDE_W,
                SLIDE_H,
                42.0,
                None,
                Some("Slide 1"),
            );
            return finish_pdf_doc(doc, pages, SLIDE_W, SLIDE_H, title.as_deref());
        }
        let mut all_pages = Vec::new();
        for (num, blocks) in slides {
            let badge = format!("Slide {num}");
            let content = if blocks.is_empty() {
                vec![OfficeBlock::Paragraph {
                    text: "(No extractable text on this slide)".to_string(),
                    bold: false,
                    italic: true,
                    bullet: false,
                }]
            } else {
                blocks
            };
            all_pages.extend(render_blocks_to_pages(
                &mut doc,
                content,
                SLIDE_W,
                SLIDE_H,
                42.0,
                None,
                Some(&badge),
            ));
        }
        finish_pdf_doc(doc, all_pages, SLIDE_W, SLIDE_H, title.as_deref())
    } else if archive.by_name("word/document.xml").is_ok() {
        let blocks = parse_docx_blocks(&mut archive)?;
        let content = if blocks.is_empty() {
            vec![OfficeBlock::Paragraph {
                text: "(No extractable content found in document)".to_string(),
                bold: false,
                italic: true,
                bullet: false,
            }]
        } else {
            blocks
        };
        let pages = render_blocks_to_pages(
            &mut doc,
            content,
            A4_WIDTH,
            A4_HEIGHT,
            52.0,
            title.as_deref(),
            None,
        );
        finish_pdf_doc(doc, pages, A4_WIDTH, A4_HEIGHT, title.as_deref())
    } else {
        Err(KitError::UnsupportedFormat(
            "Only .docx and .pptx Office XML containers are supported without LibreOffice"
                .to_string(),
        ))
    }
}
