use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Cursor, Read};
use std::path::Path;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use flate2::read::ZlibDecoder;
use image::{GrayImage, ImageFormat, RgbImage};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use rustykit_core::{KitError, KitResult};
use serde::Serialize;

use crate::builder::{to_pdf_winansi_bytes, A4_HEIGHT, A4_WIDTH};

#[derive(Debug, Clone, Serialize)]
pub struct PageMetadata {
    pub page: usize,
    pub width_pt: f32,
    pub height_pt: f32,
    pub rotation: i64,
    pub media_box: [f32; 4],
    pub crop_box: Option<[f32; 4]>,
    pub word_count: usize,
    pub char_count: usize,
    pub text_preview: String,
    pub image_count: usize,
    pub font_names: Vec<String>,
    pub color_spaces: Vec<String>,
    pub annotation_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExtractedImage {
    pub page: usize,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub mime_type: String,
    pub byte_size: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base64: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PdfInspection {
    pub page_count: usize,
    pub byte_size: usize,
    pub pdf_version: String,
    pub is_encrypted: bool,
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub creator: Option<String>,
    pub producer: Option<String>,
    pub creation_date: Option<String>,
    pub mod_date: Option<String>,
    pub total_words: usize,
    pub total_chars: usize,
    pub total_images: usize,
    pub fonts: Vec<String>,
    pub color_spaces: Vec<String>,
    pub attachments: Vec<String>,
    pub pages: Vec<PageMetadata>,
}

pub fn load_doc(bytes: &[u8]) -> KitResult<Document> {
    let mut doc = Document::load_mem(bytes)
        .map_err(|e| KitError::ParseError(format!("Failed to parse PDF document: {e}")))?;
    if doc.is_encrypted() {
        // Many real-world PDFs use an empty user password (owner-restricted only).
        // Try unlocking with empty password automatically; otherwise ask user to unlock first.
        if doc.decrypt("").is_err() {
            // lopdf cannot decrypt AES-256 (V5/R6) owner-restricted PDFs directly;
            // fall back to qpdf with an empty user password when available.
            if let Ok(decrypted_bytes) = crate::external::run_qpdf_unlock(bytes, "") {
                if let Ok(unlocked_doc) = Document::load_mem(&decrypted_bytes) {
                    return Ok(unlocked_doc);
                }
            }
            return Err(KitError::InvalidInput(
                "This PDF is password-protected. Unlock it first using the PDF Unlock tool."
                    .to_string(),
            ));
        }
    }
    Ok(doc)
}

pub fn save_doc(doc: &mut Document) -> KitResult<Vec<u8>> {
    // Always write a classic Cross-Reference Table (100% compatible with Preview, Acrobat, Chrome).
    // lopdf's CrossReferenceStream writer leaves stale /DecodeParms & /Prev keys in trailer that
    // corrupt PDFs on save.
    doc.reference_table.cross_reference_type = lopdf::xref::XrefType::CrossReferenceTable;
    for stale_key in [
        b"Prev".as_slice(),
        b"XRefStm".as_slice(),
        b"DecodeParms".as_slice(),
        b"Filter".as_slice(),
        b"W".as_slice(),
        b"Index".as_slice(),
        b"Length".as_slice(),
        b"Type".as_slice(),
        b"Encrypt".as_slice(),
    ] {
        doc.trailer.remove(stale_key);
    }

    // Remove old XRef / ObjStm / Linearized container objects that lopdf skips when writing
    // a classic Cross-Reference Table, otherwise /Size exceeds the highest written object ID
    // and strict validators like `qpdf --check` emit a warning.
    doc.objects.retain(|_, obj| {
        obj.type_name()
            .map(|name| !matches!(name, "ObjStm" | "XRef" | "Linearized"))
            .unwrap_or(true)
    });
    let highest_id = doc.objects.keys().map(|(id, _)| *id).max().unwrap_or(0);
    doc.max_id = highest_id;
    doc.trailer.set("Size", Object::Integer((highest_id + 1) as i64));

    let mut buf = Vec::new();
    doc.save_to(&mut buf)
        .map_err(|e| KitError::ExecutionFailed(format!("Failed to serialize PDF: {e}")))?;
    Ok(buf)
}

fn obj_to_f32(obj: &Object) -> Option<f32> {
    match obj {
        Object::Integer(i) => Some(*i as f32),
        Object::Real(f) => Some(*f),
        _ => None,
    }
}

fn obj_to_string(doc: &Document, obj: &Object) -> Option<String> {
    let resolved = match obj {
        Object::Reference(id) => doc.get_object(*id).ok()?,
        other => other,
    };
    match resolved {
        Object::String(bytes, _) => Some(String::from_utf8_lossy(bytes).trim().to_string()),
        Object::Name(bytes) => Some(String::from_utf8_lossy(bytes).to_string()),
        _ => None,
    }
}

fn resolve_dict<'a>(doc: &'a Document, obj: &'a Object) -> Option<&'a Dictionary> {
    match obj {
        Object::Dictionary(d) => Some(d),
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        _ => None,
    }
}

fn resolve_inherited_obj(doc: &Document, start_id: ObjectId, key: &[u8]) -> Option<Object> {
    let mut cur = Some(start_id);
    for _ in 0..32 {
        let id = cur?;
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(val) = dict.get(key) {
            return Some(val.clone());
        }
        cur = dict
            .get(b"Parent")
            .ok()
            .and_then(|o| o.as_reference().ok());
    }
    None
}

fn parse_box_array(doc: &Document, obj: &Object) -> Option<[f32; 4]> {
    let arr = match obj {
        Object::Array(a) => a,
        Object::Reference(id) => doc.get_object(*id).ok()?.as_array().ok()?,
        _ => return None,
    };
    if arr.len() != 4 {
        return None;
    }
    Some([
        obj_to_f32(&arr[0])?,
        obj_to_f32(&arr[1])?,
        obj_to_f32(&arr[2])?,
        obj_to_f32(&arr[3])?,
    ])
}

pub fn get_page_media_box(doc: &Document, page_id: ObjectId) -> [f32; 4] {
    resolve_inherited_obj(doc, page_id, b"MediaBox")
        .and_then(|o| parse_box_array(doc, &o))
        .unwrap_or([0.0, 0.0, A4_WIDTH, A4_HEIGHT])
}

pub fn get_page_crop_box(doc: &Document, page_id: ObjectId) -> Option<[f32; 4]> {
    resolve_inherited_obj(doc, page_id, b"CropBox").and_then(|o| parse_box_array(doc, &o))
}

pub fn get_page_rotation(doc: &Document, page_id: ObjectId) -> i64 {
    resolve_inherited_obj(doc, page_id, b"Rotate")
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0)
        .rem_euclid(360)
}

fn collect_page_resources_details(
    doc: &Document,
    page_id: ObjectId,
) -> (Vec<String>, Vec<String>, usize) {
    let mut fonts = BTreeSet::new();
    let mut color_spaces = BTreeSet::new();
    let mut image_count = 0usize;

    let res_obj = match resolve_inherited_obj(doc, page_id, b"Resources") {
        Some(o) => o,
        None => return (Vec::new(), Vec::new(), 0),
    };
    let res_dict = match resolve_dict(doc, &res_obj) {
        Some(d) => d,
        None => return (Vec::new(), Vec::new(), 0),
    };

    if let Ok(font_obj) = res_dict.get(b"Font") {
        if let Some(font_dict) = resolve_dict(doc, font_obj) {
            for (_k, v) in font_dict.iter() {
                if let Some(fd) = resolve_dict(doc, v) {
                    if let Ok(bf) = fd.get(b"BaseFont") {
                        if let Some(name) = obj_to_string(doc, bf) {
                            fonts.insert(name);
                        }
                    }
                }
            }
        }
    }

    if let Ok(cs_obj) = res_dict.get(b"ColorSpace") {
        if let Some(cs_dict) = resolve_dict(doc, cs_obj) {
            for (k, v) in cs_dict.iter() {
                color_spaces.insert(String::from_utf8_lossy(k).to_string());
                if let Some(s) = obj_to_string(doc, v) {
                    color_spaces.insert(s);
                }
            }
        }
    }

    if let Ok(xobj_obj) = res_dict.get(b"XObject") {
        if let Some(xobj_dict) = resolve_dict(doc, xobj_obj) {
            for (_k, v) in xobj_dict.iter() {
                if let Ok(id) = v.as_reference() {
                    if let Ok(Object::Stream(stream)) = doc.get_object(id) {
                        if stream.dict.get(b"Subtype").ok()
                            == Some(&Object::Name(b"Image".to_vec()))
                        {
                            image_count += 1;
                            if let Ok(cs) = stream.dict.get(b"ColorSpace") {
                                if let Some(cs_name) = obj_to_string(doc, cs) {
                                    color_spaces.insert(cs_name);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    (
        fonts.into_iter().collect(),
        color_spaces.into_iter().collect(),
        image_count,
    )
}

fn collect_attachments(doc: &Document) -> Vec<String> {
    let mut names = Vec::new();
    let root_id = match doc.trailer.get(b"Root").and_then(|o| o.as_reference()) {
        Ok(id) => id,
        Err(_) => return names,
    };
    let root = match doc.get_dictionary(root_id) {
        Ok(d) => d,
        Err(_) => return names,
    };
    let names_dict = match root.get(b"Names").ok().and_then(|o| resolve_dict(doc, o)) {
        Some(d) => d,
        None => return names,
    };
    let ef_dict = match names_dict
        .get(b"EmbeddedFiles")
        .ok()
        .and_then(|o| resolve_dict(doc, o))
    {
        Some(d) => d,
        None => return names,
    };
    if let Ok(Object::Array(arr)) = ef_dict.get(b"Names") {
        for chunk in arr.chunks(2) {
            if let Some(name) = obj_to_string(doc, &chunk[0]) {
                names.push(name);
            }
        }
    }
    names
}

pub fn inspect_pdf(bytes: &[u8]) -> KitResult<PdfInspection> {
    let doc = load_doc(bytes)?;
    let pages_map = doc.get_pages();

    let info_dict = doc
        .trailer
        .get(b"Info")
        .ok()
        .and_then(|o| resolve_dict(&doc, o));
    let info_str = |key: &[u8]| -> Option<String> {
        info_dict
            .and_then(|d| d.get(key).ok())
            .and_then(|o| obj_to_string(&doc, o))
            .filter(|s| !s.is_empty())
    };

    let mut all_fonts = BTreeSet::new();
    let mut all_cs = BTreeSet::new();
    let mut total_words = 0usize;
    let mut total_chars = 0usize;
    let mut total_images = 0usize;
    let mut page_metas = Vec::with_capacity(pages_map.len());

    for (&page_num, &page_id) in &pages_map {
        let mb = get_page_media_box(&doc, page_id);
        let cb = get_page_crop_box(&doc, page_id);
        let rot = get_page_rotation(&doc, page_id);
        let active_box = cb.unwrap_or(mb);
        let raw_w = (active_box[2] - active_box[0]).abs();
        let raw_h = (active_box[3] - active_box[1]).abs();
        let (width_pt, height_pt) = if rot == 90 || rot == 270 {
            (raw_h, raw_w)
        } else {
            (raw_w, raw_h)
        };

        let text = doc.extract_text(&[page_num]).unwrap_or_default();
        let words = text.split_whitespace().count();
        let chars = text.chars().count();
        let preview: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let text_preview = if preview.chars().count() > 240 {
            let mut s: String = preview.chars().take(240).collect();
            s.push_str("...");
            s
        } else {
            preview
        };

        let (p_fonts, p_cs, img_count) = collect_page_resources_details(&doc, page_id);
        for f in &p_fonts {
            all_fonts.insert(f.clone());
        }
        for c in &p_cs {
            all_cs.insert(c.clone());
        }

        let annotation_count = doc
            .get_dictionary(page_id)
            .ok()
            .and_then(|d| d.get(b"Annots").ok())
            .and_then(|o| match o {
                Object::Array(a) => Some(a.len()),
                Object::Reference(id) => doc
                    .get_object(*id)
                    .ok()
                    .and_then(|inner| inner.as_array().ok().map(|a| a.len())),
                _ => None,
            })
            .unwrap_or(0);

        total_words += words;
        total_chars += chars;
        total_images += img_count;

        page_metas.push(PageMetadata {
            page: page_num as usize,
            width_pt,
            height_pt,
            rotation: rot,
            media_box: mb,
            crop_box: cb,
            word_count: words,
            char_count: chars,
            text_preview,
            image_count: img_count,
            font_names: p_fonts,
            color_spaces: p_cs,
            annotation_count,
        });
    }

    Ok(PdfInspection {
        page_count: pages_map.len(),
        byte_size: bytes.len(),
        pdf_version: doc.version.clone(),
        is_encrypted: doc.is_encrypted(),
        title: info_str(b"Title"),
        author: info_str(b"Author"),
        subject: info_str(b"Subject"),
        creator: info_str(b"Creator"),
        producer: info_str(b"Producer"),
        creation_date: info_str(b"CreationDate"),
        mod_date: info_str(b"ModDate"),
        total_words,
        total_chars,
        total_images,
        fonts: all_fonts.into_iter().collect(),
        color_spaces: all_cs.into_iter().collect(),
        attachments: collect_attachments(&doc),
        pages: page_metas,
    })
}

fn decode_xobject_image(stream: &Stream) -> Option<(Vec<u8>, u32, u32, &'static str, &'static str)> {
    let width = stream.dict.get(b"Width").ok()?.as_i64().ok()? as u32;
    let height = stream.dict.get(b"Height").ok()?.as_i64().ok()? as u32;
    if width == 0 || height == 0 {
        return None;
    }

    let is_dct = match stream.dict.get(b"Filter").ok() {
        Some(Object::Name(n)) => n == b"DCTDecode",
        Some(Object::Array(arr)) => arr.last() == Some(&Object::Name(b"DCTDecode".to_vec())),
        _ => false,
    };

    if is_dct {
        return Some((
            stream.content.clone(),
            width,
            height,
            "jpg",
            "image/jpeg",
        ));
    }

    let raw = {
        let mut s = stream.clone();
        s.dict.remove(b"Subtype");
        s.decompressed_content()
            .unwrap_or_else(|_| stream.content.clone())
    };
    let cs = stream
        .dict
        .get(b"ColorSpace")
        .ok()
        .and_then(|o| match o {
            Object::Name(n) => Some(String::from_utf8_lossy(n).to_string()),
            _ => None,
        })
        .unwrap_or_else(|| "DeviceRGB".to_string());

    let expected_px = (width as usize) * (height as usize);
    let png_bytes = match cs.as_str() {
        "DeviceGray" if raw.len() >= expected_px => {
            let gray = GrayImage::from_raw(width, height, raw[..expected_px].to_vec())?;
            let mut out = Cursor::new(Vec::new());
            gray.write_to(&mut out, ImageFormat::Png).ok()?;
            out.into_inner()
        }
        "DeviceCMYK" if raw.len() >= expected_px * 4 => {
            let mut rgb = Vec::with_capacity(expected_px * 3);
            for chunk in raw[..expected_px * 4].chunks_exact(4) {
                let c = chunk[0] as f32 / 255.0;
                let m = chunk[1] as f32 / 255.0;
                let y = chunk[2] as f32 / 255.0;
                let k = chunk[3] as f32 / 255.0;
                rgb.push(((1.0 - c) * (1.0 - k) * 255.0).round() as u8);
                rgb.push(((1.0 - m) * (1.0 - k) * 255.0).round() as u8);
                rgb.push(((1.0 - y) * (1.0 - k) * 255.0).round() as u8);
            }
            let img = RgbImage::from_raw(width, height, rgb)?;
            let mut out = Cursor::new(Vec::new());
            img.write_to(&mut out, ImageFormat::Png).ok()?;
            out.into_inner()
        }
        _ if raw.len() >= expected_px * 3 => {
            let img = RgbImage::from_raw(width, height, raw[..expected_px * 3].to_vec())?;
            let mut out = Cursor::new(Vec::new());
            img.write_to(&mut out, ImageFormat::Png).ok()?;
            out.into_inner()
        }
        _ => return None,
    };

    Some((png_bytes, width, height, "png", "image/png"))
}

pub fn extract_embedded_images(
    bytes: &[u8],
    limit: usize,
    output_dir: Option<&Path>,
) -> KitResult<Vec<ExtractedImage>> {
    let doc = load_doc(bytes)?;
    let pages = doc.get_pages();
    let mut results = Vec::new();
    let mut seen_ids = BTreeSet::new();
    if let Some(dir) = output_dir {
        std::fs::create_dir_all(dir)?;
    }

    for (&page_num, &page_id) in &pages {
        if results.len() >= limit {
            break;
        }
        let res_obj = match resolve_inherited_obj(&doc, page_id, b"Resources") {
            Some(o) => o,
            None => continue,
        };
        let res_dict = match resolve_dict(&doc, &res_obj) {
            Some(d) => d,
            None => continue,
        };
        let xobj_obj = match res_dict.get(b"XObject") {
            Ok(o) => o,
            Err(_) => continue,
        };
        let xobj_dict = match resolve_dict(&doc, xobj_obj) {
            Some(d) => d,
            None => continue,
        };

        for (name_bytes, val) in xobj_dict.iter() {
            if results.len() >= limit {
                break;
            }
            let id = match val.as_reference() {
                Ok(id) => id,
                Err(_) => continue,
            };
            if !seen_ids.insert((page_num, id)) {
                continue;
            }
            if let Ok(Object::Stream(stream)) = doc.get_object(id) {
                if stream.dict.get(b"Subtype").ok() == Some(&Object::Name(b"Image".to_vec())) {
                    if let Some((img_bytes, w, h, fmt, mime)) = decode_xobject_image(stream) {
                        // Write to disk when an output directory is given so large
                        // images travel back as paths; base64 stays as the API fallback.
                        let (path, base64) = match output_dir {
                            Some(dir) => {
                                let idx = results.len() + 1;
                                let out = dir.join(format!("img_{idx:03}.{fmt}"));
                                std::fs::write(&out, &img_bytes)?;
                                (Some(out.to_string_lossy().into_owned()), None)
                            }
                            None => (None, Some(B64.encode(&img_bytes))),
                        };
                        results.push(ExtractedImage {
                            page: page_num as usize,
                            name: String::from_utf8_lossy(name_bytes).to_string(),
                            width: w,
                            height: h,
                            format: fmt.to_string(),
                            mime_type: mime.to_string(),
                            byte_size: img_bytes.len(),
                            path,
                            base64,
                        });
                    }
                }
            }
        }
    }

    Ok(results)
}

fn clone_object_deep(
    src: &Document,
    dst: &mut Document,
    obj: &Object,
    map: &mut HashMap<ObjectId, ObjectId>,
) -> Object {
    match obj {
        Object::Reference(src_id) => {
            let dst_id = clone_object_id(src, dst, *src_id, map);
            Object::Reference(dst_id)
        }
        Object::Array(arr) => Object::Array(
            arr.iter()
                .map(|item| clone_object_deep(src, dst, item, map))
                .collect(),
        ),
        Object::Dictionary(dict) => {
            let mut new_dict = Dictionary::new();
            for (k, v) in dict.iter() {
                // Skip Parent/P back-references to avoid pulling full parent trees or cycles
                if k == b"Parent" || k == b"P" {
                    continue;
                }
                new_dict.set(k.clone(), clone_object_deep(src, dst, v, map));
            }
            Object::Dictionary(new_dict)
        }
        Object::Stream(stream) => {
            let mut new_dict = Dictionary::new();
            for (k, v) in stream.dict.iter() {
                if k == b"Parent" || k == b"P" {
                    continue;
                }
                new_dict.set(k.clone(), clone_object_deep(src, dst, v, map));
            }
            Object::Stream(Stream::new(new_dict, stream.content.clone()))
        }
        other => other.clone(),
    }
}

fn clone_object_id(
    src: &Document,
    dst: &mut Document,
    src_id: ObjectId,
    map: &mut HashMap<ObjectId, ObjectId>,
) -> ObjectId {
    if let Some(&existing) = map.get(&src_id) {
        return existing;
    }
    let dst_id = dst.new_object_id();
    map.insert(src_id, dst_id);

    let cloned = match src.get_object(src_id) {
        Ok(obj) => clone_object_deep(src, dst, obj, map),
        Err(_) => Object::Null,
    };
    dst.objects.insert(dst_id, cloned);
    dst_id
}

pub fn build_doc_from_selected_pages(sources: &[(&Document, Vec<u32>)]) -> KitResult<Document> {
    let mut dst = Document::with_version("1.5");
    let pages_id = dst.new_object_id();
    let mut page_refs = Vec::new();

    for (src_doc, page_nums) in sources {
        let src_pages: BTreeMap<u32, ObjectId> = src_doc.get_pages();
        let mut id_map = HashMap::new();

        for &pnum in page_nums {
            let &src_page_id = src_pages.get(&pnum).ok_or_else(|| {
                KitError::InvalidInput(format!(
                    "Page {pnum} is out of bounds (document has {} pages)",
                    src_pages.len()
                ))
            })?;

            let src_page_dict = src_doc.get_dictionary(src_page_id).map_err(|e| {
                KitError::ParseError(format!("Failed reading page {pnum} dictionary: {e}"))
            })?;

            let mut new_page_dict = Dictionary::new();
            for (k, v) in src_page_dict.iter() {
                if k == b"Parent" {
                    continue;
                }
                new_page_dict.set(k.clone(), clone_object_deep(src_doc, &mut dst, v, &mut id_map));
            }

            // Materialize inherited MediaBox, CropBox, Resources, Rotate so page is self-contained
            for inherited_key in [
                b"MediaBox".as_slice(),
                b"CropBox".as_slice(),
                b"Resources".as_slice(),
                b"Rotate".as_slice(),
            ] {
                if !new_page_dict.has(inherited_key) {
                    if let Some(val) = resolve_inherited_obj(src_doc, src_page_id, inherited_key) {
                        new_page_dict.set(
                            inherited_key,
                            clone_object_deep(src_doc, &mut dst, &val, &mut id_map),
                        );
                    }
                }
            }

            new_page_dict.set("Type", "Page");
            new_page_dict.set("Parent", pages_id);

            let new_page_id = dst.add_object(new_page_dict);
            page_refs.push(Object::Reference(new_page_id));
        }
    }

    if page_refs.is_empty() {
        return Err(KitError::InvalidInput(
            "Resulting PDF would have 0 pages".to_string(),
        ));
    }

    let count = page_refs.len() as i64;
    dst.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => page_refs,
            "Count" => count,
        }),
    );

    let catalog_id = dst.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    dst.trailer.set("Root", catalog_id);

    // Preserve Info from first document if present
    if let Some((first_doc, _)) = sources.first() {
        if let Ok(info_obj) = first_doc.trailer.get(b"Info") {
            let mut info_map = HashMap::new();
            let cloned_info = clone_object_deep(first_doc, &mut dst, info_obj, &mut info_map);
            dst.trailer.set("Info", cloned_info);
        }
    }

    Ok(dst)
}

pub fn parse_page_range(range_str: &str, total_pages: usize) -> KitResult<Vec<u32>> {
    let mut pages = Vec::new();
    for part in range_str.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if let Some((a, b)) = p.split_once('-') {
            let start: u32 = a.trim().parse().map_err(|_| {
                KitError::InvalidInput(format!("Invalid page range start: '{a}'"))
            })?;
            let end: u32 = b.trim().parse().map_err(|_| {
                KitError::InvalidInput(format!("Invalid page range end: '{b}'"))
            })?;
            if start == 0 || end == 0 || start > end || end as usize > total_pages {
                return Err(KitError::InvalidInput(format!(
                    "Page range '{p}' out of bounds (1..={total_pages})"
                )));
            }
            pages.extend(start..=end);
        } else {
            let num: u32 = p
                .parse()
                .map_err(|_| KitError::InvalidInput(format!("Invalid page number: '{p}'")))?;
            if num == 0 || num as usize > total_pages {
                return Err(KitError::InvalidInput(format!(
                    "Page {num} out of bounds (1..={total_pages})"
                )));
            }
            pages.push(num);
        }
    }
    if pages.is_empty() {
        return Err(KitError::InvalidInput(
            "Page range resolved to 0 pages".to_string(),
        ));
    }
    Ok(pages)
}

pub fn merge_pdfs(inputs: &[Vec<u8>]) -> KitResult<Vec<u8>> {
    if inputs.is_empty() {
        return Err(KitError::InvalidInput(
            "At least one PDF is required to merge".to_string(),
        ));
    }
    let docs: Vec<Document> = inputs.iter().map(|b| load_doc(b)).collect::<KitResult<_>>()?;
    let selections: Vec<(&Document, Vec<u32>)> = docs
        .iter()
        .map(|d| {
            let nums: Vec<u32> = d.get_pages().keys().copied().collect();
            (d, nums)
        })
        .collect();
    let mut merged = build_doc_from_selected_pages(&selections)?;
    save_doc(&mut merged)
}

pub fn interleave_pdfs(inputs: &[Vec<u8>]) -> KitResult<Vec<u8>> {
    if inputs.len() < 2 {
        return merge_pdfs(inputs);
    }
    let docs: Vec<Document> = inputs.iter().map(|b| load_doc(b)).collect::<KitResult<_>>()?;
    let page_lists: Vec<Vec<u32>> = docs
        .iter()
        .map(|d| d.get_pages().keys().copied().collect())
        .collect();
    let max_pages = page_lists.iter().map(|p| p.len()).max().unwrap_or(0);

    let mut dst = Document::with_version("1.5");
    let pages_id = dst.new_object_id();
    let mut page_refs = Vec::new();
    let mut maps: Vec<HashMap<ObjectId, ObjectId>> = vec![HashMap::new(); docs.len()];

    for idx in 0..max_pages {
        for (doc_i, doc) in docs.iter().enumerate() {
            if let Some(&pnum) = page_lists[doc_i].get(idx) {
                let page_map = doc.get_pages();
                let src_page_id = page_map[&pnum];
                let src_dict = doc.get_dictionary(src_page_id).map_err(|e| {
                    KitError::ParseError(format!("Failed reading page dictionary: {e}"))
                })?;
                let mut new_dict = Dictionary::new();
                for (k, v) in src_dict.iter() {
                    if k == b"Parent" {
                        continue;
                    }
                    new_dict.set(
                        k.clone(),
                        clone_object_deep(doc, &mut dst, v, &mut maps[doc_i]),
                    );
                }
                for inherited_key in [
                    b"MediaBox".as_slice(),
                    b"CropBox".as_slice(),
                    b"Resources".as_slice(),
                    b"Rotate".as_slice(),
                ] {
                    if !new_dict.has(inherited_key) {
                        if let Some(val) = resolve_inherited_obj(doc, src_page_id, inherited_key) {
                            new_dict.set(
                                inherited_key,
                                clone_object_deep(doc, &mut dst, &val, &mut maps[doc_i]),
                            );
                        }
                    }
                }
                new_dict.set("Type", "Page");
                new_dict.set("Parent", pages_id);
                let new_id = dst.add_object(new_dict);
                page_refs.push(Object::Reference(new_id));
            }
        }
    }

    let count = page_refs.len() as i64;
    dst.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => page_refs,
            "Count" => count,
        }),
    );
    let catalog_id = dst.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    dst.trailer.set("Root", catalog_id);
    save_doc(&mut dst)
}

pub fn split_pdf(
    bytes: &[u8],
    ranges: Option<&[String]>,
    pages_per_file: Option<usize>,
) -> KitResult<Vec<(String, Vec<u8>)>> {
    let doc = load_doc(bytes)?;
    let all_pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    let total = all_pages.len();
    if total == 0 {
        return Err(KitError::InvalidInput("PDF has 0 pages".to_string()));
    }

    let chunks: Vec<Vec<u32>> = if let Some(r_list) = ranges.filter(|r| !r.is_empty()) {
        r_list
            .iter()
            .map(|r| parse_page_range(r, total))
            .collect::<KitResult<_>>()?
    } else if let Some(step) = pages_per_file.filter(|&s| s > 0) {
        all_pages.chunks(step).map(|c| c.to_vec()).collect()
    } else {
        // Burst every page into separate file
        all_pages.into_iter().map(|p| vec![p]).collect()
    };

    let mut out = Vec::with_capacity(chunks.len());
    for (idx, chunk) in chunks.into_iter().enumerate() {
        let mut part = build_doc_from_selected_pages(&[(&doc, chunk)])?;
        let pdf_bytes = save_doc(&mut part)?;
        out.push((format!("split_{:03}.pdf", idx + 1), pdf_bytes));
    }
    Ok(out)
}

pub fn select_pages_pdf(bytes: &[u8], page_nums: &[u32]) -> KitResult<Vec<u8>> {
    let doc = load_doc(bytes)?;
    let mut out = build_doc_from_selected_pages(&[(&doc, page_nums.to_vec())])?;
    save_doc(&mut out)
}

pub fn delete_blank_pages_pdf(bytes: &[u8], keep_pages: Option<&[u32]>) -> KitResult<(Vec<u8>, Vec<u32>)> {
    let doc = load_doc(bytes)?;
    let pages = doc.get_pages();
    let mut kept = Vec::new();
    let mut removed = Vec::new();

    if let Some(kp) = keep_pages {
        for (&p, _) in &pages {
            if kp.contains(&p) {
                kept.push(p);
            } else {
                removed.push(p);
            }
        }
    } else {
        for (&p, &page_id) in &pages {
            let text = doc.extract_text(&[p]).unwrap_or_default();
            let (_, _, img_count) = collect_page_resources_details(&doc, page_id);
            let has_content_ops = doc
                .get_page_content(page_id)
                .map(|c| c.len() > 20)
                .unwrap_or(false);
            if !text.trim().is_empty() || img_count > 0 || has_content_ops {
                kept.push(p);
            } else {
                removed.push(p);
            }
        }
    }

    if kept.is_empty() {
        // Keep page 1 if everything looked blank so we don't produce an empty 0-page PDF
        if let Some(&first) = pages.keys().next() {
            kept.push(first);
            removed.retain(|&r| r != first);
        }
    }

    let mut out = build_doc_from_selected_pages(&[(&doc, kept)])?;
    Ok((save_doc(&mut out)?, removed))
}

pub fn rotate_pages_pdf(bytes: &[u8], degrees: i64, target_pages: Option<&[u32]>) -> KitResult<Vec<u8>> {
    if degrees % 90 != 0 {
        return Err(KitError::InvalidInput(
            "Rotation degrees must be a multiple of 90 (90, 180, 270)".to_string(),
        ));
    }
    let mut doc = load_doc(bytes)?;
    let pages = doc.get_pages();
    for (pnum, page_id) in pages {
        if let Some(targets) = target_pages {
            if !targets.contains(&pnum) {
                continue;
            }
        }
        let cur = get_page_rotation(&doc, page_id);
        let next = (cur + degrees).rem_euclid(360);
        if let Ok(dict) = doc.get_dictionary_mut(page_id) {
            dict.set("Rotate", next);
        }
    }
    save_doc(&mut doc)
}

pub fn remove_metadata_pdf(bytes: &[u8]) -> KitResult<Vec<u8>> {
    let mut doc = load_doc(bytes)?;
    let orig_pages = doc.get_pages().len();
    doc.trailer.remove(b"Info");
    if let Ok(root_id) = doc.trailer.get(b"Root").and_then(|o| o.as_reference()) {
        if let Ok(root_dict) = doc.get_dictionary_mut(root_id) {
            root_dict.remove(b"Metadata");
        }
    }
    let out = save_doc(&mut doc)?;
    verify_pdf_integrity(&out, orig_pages)?;
    Ok(out)
}

fn verify_pdf_integrity(pdf_bytes: &[u8], expected_pages: usize) -> KitResult<()> {
    let reloaded = Document::load_mem(pdf_bytes).map_err(|e| {
        KitError::ExecutionFailed(format!(
            "Generated PDF failed integrity verification: {e}"
        ))
    })?;
    let actual_pages = reloaded.get_pages().len();
    if actual_pages == 0 || (expected_pages > 0 && actual_pages != expected_pages) {
        return Err(KitError::ExecutionFailed(format!(
            "Generated PDF integrity mismatch (expected {expected_pages} pages, got {actual_pages})"
        )));
    }
    Ok(())
}

fn detect_image_channels(doc: &Document, stream: &Stream) -> Option<u8> {
    let cs_obj = stream.dict.get(b"ColorSpace").ok()?;
    let resolved = match cs_obj {
        Object::Reference(id) => doc.get_object(*id).ok()?,
        other => other,
    };
    match resolved {
        Object::Name(n) => match n.as_slice() {
            b"DeviceRGB" | b"RGB" => Some(3),
            b"DeviceGray" | b"G" => Some(1),
            _ => None,
        },
        Object::Array(arr) if arr.len() >= 2 => {
            if let Object::Name(tag) = &arr[0] {
                if tag.as_slice() == b"ICCBased" {
                    let profile = match &arr[1] {
                        Object::Reference(id) => doc.get_object(*id).ok()?,
                        other => other,
                    };
                    if let Object::Stream(prof_stream) = profile {
                        let n = prof_stream
                            .dict
                            .get(b"N")
                            .ok()
                            .and_then(|o| o.as_i64().ok())?;
                        if n == 3 {
                            return Some(3);
                        } else if n == 1 {
                            return Some(1);
                        }
                    }
                }
            }
            None
        }
        _ => None,
    }
}

fn single_filter_name(stream: &Stream) -> Option<String> {
    match stream.dict.get(b"Filter").ok() {
        None => Some(String::new()),
        Some(Object::Name(n)) => Some(String::from_utf8_lossy(n).to_string()),
        Some(Object::Array(arr)) if arr.is_empty() => Some(String::new()),
        Some(Object::Array(arr)) if arr.len() == 1 => match &arr[0] {
            Object::Name(n) => Some(String::from_utf8_lossy(n).to_string()),
            _ => None,
        },
        _ => None,
    }
}

fn recompress_image_stream(
    stream: &mut Stream,
    channels: u8,
    max_dim: u32,
    jpeg_quality: u8,
) -> bool {
    if stream.dict.get(b"Subtype").ok() != Some(&Object::Name(b"Image".to_vec())) {
        return false;
    }
    // Never touch masked, transparent, 1-bit, or custom-decoded images to guarantee visual fidelity
    if stream.dict.has(b"SMask")
        || stream.dict.has(b"Mask")
        || stream.dict.has(b"ImageMask")
        || stream.dict.has(b"Decode")
    {
        return false;
    }
    let bpc = stream
        .dict
        .get(b"BitsPerComponent")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(8);
    if bpc != 8 {
        return false;
    }

    let orig_len = stream.content.len();
    if orig_len < 4096 {
        return false; // Too small to benefit from recompression
    }

    let Some(filter) = single_filter_name(stream) else {
        return false;
    };

    let decoded_img = if filter == "DCTDecode" {
        match image::load_from_memory(&stream.content) {
            Ok(img) => img,
            Err(_) => return false,
        }
    } else if filter == "FlateDecode" || filter.is_empty() {
        // Skip FlateDecode streams with PNG Predictors (DecodeParms) to avoid color shift
        if stream.dict.has(b"DecodeParms") {
            return false;
        }
        let w = stream
            .dict
            .get(b"Width")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0) as u32;
        let h = stream
            .dict
            .get(b"Height")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0) as u32;
        if w == 0 || h == 0 || w > 12000 || h > 12000 {
            return false;
        }
        let raw = if filter == "FlateDecode" {
            // Note: lopdf::Stream::decompressed_content() explicitly rejects Subtype=/Image,
            // so we inflate directly via flate2::ZlibDecoder.
            let mut decoder = ZlibDecoder::new(stream.content.as_slice());
            let mut buf = Vec::new();
            if decoder.read_to_end(&mut buf).is_err() {
                return false;
            }
            buf
        } else {
            stream.content.clone()
        };
        let expected = (w as usize) * (h as usize) * (channels as usize);
        if raw.len() < expected {
            return false;
        }
        if channels == 3 {
            match RgbImage::from_raw(w, h, raw[..expected].to_vec()) {
                Some(rgb) => image::DynamicImage::ImageRgb8(rgb),
                None => return false,
            }
        } else {
            match GrayImage::from_raw(w, h, raw[..expected].to_vec()) {
                Some(g) => image::DynamicImage::ImageLuma8(g),
                None => return false,
            }
        }
    } else {
        return false;
    };

