use std::io::Cursor;

use image::ColorType;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use rustykit_core::{KitError, KitResult};
use serde::{Deserialize, Serialize};

pub const A4_WIDTH: f32 = 595.28;
pub const A4_HEIGHT: f32 = 841.89;

/// Sanitize UTF-8 text into WinAnsi/PDF-safe ASCII+Latin1 characters for standard Type1 fonts.
pub fn to_pdf_winansi_bytes(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\u{2018}' | '\u{2019}' => out.push(b'\''),
            '\u{201C}' | '\u{201D}' => out.push(b'"'),
            '\u{2013}' => out.push(b'-'),
            '\u{2014}' => {
                out.push(b'-');
                out.push(b'-');
            }
            '\u{2022}' => out.push(b'*'),
            '\u{2026}' => out.extend_from_slice(b"..."),
            '\u{20AC}' => out.extend_from_slice(b"EUR "),
            '\u{20B9}' => out.extend_from_slice(b"INR "),
            '\u{00A3}' => out.push(0xA3),
            '\u{00A5}' => out.push(0xA5),
            '\t' => out.extend_from_slice(b"    "),
            c if (c as u32) >= 0x20 && (c as u32) <= 0xFF => out.push(c as u8),
            '\n' | '\r' => {}
            _ => out.push(b'?'),
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StdFont {
    Regular,
    Bold,
    Italic,
    Mono,
}

impl StdFont {
    fn resource_name(&self) -> &'static [u8] {
        match self {
            Self::Regular => b"F1",
            Self::Bold => b"F2",
            Self::Italic => b"F3",
            Self::Mono => b"F4",
        }
    }

    fn base_font(&self) -> &'static [u8] {
        match self {
            Self::Regular => b"Helvetica",
            Self::Bold => b"Helvetica-Bold",
            Self::Italic => b"Helvetica-Oblique",
            Self::Mono => b"Courier",
        }
    }

    fn char_width_factor(&self) -> f32 {
        match self {
            Self::Mono => 0.60,
            Self::Bold => 0.54,
            Self::Regular | Self::Italic => 0.51,
        }
    }
}

pub fn wrap_text(text: &str, max_width_pt: f32, font: StdFont, font_size: f32) -> Vec<String> {
    let avg_char_w = (font_size * font.char_width_factor()).max(1.0);
    let max_chars = (max_width_pt / avg_char_w).floor().max(8.0) as usize;

    let mut lines = Vec::new();
    for raw_line in text.lines() {
        let trimmed = raw_line.trim_end();
        if trimmed.is_empty() {
            lines.push(String::new());
            continue;
        }
        if trimmed.chars().count() <= max_chars {
            lines.push(trimmed.to_string());
            continue;
        }
        let mut current = String::new();
        for word in trimmed.split_whitespace() {
            if current.is_empty() {
                if word.chars().count() <= max_chars {
                    current.push_str(word);
                } else {
                    // Break long tokens cleanly
                    let mut chunk = String::new();
                    for ch in word.chars() {
                        chunk.push(ch);
                        if chunk.chars().count() >= max_chars {
                            lines.push(std::mem::take(&mut chunk));
                        }
                    }
                    if !chunk.is_empty() {
                        current = chunk;
                    }
                }
            } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(std::mem::take(&mut current));
                if word.chars().count() <= max_chars {
                    current.push_str(word);
                } else {
                    let mut chunk = String::new();
                    for ch in word.chars() {
                        chunk.push(ch);
                        if chunk.chars().count() >= max_chars {
                            lines.push(std::mem::take(&mut chunk));
                        }
                    }
                    if !chunk.is_empty() {
                        current = chunk;
                    }
                }
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

struct PageBuilder {
    width: f32,
    height: f32,
    ops: Vec<Operation>,
}

impl PageBuilder {
    fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            ops: Vec::new(),
        }
    }

    fn set_fill_rgb(&mut self, r: f32, g: f32, b: f32) {
        self.ops
            .push(Operation::new("rg", vec![r.into(), g.into(), b.into()]));
    }

    fn set_stroke_rgb(&mut self, r: f32, g: f32, b: f32) {
        self.ops
            .push(Operation::new("RG", vec![r.into(), g.into(), b.into()]));
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.ops.push(Operation::new(
            "re",
            vec![x.into(), y.into(), w.into(), h.into()],
        ));
        self.ops.push(Operation::new("f", vec![]));
    }

    fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, line_width: f32) {
        self.ops
            .push(Operation::new("w", vec![line_width.into()]));
        self.ops.push(Operation::new(
            "re",
            vec![x.into(), y.into(), w.into(), h.into()],
        ));
        self.ops.push(Operation::new("S", vec![]));
    }

    fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, line_width: f32) {
        self.ops
            .push(Operation::new("w", vec![line_width.into()]));
        self.ops
            .push(Operation::new("m", vec![x1.into(), y1.into()]));
        self.ops
            .push(Operation::new("l", vec![x2.into(), y2.into()]));
        self.ops.push(Operation::new("S", vec![]));
    }

    fn draw_text(&mut self, x: f32, y: f32, font: StdFont, size: f32, text: &str) {
        if text.is_empty() {
            return;
        }
        self.ops.push(Operation::new("BT", vec![]));
        self.ops.push(Operation::new(
            "Tf",
            vec![Object::Name(font.resource_name().to_vec()), size.into()],
        ));
        self.ops
            .push(Operation::new("Td", vec![x.into(), y.into()]));
        self.ops.push(Operation::new(
            "Tj",
            vec![Object::string_literal(to_pdf_winansi_bytes(text))],
        ));
        self.ops.push(Operation::new("ET", vec![]));
    }

    fn draw_text_right(&mut self, right_x: f32, y: f32, font: StdFont, size: f32, text: &str) {
        let est_w = text.chars().count() as f32 * size * font.char_width_factor();
        let x = (right_x - est_w).max(24.0);
        self.draw_text(x, y, font, size, text);
    }
}