    let (w, h) = (decoded_img.width(), decoded_img.height());
    let resized = if w > max_dim || h > max_dim {
        decoded_img.resize(max_dim, max_dim, image::imageops::FilterType::Triangle)
    } else {
        decoded_img
    };

    let new_w = resized.width();
    let new_h = resized.height();
    let mut encoded = Vec::new();
    let encode_ok = if channels == 1 {
        let gray = resized.to_luma8();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut encoded, jpeg_quality);
        enc.encode(gray.as_raw(), new_w, new_h, image::ExtendedColorType::L8)
            .is_ok()
    } else {
        let rgb = resized.to_rgb8();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut encoded, jpeg_quality);
        enc.encode(rgb.as_raw(), new_w, new_h, image::ExtendedColorType::Rgb8)
            .is_ok()
    };

    if !encode_ok || encoded.is_empty() || encoded.len() >= orig_len {
        return false;
    }

    stream.dict.set("Width", new_w as i64);
    stream.dict.set("Height", new_h as i64);
    stream.dict.set("Filter", Object::Name(b"DCTDecode".to_vec()));
    stream.dict.set(
        "ColorSpace",
        Object::Name(if channels == 1 {
            b"DeviceGray".to_vec()
        } else {
            b"DeviceRGB".to_vec()
        }),
    );
    stream.dict.set("BitsPerComponent", 8i64);
    stream.dict.remove(b"DecodeParms");
    stream.set_content(encoded);
    true
}