pub struct MultiPageWriter {
    pages: Vec<PageBuilder>,
    width: f32,
    height: f32,
    margin_x: f32,
    margin_top: f32,
    margin_bottom: f32,
    cursor_y: f32,
    title: Option<String>,
}

impl MultiPageWriter {
    pub fn new_a4(title: Option<String>) -> Self {
        let mut w = Self {
            pages: Vec::new(),
            width: A4_WIDTH,
            height: A4_HEIGHT,
            margin_x: 48.0,
            margin_top: 52.0,
            margin_bottom: 48.0,
            cursor_y: A4_HEIGHT - 52.0,
            title,
        };
        w.new_page();
        w
    }

    fn new_page(&mut self) {
        self.pages.push(PageBuilder::new(self.width, self.height));
        self.cursor_y = self.height - self.margin_top;
    }

    fn current(&mut self) -> &mut PageBuilder {
        self.pages.last_mut().expect("at least one page")
    }

    fn ensure_space(&mut self, needed: f32) {
        if self.cursor_y - needed < self.margin_bottom {
            self.new_page();
        }
    }

    fn usable_width(&self) -> f32 {
        self.width - 2.0 * self.margin_x
    }

    pub fn write_heading(&mut self, text: &str, level: u8) {
        let (size, gap_before, gap_after) = match level {
            1 => (20.0, 8.0, 8.0),
            2 => (15.0, 10.0, 6.0),
            _ => (12.5, 8.0, 4.0),
        };
        self.cursor_y -= gap_before;
        let lines = wrap_text(text, self.usable_width(), StdFont::Bold, size);
        let line_h = size * 1.35;
        for line in lines {
            self.ensure_space(line_h + gap_after);
            let y = self.cursor_y;
            let margin_x = self.margin_x;
            let page = self.current();
            page.set_fill_rgb(0.08, 0.11, 0.16);
            page.draw_text(margin_x, y, StdFont::Bold, size, &line);
            self.cursor_y -= line_h;
        }
        if level == 1 {
            let y = self.cursor_y + 2.0;
            let x1 = self.margin_x;
            let x2 = self.width - self.margin_x;
            let page = self.current();
            page.set_stroke_rgb(0.82, 0.85, 0.90);
            page.draw_line(x1, y, x2, y, 0.8);
            self.cursor_y -= 4.0;
        }
        self.cursor_y -= gap_after;
    }

    pub fn write_paragraph(&mut self, text: &str, font: StdFont, size: f32, indent: f32) {
        let max_w = (self.usable_width() - indent).max(80.0);
        let lines = wrap_text(text, max_w, font, size);
        let line_h = size * 1.42;
        for line in lines {
            self.ensure_space(line_h);
            let y = self.cursor_y;
            let x = self.margin_x + indent;
            let page = self.current();
            page.set_fill_rgb(0.14, 0.16, 0.20);
            page.draw_text(x, y, font, size, &line);
            self.cursor_y -= line_h;
        }
    }

    pub fn write_rule(&mut self) {
        self.ensure_space(14.0);
        let y = self.cursor_y - 4.0;
        let x1 = self.margin_x;
        let x2 = self.width - self.margin_x;
        let page = self.current();
        page.set_stroke_rgb(0.78, 0.81, 0.86);
        page.draw_line(x1, y, x2, y, 0.6);
        self.cursor_y -= 12.0;
    }

    pub fn add_page_footers(&mut self) {
        let total = self.pages.len();
        for (idx, page) in self.pages.iter_mut().enumerate() {
            let label = format!("Page {} of {}", idx + 1, total);
            page.set_fill_rgb(0.45, 0.49, 0.55);
            page.draw_text_right(page.width - 48.0, 24.0, StdFont::Regular, 8.5, &label);
        }
    }

    pub fn finish(self) -> KitResult<Vec<u8>> {
        build_document_from_pages(self.pages, self.title.as_deref())
    }
}

fn build_document_from_pages(pages: Vec<PageBuilder>, title: Option<&str>) -> KitResult<Vec<u8>> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();

    let f1 = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => Object::Name(StdFont::Regular.base_font().to_vec()),
        "Encoding" => "WinAnsiEncoding",
    });
    let f2 = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => Object::Name(StdFont::Bold.base_font().to_vec()),
        "Encoding" => "WinAnsiEncoding",
    });
    let f3 = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => Object::Name(StdFont::Italic.base_font().to_vec()),
        "Encoding" => "WinAnsiEncoding",
    });
    let f4 = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => Object::Name(StdFont::Mono.base_font().to_vec()),
        "Encoding" => "WinAnsiEncoding",
    });

    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => f1,
            "F2" => f2,
            "F3" => f3,
            "F4" => f4,
        }
    });

    let mut page_ids = Vec::with_capacity(pages.len());
    for page in pages {
        let content = Content {
            operations: page.ops,
        };
        let encoded = content.encode().map_err(|e| {
            KitError::ExecutionFailed(format!("Failed encoding PDF content stream: {e}"))
        })?;
        let mut stream = Stream::new(dictionary! {}, encoded);
        let _ = stream.compress();
        let content_id = doc.add_object(stream);
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), page.width.into(), page.height.into()],
            "Resources" => resources_id,
            "Contents" => content_id,
        });
        page_ids.push(Object::Reference(page_id));
    }

    let count = page_ids.len() as i64;
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => page_ids,
            "Count" => count,
        }),
    );

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    let info_id = doc.add_object(dictionary! {
        "Title" => Object::string_literal(to_pdf_winansi_bytes(title.unwrap_or("RustyKit Document"))),
        "Creator" => Object::string_literal(b"RustyKit PDF Engine".to_vec()),
        "Producer" => Object::string_literal(b"RustyKit (lopdf)".to_vec()),
    });
    doc.trailer.set("Info", info_id);

    let mut buf = Vec::new();
    doc.save_to(&mut buf)
        .map_err(|e| KitError::ExecutionFailed(format!("Failed writing PDF bytes: {e}")))?;
    Ok(buf)
}

pub fn text_to_pdf_bytes(text: &str, title: Option<&str>, font_size: f32) -> KitResult<Vec<u8>> {
    let mut writer = MultiPageWriter::new_a4(title.map(|s| s.to_string()));
    let size = font_size.clamp(7.0, 28.0);
    if let Some(t) = title {
        if !t.trim().is_empty() {
            writer.write_heading(t, 1);
        }
    }
    for para in text.split('\n') {
        if para.trim().is_empty() {
            writer.cursor_y -= size * 0.8;
        } else {
            writer.write_paragraph(para, StdFont::Regular, size, 0.0);
        }
    }
    writer.add_page_footers();
    writer.finish()
}

fn strip_inline_md(s: &str) -> String {
    s.replace("**", "")
        .replace("__", "")
        .replace('`', "")
        .trim()
        .to_string()
}

pub fn markdown_to_pdf_bytes(md: &str, title: Option<&str>) -> KitResult<Vec<u8>> {
    let mut writer = MultiPageWriter::new_a4(title.map(|s| s.to_string()));
    let mut in_code = false;

    for raw in md.lines() {
        let trimmed = raw.trim();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            writer.cursor_y -= 4.0;
            continue;
        }
        if in_code {
            writer.write_paragraph(raw, StdFont::Mono, 9.5, 14.0);
            continue;
        }
        if trimmed.is_empty() {
            writer.cursor_y -= 7.0;
        } else if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            writer.write_rule();
        } else if let Some(h) = trimmed.strip_prefix("### ") {
            writer.write_heading(&strip_inline_md(h), 3);
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            writer.write_heading(&strip_inline_md(h), 2);
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            writer.write_heading(&strip_inline_md(h), 1);
        } else if let Some(b) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            writer.write_paragraph(&format!("* {}", strip_inline_md(b)), StdFont::Regular, 10.5, 14.0);
        } else if let Some(q) = trimmed.strip_prefix("> ") {
            writer.write_paragraph(&strip_inline_md(q), StdFont::Italic, 10.5, 16.0);
        } else {
            writer.write_paragraph(&strip_inline_md(trimmed), StdFont::Regular, 10.5, 0.0);
        }
    }

    writer.add_page_footers();
    writer.finish()
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&mdash;", "--")
        .replace("&ndash;", "-")
}