pub fn compress_pdf_with_level(
    bytes: &[u8],
    level: &str,
    strip_metadata: bool,
) -> KitResult<(Vec<u8>, usize, bool)> {
    let mut doc = load_doc(bytes)?;
    let orig_pages = doc.get_pages().len();
    if orig_pages == 0 {
        return Err(KitError::ParseError(
            "PDF has 0 readable pages".to_string(),
        ));
    }

    if strip_metadata {
        doc.trailer.remove(b"Info");
        if let Ok(root_id) = doc.trailer.get(b"Root").and_then(|o| o.as_reference()) {
            if let Ok(root_dict) = doc.get_dictionary_mut(root_id) {
                root_dict.remove(b"Metadata");
            }
        }
    }

    let mut recompressed_images = 0usize;
    let img_cfg = match level.to_ascii_lowercase().as_str() {
        "extreme" | "high" | "max" => Some((1050u32, 48u8)),
        "lossless" | "low" => None,
        _ => Some((1600u32, 72u8)), // "recommended" default (balanced quality & size)
    };

    if let Some((max_dim, quality)) = img_cfg {
        // Resolve image channel counts first (since ColorSpace can be an indirect ICCBased ref)
        let targets: Vec<(ObjectId, u8)> = doc
            .objects
            .iter()
            .filter_map(|(&id, obj)| {
                if let Object::Stream(stream) = obj {
                    if stream.dict.get(b"Subtype").ok() == Some(&Object::Name(b"Image".to_vec())) {
                        return detect_image_channels(&doc, stream).map(|ch| (id, ch));
                    }
                }
                None
            })
            .collect();

        for (id, channels) in targets {
            if let Some(Object::Stream(ref mut stream)) = doc.objects.get_mut(&id) {
                if recompress_image_stream(stream, channels, max_dim, quality) {
                    recompressed_images += 1;
                }
            }
        }
    }

    // Safely compress any uncompressed content streams without destructive prune/renumber
    doc.compress();
    let out = save_doc(&mut doc)?;
    verify_pdf_integrity(&out, orig_pages)?;

    // Never return a bloated file if the original PDF was already optimally compressed
    if out.len() >= bytes.len() && !strip_metadata {
        return Ok((bytes.to_vec(), 0, true));
    }
    Ok((out, recompressed_images, false))
}