pub fn html_to_pdf_bytes(html: &str, title: Option<&str>) -> KitResult<Vec<u8>> {
    // Strip <style> and <script> blocks first
    let mut cleaned = String::with_capacity(html.len());
    let lower = html.to_lowercase();
    let mut pos = 0usize;
    while pos < html.len() {
        let rest_lower = &lower[pos..];
        if let Some(start_rel) = rest_lower.find("<script").or_else(|| rest_lower.find("<style")) {
            cleaned.push_str(&html[pos..pos + start_rel]);
            let tag_end = if rest_lower[start_rel..].starts_with("<script") {
                "</script>"
            } else {
                "</style>"
            };
            if let Some(end_rel) = rest_lower[start_rel..].find(tag_end) {
                pos += start_rel + end_rel + tag_end.len();
            } else {
                break;
            }
        } else {
            cleaned.push_str(&html[pos..]);
            break;
        }
    }

    // Insert structural newlines around block tags
    let mut normalized = cleaned;
    for tag in [
        "<h1", "<h2", "<h3", "<h4", "<p", "<div", "<li", "<tr", "<br", "<hr",
    ] {
        normalized = normalized.replace(tag, &format!("\n{tag}"));
        let upper = tag.to_uppercase();
        normalized = normalized.replace(&upper, &format!("\n{upper}"));
    }

    let mut writer = MultiPageWriter::new_a4(title.map(|s| s.to_string()));
    if let Some(t) = title {
        if !t.trim().is_empty() {
            writer.write_heading(t, 1);
        }
    }

    for block in normalized.lines() {
        let block_l = block.trim().to_lowercase();
        let is_h1 = block_l.starts_with("<h1");
        let is_h2 = block_l.starts_with("<h2");
        let is_h3 = block_l.starts_with("<h3");
        let is_li = block_l.starts_with("<li");
        let is_hr = block_l.starts_with("<hr");

        // Strip tags
        let mut text = String::new();
        let mut in_tag = false;
        for ch in block.chars() {
            match ch {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => text.push(ch),
                _ => {}
            }
        }
        let decoded = decode_html_entities(&text);
        let trimmed = decoded.trim();
        if is_hr {
            writer.write_rule();
        } else if trimmed.is_empty() {
            continue;
        } else if is_h1 {
            writer.write_heading(trimmed, 1);
        } else if is_h2 {
            writer.write_heading(trimmed, 2);
        } else if is_h3 {
            writer.write_heading(trimmed, 3);
        } else if is_li {
            writer.write_paragraph(&format!("* {trimmed}"), StdFont::Regular, 10.5, 14.0);
        } else {
            writer.write_paragraph(trimmed, StdFont::Regular, 10.5, 0.0);
            writer.cursor_y -= 3.0;
        }
    }

    writer.add_page_footers();
    writer.finish()
}

pub fn images_to_pdf_bytes(images: &[Vec<u8>], fit_a4: bool) -> KitResult<Vec<u8>> {
    if images.is_empty() {
        return Err(KitError::InvalidInput(
            "At least one image is required for images-to-pdf".to_string(),
        ));
    }

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut page_ids = Vec::with_capacity(images.len());

    for (idx, raw) in images.iter().enumerate() {
        let is_jpeg = raw.len() >= 3 && raw[0] == 0xFF && raw[1] == 0xD8 && raw[2] == 0xFF;

        let img = image::load_from_memory(raw).map_err(|e| {
            KitError::ParseError(format!("Failed to decode image #{}: {e}", idx + 1))
        })?;
        let px_w = img.width().max(1);
        let px_h = img.height().max(1);

        let image_id = if is_jpeg {
            let cs = match img.color() {
                ColorType::L8 | ColorType::La8 | ColorType::L16 | ColorType::La16 => "DeviceGray",
                _ => "DeviceRGB",
            };
            let dict = dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => px_w as i64,
                "Height" => px_h as i64,
                "ColorSpace" => cs,
                "BitsPerComponent" => 8,
                "Filter" => "DCTDecode",
            };
            doc.add_object(Stream::new(dict, raw.clone()))
        } else {
            let rgba = img.to_rgba8();
            let mut rgb_bytes = Vec::with_capacity((px_w * px_h * 3) as usize);
            let mut alpha_bytes = Vec::with_capacity((px_w * px_h) as usize);
            let mut has_alpha = false;
            for p in rgba.pixels() {
                rgb_bytes.push(p[0]);
                rgb_bytes.push(p[1]);
                rgb_bytes.push(p[2]);
                alpha_bytes.push(p[3]);
                if p[3] < 255 {
                    has_alpha = true;
                }
            }
            let mut smask_id: Option<ObjectId> = None;
            if has_alpha {
                let mut smask_stream = Stream::new(
                    dictionary! {
                        "Type" => "XObject",
                        "Subtype" => "Image",
                        "Width" => px_w as i64,
                        "Height" => px_h as i64,
                        "ColorSpace" => "DeviceGray",
                        "BitsPerComponent" => 8,
                    },
                    alpha_bytes,
                );
                let _ = smask_stream.compress();
                smask_id = Some(doc.add_object(smask_stream));
            }
            let mut img_dict = dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => px_w as i64,
                "Height" => px_h as i64,
                "ColorSpace" => "DeviceRGB",
                "BitsPerComponent" => 8,
            };
            if let Some(sm) = smask_id {
                img_dict.set("SMask", sm);
            }
            let mut img_stream = Stream::new(img_dict, rgb_bytes);
            let _ = img_stream.compress();
            doc.add_object(img_stream)
        };

        let (page_w, page_h, draw_x, draw_y, draw_w, draw_h) = if fit_a4 {
            let margin = 24.0f32;
            let max_w = A4_WIDTH - 2.0 * margin;
            let max_h = A4_HEIGHT - 2.0 * margin;
            let scale = (max_w / px_w as f32).min(max_h / px_h as f32);
            let dw = px_w as f32 * scale;
            let dh = px_h as f32 * scale;
            let dx = (A4_WIDTH - dw) / 2.0;
            let dy = (A4_HEIGHT - dh) / 2.0;
            (A4_WIDTH, A4_HEIGHT, dx, dy, dw, dh)
        } else {
            (px_w as f32, px_h as f32, 0.0, 0.0, px_w as f32, px_h as f32)
        };

        let content = Content {
            operations: vec![
                Operation::new("q", vec![]),
                Operation::new(
                    "cm",
                    vec![
                        draw_w.into(),
                        0.into(),
                        0.into(),
                        draw_h.into(),
                        draw_x.into(),
                        draw_y.into(),
                    ],
                ),
                Operation::new("Do", vec![Object::Name(b"Im0".to_vec())]),
                Operation::new("Q", vec![]),
            ],
        };
        let encoded = content.encode().map_err(|e| {
            KitError::ExecutionFailed(format!("Failed encoding image PDF content stream: {e}"))
        })?;
        let mut cstream = Stream::new(dictionary! {}, encoded);
        let _ = cstream.compress();
        let content_id = doc.add_object(cstream);

        let resources_id = doc.add_object(dictionary! {
            "XObject" => dictionary! {
                "Im0" => image_id,
            }
        });

        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
            "Resources" => resources_id,
            "Contents" => content_id,
        });
        page_ids.push(Object::Reference(page_id));
    }

    let count = page_ids.len() as i64;
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => page_ids,
            "Count" => count,
        }),
    );

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    let info_id = doc.add_object(dictionary! {
        "Title" => Object::string_literal(b"Images to PDF".to_vec()),
        "Creator" => Object::string_literal(b"RustyKit PDF Engine".to_vec()),
    });
    doc.trailer.set("Info", info_id);

    let mut out = Cursor::new(Vec::new());
    doc.save_to(&mut out)
        .map_err(|e| KitError::ExecutionFailed(format!("Failed writing PDF: {e}")))?;
    Ok(out.into_inner())
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BusinessLineItem {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_one")]
    pub quantity: f64,
    #[serde(default)]
    pub rate: f64,
}

fn default_one() -> f64 {
    1.0
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BusinessDocInput {
    #[serde(default)]
    pub document_number: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub due_date: String,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default)]
    pub from_name: String,
    #[serde(default)]
    pub from_details: String,
    #[serde(default)]
    pub to_name: String,
    #[serde(default)]
    pub to_details: String,
    #[serde(default)]
    pub items: Vec<BusinessLineItem>,
    #[serde(default)]
    pub tax_rate: f64,
    #[serde(default)]
    pub discount: f64,
    #[serde(default)]
    pub shipping: f64,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub terms: String,
    #[serde(default)]
    pub reference: String,
    #[serde(default)]
    pub payment_method: String,
}

fn default_currency() -> String {
    "USD".to_string()
}

fn format_money(currency: &str, amount: f64) -> String {
    let symbol = match currency.trim().to_uppercase().as_str() {
        "USD" | "$" => "$",
        "EUR" => "EUR ",
        "GBP" => "GBP ",
        "INR" => "INR ",
        "JPY" => "JPY ",
        other => {
            return format!("{other} {amount:.2}");
        }
    };
    format!("{symbol}{amount:.2}")
}