pub fn compress_pdf(bytes: &[u8], strip_metadata: bool) -> KitResult<Vec<u8>> {
    let (out, _, _) = compress_pdf_with_level(bytes, "recommended", strip_metadata)?;
    Ok(out)
}

pub fn crop_or_margin_pdf(
    bytes: &[u8],
    margins_delta: [f32; 4], // [left, bottom, right, top] positive expands (margins), negative crops
    explicit_box: Option<[f32; 4]>,
) -> KitResult<Vec<u8>> {
    let mut doc = load_doc(bytes)?;
    let pages = doc.get_pages();
    for (_pnum, page_id) in pages {
        let mb = get_page_media_box(&doc, page_id);
        let new_box = if let Some(eb) = explicit_box {
            eb
        } else {
            let x0 = mb[0] - margins_delta[0];
            let y0 = mb[1] - margins_delta[1];
            let x1 = mb[2] + margins_delta[2];
            let y1 = mb[3] + margins_delta[3];
            if x1 <= x0 + 10.0 || y1 <= y0 + 10.0 {
                return Err(KitError::InvalidInput(
                    "Crop margins exceed page dimensions".to_string(),
                ));
            }
            [x0, y0, x1, y1]
        };
        let arr: Vec<Object> = new_box.iter().map(|&v| Object::Real(v)).collect();
        if let Ok(dict) = doc.get_dictionary_mut(page_id) {
            dict.set("MediaBox", arr.clone());
            dict.set("CropBox", arr);
        }
    }
    save_doc(&mut doc)
}

pub fn resize_pdf_pages(bytes: &[u8], target_w: f32, target_h: f32) -> KitResult<Vec<u8>> {
    if target_w < 36.0 || target_h < 36.0 {
        return Err(KitError::InvalidInput(
            "Target page width and height must be at least 36 pt".to_string(),
        ));
    }
    let src = load_doc(bytes)?;
    let pages = src.get_pages();
    let mut dst = Document::with_version("1.5");
    let pages_id = dst.new_object_id();
    let mut page_refs = Vec::with_capacity(pages.len());
    let mut map = HashMap::new();

    for (&_pnum, &src_page_id) in &pages {
        let mb = get_page_media_box(&src, src_page_id);
        let src_w = (mb[2] - mb[0]).abs().max(1.0);
        let src_h = (mb[3] - mb[1]).abs().max(1.0);
        let scale = (target_w / src_w).min(target_h / src_h);
        let tx = (target_w - src_w * scale) / 2.0 - mb[0] * scale;
        let ty = (target_h - src_h * scale) / 2.0 - mb[1] * scale;

        let raw_content = src.get_page_content(src_page_id).unwrap_or_default();
        let prefix = format!("q {scale:.6} 0 0 {scale:.6} {tx:.4} {ty:.4} cm\n");
        let mut combined = prefix.into_bytes();
        combined.extend_from_slice(&raw_content);
        combined.extend_from_slice(b"\nQ\n");

        let mut cstream = Stream::new(dictionary! {}, combined);
        let _ = cstream.compress();
        let cid = dst.add_object(cstream);

        let res = resolve_inherited_obj(&src, src_page_id, b"Resources")
            .map(|o| clone_object_deep(&src, &mut dst, &o, &mut map))
            .unwrap_or_else(|| Object::Dictionary(Dictionary::new()));

        let page_id = dst.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), target_w.into(), target_h.into()],
            "Resources" => res,
            "Contents" => cid,
        });
        page_refs.push(Object::Reference(page_id));
    }

    let count = page_refs.len() as i64;
    dst.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => page_refs,
            "Count" => count,
        }),
    );
    let catalog_id = dst.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    dst.trailer.set("Root", catalog_id);
    save_doc(&mut dst)
}