pub fn generate_business_pdf_bytes(doc_kind: &str, params: &serde_json::Value) -> KitResult<Vec<u8>> {
    let input: BusinessDocInput = serde_json::from_value(params.clone()).unwrap_or_else(|_| BusinessDocInput {
        document_number: String::new(),
        date: String::new(),
        due_date: String::new(),
        currency: "USD".into(),
        from_name: String::new(),
        from_details: String::new(),
        to_name: String::new(),
        to_details: String::new(),
        items: Vec::new(),
        tax_rate: 0.0,
        discount: 0.0,
        shipping: 0.0,
        notes: String::new(),
        terms: String::new(),
        reference: String::new(),
        payment_method: String::new(),
    });

    let (heading, prefix, accent) = match doc_kind {
        "invoice-generator" => ("INVOICE", "INV-0001", (0.11, 0.34, 0.68)),
        "receipt-generator" => ("PAYMENT RECEIPT", "RCT-0001", (0.09, 0.48, 0.36)),
        "quote-generator" => ("PRICE QUOTE", "QTE-0001", (0.38, 0.27, 0.65)),
        "purchase-order" => ("PURCHASE ORDER", "PO-0001", (0.18, 0.25, 0.34)),
        "proforma-invoice" => ("PROFORMA INVOICE", "PFI-0001", (0.13, 0.42, 0.62)),
        "bill-generator" => ("BILL", "BILL-0001", (0.24, 0.31, 0.40)),
        "expense-report" => ("EXPENSE REPORT", "EXP-0001", (0.65, 0.28, 0.14)),
        "packing-slip" => ("PACKING SLIP", "PKG-0001", (0.15, 0.39, 0.42)),
        "credit-note" => ("CREDIT NOTE", "CN-0001", (0.64, 0.16, 0.22)),
        other => (other, "DOC-0001", (0.15, 0.25, 0.40)),
    };

    let doc_no = if input.document_number.trim().is_empty() {
        prefix
    } else {
        input.document_number.trim()
    };
    let date = if input.date.trim().is_empty() {
        "2026-12-15"
    } else {
        input.date.trim()
    };
    let from_name = if input.from_name.trim().is_empty() {
        "Your Company"
    } else {
        input.from_name.trim()
    };
    let to_name = if input.to_name.trim().is_empty() {
        "Client / Recipient"
    } else {
        input.to_name.trim()
    };

    let items = if input.items.is_empty() {
        vec![BusinessLineItem {
            name: "Item / Service".to_string(),
            description: String::new(),
            quantity: 1.0,
            rate: 0.0,
        }]
    } else {
        input.items.clone()
    };

    let mut pages = vec![PageBuilder::new(A4_WIDTH, A4_HEIGHT)];
    let mx = 42.0f32;
    let rx = A4_WIDTH - mx;

    // Header band on page 1
    {
        let p = &mut pages[0];
        p.set_fill_rgb(accent.0, accent.1, accent.2);
        p.fill_rect(0.0, A4_HEIGHT - 86.0, A4_WIDTH, 86.0);

        p.set_fill_rgb(1.0, 1.0, 1.0);
        p.draw_text(mx, A4_HEIGHT - 44.0, StdFont::Bold, 22.0, heading);
        p.draw_text(
            mx,
            A4_HEIGHT - 64.0,
            StdFont::Regular,
            10.0,
            &format!("Document #: {doc_no}"),
        );

        p.draw_text_right(
            rx,
            A4_HEIGHT - 42.0,
            StdFont::Bold,
            11.0,
            &format!("Date: {date}"),
        );
        if !input.due_date.trim().is_empty() {
            p.draw_text_right(
                rx,
                A4_HEIGHT - 58.0,
                StdFont::Regular,
                9.5,
                &format!("Due: {}", input.due_date.trim()),
            );
        } else if !input.reference.trim().is_empty() {
            p.draw_text_right(
                rx,
                A4_HEIGHT - 58.0,
                StdFont::Regular,
                9.5,
                &format!("Ref: {}", input.reference.trim()),
            );
        }
    }

    let mut y = A4_HEIGHT - 114.0;
    // Party cards (From / To)
    {
        let p = &mut pages[0];
        let col2_x = A4_WIDTH * 0.52;
        p.set_fill_rgb(0.42, 0.46, 0.52);
        p.draw_text(mx, y, StdFont::Bold, 8.5, "FROM");
        p.draw_text(col2_x, y, StdFont::Bold, 8.5, "BILL / SHIP TO");
        y -= 15.0;

        p.set_fill_rgb(0.10, 0.13, 0.18);
        p.draw_text(mx, y, StdFont::Bold, 11.5, from_name);
        p.draw_text(col2_x, y, StdFont::Bold, 11.5, to_name);
        y -= 14.0;

        let from_lines = wrap_text(&input.from_details, 220.0, StdFont::Regular, 9.5);
        let to_lines = wrap_text(&input.to_details, 220.0, StdFont::Regular, 9.5);
        let detail_rows = from_lines.len().max(to_lines.len()).min(6);
        p.set_fill_rgb(0.28, 0.32, 0.38);
        for i in 0..detail_rows {
            if let Some(l) = from_lines.get(i) {
                p.draw_text(mx, y, StdFont::Regular, 9.5, l);
            }
            if let Some(l) = to_lines.get(i) {
                p.draw_text(col2_x, y, StdFont::Regular, 9.5, l);
            }
            y -= 13.0;
        }
        y -= 10.0;
    }

    let is_packing_slip = doc_kind == "packing-slip";
    let draw_table_header = |p: &mut PageBuilder, y_top: f32| {
        p.set_fill_rgb(0.93, 0.95, 0.98);
        p.fill_rect(mx, y_top - 20.0, rx - mx, 22.0);
        p.set_stroke_rgb(0.80, 0.84, 0.90);
        p.draw_line(mx, y_top - 20.0, rx, y_top - 20.0, 0.8);
        p.set_fill_rgb(0.14, 0.18, 0.24);
        let ty = y_top - 13.0;
        p.draw_text(mx + 8.0, ty, StdFont::Bold, 9.0, "ITEM / DESCRIPTION");
        if is_packing_slip {
            p.draw_text_right(rx - 8.0, ty, StdFont::Bold, 9.0, "QTY");
        } else {
            p.draw_text_right(rx - 155.0, ty, StdFont::Bold, 9.0, "QTY");
            p.draw_text_right(rx - 80.0, ty, StdFont::Bold, 9.0, "RATE");
            p.draw_text_right(rx - 8.0, ty, StdFont::Bold, 9.0, "AMOUNT");
        }
    };

    draw_table_header(pages.last_mut().unwrap(), y);
    y -= 26.0;

    let mut subtotal = 0.0f64;
    for (idx, item) in items.iter().enumerate() {
        let title_str = if item.name.trim().is_empty() {
            format!("Line Item {}", idx + 1)
        } else {
            item.name.trim().to_string()
        };
        let desc_lines = if item.description.trim().is_empty() {
            Vec::new()
        } else {
            wrap_text(item.description.trim(), 270.0, StdFont::Regular, 8.5)
        };
        let row_h = 18.0 + (desc_lines.len() as f32 * 11.0);

        if y - row_h < 130.0 {
            pages.push(PageBuilder::new(A4_WIDTH, A4_HEIGHT));
            y = A4_HEIGHT - 56.0;
            draw_table_header(pages.last_mut().unwrap(), y);
            y -= 26.0;
        }

        let line_total = item.quantity * item.rate;
        subtotal += line_total;

        let p = pages.last_mut().unwrap();
        if idx % 2 == 1 {
            p.set_fill_rgb(0.98, 0.985, 0.995);
            p.fill_rect(mx, y - row_h + 6.0, rx - mx, row_h);
        }

        p.set_fill_rgb(0.10, 0.13, 0.18);
        p.draw_text(mx + 8.0, y - 6.0, StdFont::Bold, 9.5, &title_str);

        if is_packing_slip {
            p.draw_text_right(
                rx - 8.0,
                y - 6.0,
                StdFont::Regular,
                9.5,
                &format!("{:.2}", item.quantity),
            );
        } else {
            p.draw_text_right(
                rx - 155.0,
                y - 6.0,
                StdFont::Regular,
                9.5,
                &format!("{:.2}", item.quantity),
            );
            p.draw_text_right(
                rx - 80.0,
                y - 6.0,
                StdFont::Regular,
                9.5,
                &format_money(&input.currency, item.rate),
            );
            p.draw_text_right(
                rx - 8.0,
                y - 6.0,
                StdFont::Bold,
                9.5,
                &format_money(&input.currency, line_total),
            );
        }

        p.set_fill_rgb(0.40, 0.44, 0.50);
        for (di, dline) in desc_lines.iter().enumerate() {
            p.draw_text(
                mx + 8.0,
                y - 18.0 - (di as f32 * 11.0),
                StdFont::Regular,
                8.5,
                dline,
            );
        }

        y -= row_h;
        p.set_stroke_rgb(0.90, 0.92, 0.95);
        p.draw_line(mx, y + 4.0, rx, y + 4.0, 0.5);
    }

    y -= 14.0;
    if y < 140.0 {
        pages.push(PageBuilder::new(A4_WIDTH, A4_HEIGHT));
        y = A4_HEIGHT - 60.0;
    }

    // Summary card
    let discounted_base = (subtotal - input.discount).max(0.0);
    let tax_amount = discounted_base * (input.tax_rate.max(0.0) / 100.0);
    let grand_total = discounted_base + tax_amount + input.shipping;

    if !is_packing_slip {
        let p = pages.last_mut().unwrap();
        let sum_x = rx - 210.0;
        p.set_fill_rgb(0.97, 0.98, 0.99);
        p.fill_rect(sum_x, y - 82.0, 210.0, 86.0);
        p.set_stroke_rgb(0.84, 0.87, 0.92);
        p.stroke_rect(sum_x, y - 82.0, 210.0, 86.0, 0.7);

        let mut sy = y - 14.0;
        p.set_fill_rgb(0.28, 0.32, 0.38);
        p.draw_text(sum_x + 10.0, sy, StdFont::Regular, 9.5, "Subtotal");
        p.draw_text_right(
            rx - 10.0,
            sy,
            StdFont::Regular,
            9.5,
            &format_money(&input.currency, subtotal),
        );
        sy -= 15.0;

        if input.discount > 0.0 {
            p.draw_text(sum_x + 10.0, sy, StdFont::Regular, 9.5, "Discount");
            p.draw_text_right(
                rx - 10.0,
                sy,
                StdFont::Regular,
                9.5,
                &format!("-{}", format_money(&input.currency, input.discount)),
            );
            sy -= 15.0;
        }

        if input.tax_rate > 0.0 {
            p.draw_text(
                sum_x + 10.0,
                sy,
                StdFont::Regular,
                9.5,
                &format!("Tax ({:.1}%)", input.tax_rate),
            );
            p.draw_text_right(
                rx - 10.0,
                sy,
                StdFont::Regular,
                9.5,
                &format_money(&input.currency, tax_amount),
            );
            sy -= 15.0;
        }

        if input.shipping > 0.0 {
            p.draw_text(sum_x + 10.0, sy, StdFont::Regular, 9.5, "Shipping");
            p.draw_text_right(
                rx - 10.0,
                sy,
                StdFont::Regular,
                9.5,
                &format_money(&input.currency, input.shipping),
            );
            sy -= 15.0;
        }

        p.set_stroke_rgb(accent.0, accent.1, accent.2);
        p.draw_line(sum_x + 10.0, sy + 7.0, rx - 10.0, sy + 7.0, 1.0);
        p.set_fill_rgb(accent.0, accent.1, accent.2);
        p.draw_text(sum_x + 10.0, sy - 6.0, StdFont::Bold, 11.5, "TOTAL");
        p.draw_text_right(
            rx - 10.0,
            sy - 6.0,
            StdFont::Bold,
            11.5,
            &format_money(&input.currency, grand_total),
        );
    }

    // Notes & terms
    let mut note_y = y - 16.0;
    let p = pages.last_mut().unwrap();
    if !input.payment_method.trim().is_empty() {
        p.set_fill_rgb(0.28, 0.32, 0.38);
        p.draw_text(
            mx,
            note_y,
            StdFont::Bold,
            9.0,
            &format!("Payment Method: {}", input.payment_method.trim()),
        );
        note_y -= 16.0;
    }
    if !input.notes.trim().is_empty() {
        p.set_fill_rgb(0.35, 0.39, 0.45);
        p.draw_text(mx, note_y, StdFont::Bold, 8.5, "NOTES");
        note_y -= 13.0;
        p.set_fill_rgb(0.20, 0.24, 0.30);
        for line in wrap_text(input.notes.trim(), 270.0, StdFont::Regular, 9.0).into_iter().take(4) {
            p.draw_text(mx, note_y, StdFont::Regular, 9.0, &line);
            note_y -= 12.0;
        }
    }
    if !input.terms.trim().is_empty() {
        p.set_fill_rgb(0.35, 0.39, 0.45);
        p.draw_text(mx, note_y - 4.0, StdFont::Bold, 8.5, "TERMS");
        note_y -= 17.0;
        p.set_fill_rgb(0.20, 0.24, 0.30);
        for line in wrap_text(input.terms.trim(), 270.0, StdFont::Regular, 9.0).into_iter().take(3) {
            p.draw_text(mx, note_y, StdFont::Regular, 9.0, &line);
            note_y -= 12.0;
        }
    }

    let total_pages = pages.len();
    for (idx, pg) in pages.iter_mut().enumerate() {
        pg.set_fill_rgb(0.48, 0.52, 0.58);
        pg.draw_text(
            mx,
            24.0,
            StdFont::Regular,
            8.0,
            &format!("{heading} {doc_no} - Generated by RustyKit"),
        );
        pg.draw_text_right(
            rx,
            24.0,
            StdFont::Regular,
            8.0,
            &format!("Page {} of {total_pages}", idx + 1),
        );
    }

    build_document_from_pages(pages, Some(&format!("{heading} {doc_no}")))
}