pub fn n_up_pdf(bytes: &[u8], n: usize, landscape: bool) -> KitResult<Vec<u8>> {
    let n = match n {
        1 | 2 | 4 | 6 | 9 => n,
        _ => 2,
    };
    let (cols, rows) = match n {
        1 => (1, 1),
        2 => if landscape { (2, 1) } else { (1, 2) },
        4 => (2, 2),
        6 => if landscape { (3, 2) } else { (2, 3) },
        _ => (3, 3),
    };
    let (sheet_w, sheet_h) = if landscape {
        (A4_HEIGHT, A4_WIDTH)
    } else {
        (A4_WIDTH, A4_HEIGHT)
    };

    let src = load_doc(bytes)?;
    let pages: Vec<(u32, ObjectId)> = src.get_pages().into_iter().collect();
    if pages.is_empty() {
        return Err(KitError::InvalidInput("PDF has 0 pages".to_string()));
    }

    let mut dst = Document::with_version("1.5");
    let pages_id = dst.new_object_id();
    let mut sheet_refs = Vec::new();
    let mut map = HashMap::new();

    let gap = 16.0f32;
    let cell_w = (sheet_w - gap * (cols as f32 + 1.0)) / cols as f32;
    let cell_h = (sheet_h - gap * (rows as f32 + 1.0)) / rows as f32;

    for chunk in pages.chunks(n) {
        let mut xobjects = Dictionary::new();
        let mut ops = Vec::new();

        for (slot, &(_pnum, src_page_id)) in chunk.iter().enumerate() {
            let mb = get_page_media_box(&src, src_page_id);
            let pw = (mb[2] - mb[0]).abs().max(1.0);
            let ph = (mb[3] - mb[1]).abs().max(1.0);
            let raw_content = src.get_page_content(src_page_id).unwrap_or_default();
            let res = resolve_inherited_obj(&src, src_page_id, b"Resources")
                .map(|o| clone_object_deep(&src, &mut dst, &o, &mut map))
                .unwrap_or_else(|| Object::Dictionary(Dictionary::new()));

            let mut form_stream = Stream::new(
                dictionary! {
                    "Type" => "XObject",
                    "Subtype" => "Form",
                    "BBox" => vec![mb[0].into(), mb[1].into(), mb[2].into(), mb[3].into()],
                    "Resources" => res,
                },
                raw_content,
            );
            let _ = form_stream.compress();
            let form_id = dst.add_object(form_stream);
            let form_name = format!("P{slot}");
            xobjects.set(form_name.as_bytes(), form_id);

            let col = slot % cols;
            let row = slot / cols;
            let cell_x = gap + col as f32 * (cell_w + gap);
            let cell_y = sheet_h - gap - (row + 1) as f32 * cell_h - row as f32 * gap;

            let scale = (cell_w / pw).min(cell_h / ph);
            let tx = cell_x + (cell_w - pw * scale) / 2.0 - mb[0] * scale;
            let ty = cell_y + (cell_h - ph * scale) / 2.0 - mb[1] * scale;

            ops.push(Operation::new("q", vec![]));
            ops.push(Operation::new(
                "cm",
                vec![
                    scale.into(),
                    0.into(),
                    0.into(),
                    scale.into(),
                    tx.into(),
                    ty.into(),
                ],
            ));
            ops.push(Operation::new("Do", vec![Object::Name(form_name.into_bytes())]));
            ops.push(Operation::new("Q", vec![]));
        }

        let encoded = Content { operations: ops }.encode().map_err(|e| {
            KitError::ExecutionFailed(format!("Failed encoding N-up content stream: {e}"))
        })?;
        let mut cstream = Stream::new(dictionary! {}, encoded);
        let _ = cstream.compress();
        let cid = dst.add_object(cstream);
        let res_id = dst.add_object(dictionary! { "XObject" => xobjects });
        let sheet_id = dst.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), sheet_w.into(), sheet_h.into()],
            "Resources" => res_id,
            "Contents" => cid,
        });
        sheet_refs.push(Object::Reference(sheet_id));
    }

    let count = sheet_refs.len() as i64;
    dst.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => sheet_refs,
            "Count" => count,
        }),
    );
    let catalog_id = dst.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    dst.trailer.set("Root", catalog_id);
    save_doc(&mut dst)
}

pub fn booklet_pdf(bytes: &[u8]) -> KitResult<Vec<u8>> {
    let doc = load_doc(bytes)?;
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    if pages.is_empty() {
        return Err(KitError::InvalidInput("PDF has 0 pages".to_string()));
    }
    let total = pages.len();
    let padded = ((total + 3) / 4) * 4;
    let mut order = Vec::with_capacity(padded);
    let mut lo = 1usize;
    let mut hi = padded;
    while lo < hi {
        // Front of sheet: [hi, lo], Back of sheet: [lo+1, hi-1]
        order.push(hi);
        order.push(lo);
        if lo + 1 < hi - 1 {
            order.push(lo + 1);
            order.push(hi - 1);
        }
        lo += 2;
        hi -= 2;
    }

    let valid_order: Vec<u32> = order
        .into_iter()
        .filter(|&p| p <= total)
        .map(|p| pages[p - 1])
        .collect();
    let mut ordered_doc = build_doc_from_selected_pages(&[(&doc, valid_order)])?;
    let ordered_bytes = save_doc(&mut ordered_doc)?;
    n_up_pdf(&ordered_bytes, 2, true)
}

/// Overlay vector operations onto existing PDF pages cleanly (isolated with `q`..`Q`).
fn apply_overlay_to_pages<F>(bytes: &[u8], mut build_ops: F) -> KitResult<Vec<u8>>
where
    F: FnMut(usize, usize, [f32; 4]) -> Vec<Operation>,
{
    let mut doc = load_doc(bytes)?;
    let pages: Vec<(u32, ObjectId)> = doc.get_pages().into_iter().collect();
    let total = pages.len();

    let helv_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let helv_bold_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Bold",
        "Encoding" => "WinAnsiEncoding",
    });
    let alpha_gs_id = doc.add_object(dictionary! {
        "Type" => "ExtGState",
        "ca" => 0.25,
        "CA" => 0.25,
    });

    for (idx, &(_pnum, page_id)) in pages.iter().enumerate() {
        let mb = get_page_media_box(&doc, page_id);
        let overlay_ops = build_ops(idx + 1, total, mb);
        if overlay_ops.is_empty() {
            continue;
        }

        // Ensure page has its own /Resources dict with /RKitF1, /RKitF2, /RKitAlpha
        let inherited_res = resolve_inherited_obj(&doc, page_id, b"Resources");
        let mut res_dict = match inherited_res.as_ref().and_then(|o| resolve_dict(&doc, o)) {
            Some(d) => d.clone(),
            None => Dictionary::new(),
        };

        let mut font_dict = res_dict
            .get(b"Font")
            .ok()
            .and_then(|o| resolve_dict(&doc, o).cloned())
            .unwrap_or_default();
        font_dict.set("RKitF1", helv_id);
        font_dict.set("RKitF2", helv_bold_id);
        res_dict.set("Font", font_dict);

        let mut gs_dict = res_dict
            .get(b"ExtGState")
            .ok()
            .and_then(|o| resolve_dict(&doc, o).cloned())
            .unwrap_or_default();
        gs_dict.set("RKitAlpha", alpha_gs_id);
        res_dict.set("ExtGState", gs_dict);

        let mut wrapped_ops = Vec::with_capacity(overlay_ops.len() + 3);
        wrapped_ops.push(Operation::new("Q", vec![]));
        wrapped_ops.push(Operation::new("q", vec![]));
        wrapped_ops.extend(overlay_ops);
        wrapped_ops.push(Operation::new("Q", vec![]));

        let overlay_encoded = Content {
            operations: wrapped_ops,
        }
        .encode()
        .map_err(|e| KitError::ExecutionFailed(format!("Failed encoding overlay stream: {e}")))?;
        let mut overlay_stream = Stream::new(dictionary! {}, overlay_encoded);
        let _ = overlay_stream.compress();
        let overlay_id = doc.add_object(overlay_stream);
        let q_id = doc.add_object(Stream::new(dictionary! {}, b"q\n".to_vec()));

        let existing_contents = doc
            .get_dictionary(page_id)
            .ok()
            .and_then(|d| d.get(b"Contents").ok())
            .cloned();

        let new_contents = match existing_contents {
            Some(Object::Reference(cid)) => Object::Array(vec![
                Object::Reference(q_id),
                Object::Reference(cid),
                Object::Reference(overlay_id),
            ]),
            Some(Object::Array(mut arr)) => {
                arr.insert(0, Object::Reference(q_id));
                arr.push(Object::Reference(overlay_id));
                Object::Array(arr)
            }
            _ => Object::Array(vec![Object::Reference(overlay_id)]),
        };

        if let Ok(page_dict) = doc.get_dictionary_mut(page_id) {
            page_dict.set("Resources", res_dict);
            page_dict.set("Contents", new_contents);
        }
    }

    save_doc(&mut doc)
}

fn text_ops(font_res: &[u8], size: f32, x: f32, y: f32, color: (f32, f32, f32), text: &str) -> Vec<Operation> {
    vec![
        Operation::new("rg", vec![color.0.into(), color.1.into(), color.2.into()]),
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec![Object::Name(font_res.to_vec()), size.into()]),
        Operation::new("Td", vec![x.into(), y.into()]),
        Operation::new("Tj", vec![Object::string_literal(to_pdf_winansi_bytes(text))]),
        Operation::new("ET", vec![]),
    ]
}

pub fn watermark_pdf(bytes: &[u8], text: &str, font_size: f32) -> KitResult<Vec<u8>> {
    let wm = if text.trim().is_empty() {
        "CONFIDENTIAL"
    } else {
        text.trim()
    };
    let size = font_size.clamp(12.0, 140.0);
    apply_overlay_to_pages(bytes, |_page, _total, mb| {
        let cx = (mb[0] + mb[2]) / 2.0;
        let cy = (mb[1] + mb[3]) / 2.0;
        let est_w = wm.chars().count() as f32 * size * 0.52;
        let cos45 = std::f32::consts::FRAC_1_SQRT_2;
        let sin45 = std::f32::consts::FRAC_1_SQRT_2;
        let mut ops = vec![
            Operation::new("gs", vec![Object::Name(b"RKitAlpha".to_vec())]),
            Operation::new("rg", vec![0.45.into(), 0.48.into(), 0.52.into()]),
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec![Object::Name(b"RKitF2".to_vec()), size.into()]),
            Operation::new(
                "Tm",
                vec![
                    cos45.into(),
                    sin45.into(),
                    (-sin45).into(),
                    cos45.into(),
                    (cx - (est_w * 0.5 * cos45)).into(),
                    (cy - (est_w * 0.5 * sin45)).into(),
                ],
            ),
            Operation::new("Tj", vec![Object::string_literal(to_pdf_winansi_bytes(wm))]),
            Operation::new("ET", vec![]),
        ];
        let _ = &mut ops;
        ops
    })
}

pub fn page_numbers_pdf(bytes: &[u8], format_str: Option<&str>, start_at: usize) -> KitResult<Vec<u8>> {
    let fmt = format_str.unwrap_or("Page {n} of {total}").to_string();
    apply_overlay_to_pages(bytes, |page, total, mb| {
        let num = page + start_at.saturating_sub(1);
        let label = fmt
            .replace("{n}", &num.to_string())
            .replace("{total}", &total.to_string());
        let cx = (mb[0] + mb[2]) / 2.0;
        let est_w = label.chars().count() as f32 * 9.5 * 0.51;
        text_ops(b"RKitF1", 9.5, cx - est_w / 2.0, mb[1] + 20.0, (0.35, 0.38, 0.44), &label)
    })
}

pub fn header_footer_pdf(
    bytes: &[u8],
    header: Option<&str>,
    footer: Option<&str>,
    date: Option<&str>,
) -> KitResult<Vec<u8>> {
    apply_overlay_to_pages(bytes, |page, total, mb| {
        let mut ops = Vec::new();
        let left_x = mb[0] + 36.0;
        let right_x = mb[2] - 36.0;
        if let Some(h) = header.filter(|s| !s.trim().is_empty()) {
            let txt = h
                .replace("{page}", &page.to_string())
                .replace("{total}", &total.to_string());
            ops.extend(text_ops(b"RKitF1", 9.0, left_x, mb[3] - 24.0, (0.30, 0.34, 0.40), &txt));
        }
        if let Some(d) = date.filter(|s| !s.trim().is_empty()) {
            let est_w = d.chars().count() as f32 * 9.0 * 0.51;
            ops.extend(text_ops(b"RKitF1", 9.0, right_x - est_w, mb[3] - 24.0, (0.35, 0.39, 0.45), d));
        }
        if let Some(f) = footer.filter(|s| !s.trim().is_empty()) {
            let txt = f
                .replace("{page}", &page.to_string())
                .replace("{total}", &total.to_string());
            ops.extend(text_ops(b"RKitF1", 9.0, left_x, mb[1] + 20.0, (0.30, 0.34, 0.40), &txt));
        }
        ops
    })
}

pub fn bates_pdf(bytes: &[u8], prefix: &str, start_num: usize, digits: usize, date: Option<&str>) -> KitResult<Vec<u8>> {
    let digits = digits.clamp(3, 12);
    apply_overlay_to_pages(bytes, |page, _total, mb| {
        let num = start_num + page - 1;
        let bates = format!("{prefix}{num:0digits$}");
        let mut ops = Vec::new();
        let est_w = bates.chars().count() as f32 * 9.5 * 0.54;
        ops.extend(text_ops(
            b"RKitF2",
            9.5,
            mb[2] - 36.0 - est_w,
            mb[1] + 20.0,
            (0.15, 0.22, 0.35),
            &bates,
        ));
        if let Some(d) = date.filter(|s| !s.trim().is_empty()) {
            ops.extend(text_ops(
                b"RKitF1",
                8.5,
                mb[0] + 36.0,
                mb[1] + 20.0,
                (0.40, 0.44, 0.50),
                d,
            ));
        }
        ops
    })
}

pub fn annotate_or_sign_pdf(
    bytes: &[u8],
    text: &str,
    target_page: Option<usize>,
    x: Option<f32>,
    y: Option<f32>,
    is_signature: bool,
) -> KitResult<Vec<u8>> {
    let stamp = if text.trim().is_empty() {
        if is_signature { "Signed" } else { "Note" }
    } else {
        text.trim()
    };
    apply_overlay_to_pages(bytes, |page, _total, mb| {
        if let Some(tp) = target_page {
            if tp != page {
                return Vec::new();
            }
        }
        let px = x.unwrap_or(mb[0] + 48.0);
        let py = y.unwrap_or(if is_signature { mb[1] + 64.0 } else { mb[3] - 64.0 });
        let box_w = (stamp.chars().count() as f32 * 7.2 + 24.0).clamp(110.0, 340.0);
        let box_h = if is_signature { 34.0 } else { 26.0 };

        let mut ops = Vec::new();
        if is_signature {
            ops.extend([
                Operation::new("rg", vec![0.95.into(), 0.97.into(), 1.0.into()]),
                Operation::new("RG", vec![0.14.into(), 0.38.into(), 0.72.into()]),
                Operation::new("w", vec![1.2.into()]),
                Operation::new("re", vec![px.into(), py.into(), box_w.into(), box_h.into()]),
                Operation::new("B", vec![]),
            ]);
            ops.extend(text_ops(
                b"RKitF2",
                11.0,
                px + 10.0,
                py + 12.0,
                (0.10, 0.25, 0.55),
                stamp,
            ));
        } else {
            ops.extend([
                Operation::new("rg", vec![1.0.into(), 0.98.into(), 0.82.into()]),
                Operation::new("RG", vec![0.85.into(), 0.65.into(), 0.15.into()]),
                Operation::new("w", vec![0.9.into()]),
                Operation::new("re", vec![px.into(), py.into(), box_w.into(), box_h.into()]),
                Operation::new("B", vec![]),
            ]);
            ops.extend(text_ops(
                b"RKitF1",
                9.5,
                px + 8.0,
                py + 9.0,
                (0.22, 0.18, 0.05),
                stamp,
            ));
        }
        ops
    })
}

pub fn redact_vector_regions(
    bytes: &[u8],
    regions: &[(usize, f32, f32, f32, f32)],
) -> KitResult<Vec<u8>> {
    if regions.is_empty() {
        return Err(KitError::InvalidInput(
            "pdf-redact requires at least one redaction region {page, x, y, width, height}".to_string(),
        ));
    }
    apply_overlay_to_pages(bytes, |page, _total, _mb| {
        let mut ops = Vec::new();
        for &(r_page, x, y, w, h) in regions {
            if r_page == 0 || r_page == page {
                ops.push(Operation::new("rg", vec![0.0.into(), 0.0.into(), 0.0.into()]));
                ops.push(Operation::new("re", vec![x.into(), y.into(), w.into(), h.into()]));
                ops.push(Operation::new("f", vec![]));
            }
        }
        ops
    })
}

pub fn extract_text_pages(bytes: &[u8]) -> KitResult<Vec<(usize, String)>> {
    let doc = load_doc(bytes)?;
    let pages = doc.get_pages();
    let mut out = Vec::with_capacity(pages.len());
    for &pnum in pages.keys() {
        let text = doc.extract_text(&[pnum]).unwrap_or_default();
        out.push((pnum as usize, text));
    }
    Ok(out)
}

pub fn text_pages_to_csv(pages: &[(usize, String)], delimiter: char) -> String {
    let mut lines_out = Vec::new();
    for (_page, text) in pages {
        for raw_line in text.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() {
                continue;
            }
            // Split on tabs or runs of 2+ spaces to preserve table columns
            let cols: Vec<String> = if trimmed.contains('\t') {
                trimmed.split('\t').map(|s| s.trim().to_string()).collect()
            } else {
                split_multi_space_columns(trimmed)
            };
            let formatted: Vec<String> = cols
                .into_iter()
                .map(|c| {
                    if c.contains(delimiter) || c.contains('"') || c.contains('\n') {
                        format!("\"{}\"", c.replace('"', "\"\""))
                    } else {
                        c
                    }
                })
                .collect();
            let mut sep = String::new();
            sep.push(delimiter);
            lines_out.push(formatted.join(&sep));
        }
    }
    lines_out.join("\n")
}

fn split_multi_space_columns(line: &str) -> Vec<String> {
    let mut cols = Vec::new();
    let mut current = String::new();
    let mut spaces = 0usize;
    for ch in line.chars() {
        if ch == ' ' {
            spaces += 1;
        } else {
            if spaces >= 2 {
                cols.push(current.trim().to_string());
                current.clear();
            } else if spaces == 1 && !current.is_empty() {
                current.push(' ');
            }
            spaces = 0;
            current.push(ch);
        }
    }
    if !current.trim().is_empty() {
        cols.push(current.trim().to_string());
    }
    if cols.is_empty() {
        vec![line.to_string()]
    } else {
        cols
    }
}
