use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use rustykit_core::{KitError, KitResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZipEntryInfo {
    pub name: String,
    pub size: u64,
    pub compressed_size: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HexRow {
    pub offset: u64,
    pub offset_hex: String,
    pub hex: String,
    pub ascii: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileHashInfo {
    pub path: String,
    pub name: String,
    pub byte_size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub sha256: String,
    pub byte_size: u64,
    pub wasted_bytes: u64,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RenameRules {
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    pub find: Option<String>,
    pub replace: Option<String>,
    pub numbering_start: Option<usize>,
    pub numbering_pad: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenameItem {
    pub original_path: String,
    pub original_name: String,
    pub new_name: String,
    pub new_path: String,
    pub conflict: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionStats {
    pub extension: String,
    pub count: usize,
    pub total_bytes: u64,
    pub percentage: f64,
}

/// Execute an Archive engine mode:
/// `zip-tool`, `zip-browser`, `zip-create`, `hex-viewer`,
/// `file-compare`, `duplicate-files`, `batch-rename`, `file-size-analyzer`.
pub fn execute(mode: &str, params: Value) -> KitResult<Value> {
    match mode {
        "zip-tool" | "zip-browser" => execute_zip_tool(&params),
        "zip-create" => execute_zip_create(&params),
        "hex-viewer" => execute_hex_viewer(&params),
        "file-compare" => execute_file_compare(&params),
        "duplicate-files" => execute_duplicate_files(&params),
        "batch-rename" => execute_batch_rename(&params),
        "file-size-analyzer" => execute_file_size_analyzer(&params),
        other => Err(KitError::UnsupportedFormat(format!(
            "Unsupported archive mode: {other}"
        ))),
    }
}

/// List all entries in a ZIP archive.
pub fn list_zip(path: &Path) -> KitResult<Vec<ZipEntryInfo>> {
    ensure_existing_file(path)?;
    let file = File::open(path)?;
    let mut archive = ZipArchive::new(BufReader::new(file))
        .map_err(|e| KitError::ParseError(format!("Invalid ZIP archive: {e}")))?;

    let mut entries = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| KitError::ParseError(format!("Failed reading ZIP entry {i}: {e}")))?;
        entries.push(ZipEntryInfo {
            name: entry.name().to_string(),
            size: entry.size(),
            compressed_size: entry.compressed_size(),
            is_dir: entry.is_dir(),
        });
    }
    Ok(entries)
}

/// Safely extract a ZIP archive to `output_dir` with Zip-Slip path traversal protection.
pub fn extract_zip(
    path: &Path,
    output_dir: &Path,
    selected: Option<&[String]>,
) -> KitResult<Vec<String>> {
    ensure_existing_file(path)?;
    std::fs::create_dir_all(output_dir)?;

    let file = File::open(path)?;
    let mut archive = ZipArchive::new(BufReader::new(file))
        .map_err(|e| KitError::ParseError(format!("Invalid ZIP archive: {e}")))?;

    let selected_set: Option<HashSet<&str>> =
        selected.map(|items| items.iter().map(String::as_str).collect());

    let mut extracted = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| KitError::ParseError(format!("Failed reading ZIP entry {i}: {e}")))?;

        let raw_name = entry.name().to_string();
        if let Some(ref filter) = selected_set {
            if !filter.contains(raw_name.as_str()) {
                continue;
            }
        }

        // Zip-Slip path traversal protection via enclosed_name()
        let enclosed = entry.enclosed_name().ok_or_else(|| {
            KitError::InvalidInput(format!(
                "Zip-Slip path traversal blocked for entry: {raw_name}"
            ))
        })?;

        let dest_path = output_dir.join(&enclosed);
        if entry.is_dir() {
            std::fs::create_dir_all(&dest_path)?;
        } else {
            if let Some(parent) = dest_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut outfile = File::create(&dest_path)?;
            std::io::copy(&mut entry, &mut outfile)?;
            extracted.push(dest_path.display().to_string());
        }
    }

    Ok(extracted)
}

/// Create a DEFLATE-compressed ZIP archive from input files or directories.
pub fn create_zip(paths: &[PathBuf], output_path: &Path) -> KitResult<(usize, u64, u64)> {
    if paths.is_empty() {
        return Err(KitError::InvalidInput(
            "zip-create requires at least one input path".to_string(),
        ));
    }
    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let out_file = File::create(output_path)?;
    let mut writer = ZipWriter::new(out_file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let mut seen_names = HashSet::new();
    let mut entry_count = 0usize;
    let mut uncompressed_bytes = 0u64;

    for input in paths {
        if !input.exists() {
            return Err(KitError::InvalidInput(format!(
                "Input path does not exist: {}",
                input.display()
            )));
        }
        if input.is_file() {
            let name = input
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .ok_or_else(|| KitError::InvalidInput("Invalid file name".to_string()))?;
            if !seen_names.insert(name.clone()) {
                return Err(KitError::InvalidInput(format!(
                    "Duplicate archive entry name: {name}"
                )));
            }
            let size = write_file_to_zip(&mut writer, input, &name, options)?;
            uncompressed_bytes += size;
            entry_count += 1;
        } else if input.is_dir() {
            let root_parent = input.parent().unwrap_or_else(|| Path::new(""));
            for dent in WalkDir::new(input).into_iter().filter_map(Result::ok) {
                let p = dent.path();
                if p.is_file() {
                    let rel = p.strip_prefix(root_parent).unwrap_or(p);
                    let name = rel.to_string_lossy().replace('\\', "/");
                    if !seen_names.insert(name.clone()) {
                        return Err(KitError::InvalidInput(format!(
                            "Duplicate archive entry name: {name}"
                        )));
                    }
                    let size = write_file_to_zip(&mut writer, p, &name, options)?;
                    uncompressed_bytes += size;
                    entry_count += 1;
                }
            }
        }
    }

    let finished = writer
        .finish()
        .map_err(|e| KitError::ExecutionFailed(format!("Failed finalizing ZIP: {e}")))?;
    drop(finished);
    let compressed_bytes = std::fs::metadata(output_path)?.len();
    Ok((entry_count, uncompressed_bytes, compressed_bytes))
}

fn write_file_to_zip<W: Write + Seek>(
    writer: &mut ZipWriter<W>,
    src: &Path,
    archive_name: &str,
    options: SimpleFileOptions,
) -> KitResult<u64> {
    writer
        .start_file(archive_name, options)
        .map_err(|e| KitError::ExecutionFailed(format!("ZIP write error: {e}")))?;
    let mut f = File::open(src)?;
    let copied = std::io::copy(&mut f, writer)?;
    Ok(copied)
}

/// Produce hex + ASCII dump rows for a file starting at `offset` up to `length` bytes.
pub fn hex_dump_file(path: &Path, offset: u64, length: usize) -> KitResult<(u64, Vec<HexRow>)> {
    ensure_existing_file(path)?;
    let meta = std::fs::metadata(path)?;
    let total_size = meta.len();

    let mut file = File::open(path)?;
    if offset < total_size {
        file.seek(SeekFrom::Start(offset))?;
    } else {
        return Ok((total_size, Vec::new()));
    }

    let capped_len = length.min(1024 * 1024);
    let mut buf = Vec::with_capacity(capped_len.min(total_size.saturating_sub(offset) as usize));
    file.take(capped_len as u64).read_to_end(&mut buf)?;

    let rows = format_hex_rows(&buf, offset);
    Ok((total_size, rows))
}

/// Format an arbitrary byte slice into 16-byte hex + ASCII rows.
pub fn format_hex_rows(bytes: &[u8], base_offset: u64) -> Vec<HexRow> {
    bytes
        .chunks(16)
        .enumerate()
        .map(|(idx, chunk)| {
            let row_offset = base_offset + (idx as u64 * 16);
            let hex_parts: Vec<String> = chunk.iter().map(|b| format!("{b:02X}")).collect();
            let ascii: String = chunk
                .iter()
                .map(|&b| {
                    if (0x20..=0x7E).contains(&b) {
                        b as char
                    } else {
                        '.'
                    }
                })
                .collect();
            HexRow {
                offset: row_offset,
                offset_hex: format!("{row_offset:08X}"),
                hex: hex_parts.join(" "),
                ascii,
                bytes: chunk.to_vec(),
            }
        })
        .collect()
}

/// Compare files by byte size and SHA-256 digest.
pub fn compare_files(paths: &[PathBuf]) -> KitResult<Vec<FileHashInfo>> {
    if paths.len() < 2 {
        return Err(KitError::InvalidInput(
            "file-compare requires at least 2 file paths".to_string(),
        ));
    }
    for p in paths {
        ensure_existing_file(p)?;
    }

    paths
        .par_iter()
        .map(|p| hash_file_info(p))
        .collect::<KitResult<Vec<_>>>()
}

/// Scan files/directories recursively and group exact duplicates by size then SHA-256.
pub fn find_duplicates(
    paths: &[PathBuf],
    min_size: u64,
) -> KitResult<(usize, Vec<DuplicateGroup>)> {
    let all_files = collect_all_files(paths)?;
    let scanned_files = all_files.len();

    // Group by byte size first to avoid hashing uniquely sized files
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for path in all_files {
        let size = std::fs::metadata(&path)?.len();
        if size >= min_size {
            by_size.entry(size).or_default().push(path);
        }
    }

    let candidates: Vec<(u64, PathBuf)> = by_size
        .into_iter()
        .filter(|(_, group)| group.len() >= 2)
        .flat_map(|(size, group)| group.into_iter().map(move |p| (size, p)))
        .collect();

    let hashed: Vec<(u64, String, String)> = candidates
        .par_iter()
        .map(|(size, path)| {
            let sha = sha256_file(path)?;
            Ok((*size, sha, path.display().to_string()))
        })
        .collect::<KitResult<Vec<_>>>()?;

    let mut by_hash: BTreeMap<(u64, String), Vec<String>> = BTreeMap::new();
    for (size, sha, path_str) in hashed {
        by_hash.entry((size, sha)).or_default().push(path_str);
    }

    let mut groups: Vec<DuplicateGroup> = by_hash
        .into_iter()
        .filter(|(_, files)| files.len() >= 2)
        .map(|((byte_size, sha256), mut files)| {
            files.sort();
            let wasted_bytes = byte_size * (files.len() as u64 - 1);
            DuplicateGroup {
                sha256,
                byte_size,
                wasted_bytes,
                files,
            }
        })
        .collect();

    groups.sort_by(|a, b| b.wasted_bytes.cmp(&a.wasted_bytes));
    Ok((scanned_files, groups))
}

/// Preview or apply batch rename rules with conflict detection.
pub fn batch_rename(
    paths: &[PathBuf],
    rules: &RenameRules,
    apply: bool,
) -> KitResult<(Vec<RenameItem>, bool)> {
    if paths.is_empty() {
        return Err(KitError::InvalidInput(
            "batch-rename requires at least one file path".to_string(),
        ));
    }
    for p in paths {
        ensure_existing_file(p)?;
    }

    let source_set: HashSet<PathBuf> = paths.iter().cloned().collect();
    let mut target_counts: HashMap<PathBuf, usize> = HashMap::new();
    let mut planned: Vec<(PathBuf, PathBuf, String, String)> = Vec::with_capacity(paths.len());

    for (idx, src) in paths.iter().enumerate() {
        let original_name = src
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .ok_or_else(|| KitError::InvalidInput("Invalid file name".to_string()))?;

        let new_name = apply_rename_rules(src, idx, rules);
        let parent = src.parent().unwrap_or_else(|| Path::new(""));
        let new_path = parent.join(&new_name);

        *target_counts.entry(new_path.clone()).or_insert(0) += 1;
        planned.push((src.clone(), new_path, original_name, new_name));
    }

    let mut has_conflicts = false;
    let mut items = Vec::with_capacity(planned.len());
    for (src, dst, orig_name, new_name) in &planned {
        let mut conflict = None;
        if target_counts.get(dst).copied().unwrap_or(0) > 1 {
            conflict = Some(format!("Duplicate target filename: {}", dst.display()));
        } else if dst != src && dst.exists() && !source_set.contains(dst) {
            conflict = Some(format!("Target already exists on disk: {}", dst.display()));
        }

        if conflict.is_some() {
            has_conflicts = true;
        }
        items.push(RenameItem {
            original_path: src.display().to_string(),
            original_name: orig_name.clone(),
            new_name: new_name.clone(),
            new_path: dst.display().to_string(),
            conflict,
        });
    }

    if apply {
        if has_conflicts {
            return Err(KitError::InvalidInput(
                "Batch rename aborted due to filename conflicts".to_string(),
            ));
        }

        // Two-phase rename prevents collisions when swapping names inside the same batch
        let mut staged: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(planned.len());
        for (idx, (src, dst, _, _)) in planned.iter().enumerate() {
            if src == dst {
                continue;
            }
            let parent = src.parent().unwrap_or_else(|| Path::new(""));
            let temp_name = format!(
                ".rustykit_rename_tmp_{}_{}_{}",
                std::process::id(),
                idx,
                src.file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default()
            );
            let tmp_path = parent.join(temp_name);
            std::fs::rename(src, &tmp_path)?;
            staged.push((tmp_path, dst.clone()));
        }
        for (tmp_path, dst) in staged {
            std::fs::rename(&tmp_path, &dst)?;
        }
    }

    Ok((items, has_conflicts))
}

fn apply_rename_rules(path: &Path, index: usize, rules: &RenameRules) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path.extension().map(|e| e.to_string_lossy().into_owned());

    let mut updated = stem;
    if let Some(ref find) = rules.find {
        if !find.is_empty() {
            let replacement = rules.replace.as_deref().unwrap_or("");
            updated = updated.replace(find, replacement);
        }
    }
    if let Some(ref prefix) = rules.prefix {
        updated = format!("{prefix}{updated}");
    }
    if let Some(ref suffix) = rules.suffix {
        updated = format!("{updated}{suffix}");
    }
    if let Some(start) = rules.numbering_start {
        let num = start + index;
        if let Some(pad) = rules.numbering_pad {
            updated = format!("{updated}_{num:0pad$}");
        } else {
            updated = format!("{updated}_{num}");
        }
    }

    match ext {
        Some(e) if !e.is_empty() => format!("{updated}.{e}"),
        _ => updated,
    }
}

fn execute_zip_tool(params: &Value) -> KitResult<Value> {
    let path_str = require_str(params, "path")?;
    let path = Path::new(path_str);

    let action = params.get("action").and_then(|v| v.as_str());
    let output_dir = params.get("output_dir").and_then(|v| v.as_str());

    if action == Some("extract") || (action.is_none() && output_dir.is_some()) {
        let out_str = output_dir.ok_or_else(|| {
            KitError::InvalidInput("Extracting a ZIP archive requires 'output_dir'".to_string())
        })?;
        let selected: Option<Vec<String>> = params
            .get("selected")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            });
        let extracted = extract_zip(path, Path::new(out_str), selected.as_deref())?;
        return Ok(json!({
            "action": "extract",
            "path": path_str,
            "output_dir": out_str,
            "extracted_count": extracted.len(),
            "extracted_files": extracted,
        }));
    }

    let entries = list_zip(path)?;
    let total_size: u64 = entries.iter().map(|e| e.size).sum();
    let total_compressed_size: u64 = entries.iter().map(|e| e.compressed_size).sum();

    Ok(json!({
        "action": "list",
        "path": path_str,
        "entry_count": entries.len(),
        "total_size": total_size,
        "total_compressed_size": total_compressed_size,
        "entries": entries,
    }))
}

fn execute_zip_create(params: &Value) -> KitResult<Value> {
    let paths = parse_paths_array(params, "paths")?;
    let output_path_buf = if let Some(p) = params
        .get("output_path")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        PathBuf::from(p)
    } else {
        let first = &paths[0];
        let parent = first.parent().unwrap_or_else(|| Path::new("."));
        let stem = first
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "archive".to_string());
        parent.join(format!("{stem}_archive.zip"))
    };
    let output_path_str = output_path_buf.to_string_lossy().into_owned();
    let (entry_count, uncompressed_bytes, compressed_bytes) =
        create_zip(&paths, &output_path_buf)?;

    Ok(json!({
        "output_path": output_path_str,
        "entry_count": entry_count,
        "uncompressed_bytes": uncompressed_bytes,
        "compressed_bytes": compressed_bytes,
    }))
}

fn execute_hex_viewer(params: &Value) -> KitResult<Value> {
    let offset = params.get("offset").and_then(|v| v.as_u64()).unwrap_or(0);
    let length = params
        .get("length")
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
        .unwrap_or(1024);

    if let Some(path_str) = params.get("path").and_then(|v| v.as_str()) {
        let (total_size, rows) = hex_dump_file(Path::new(path_str), offset, length)?;
        let dump_text = rows
            .iter()
            .map(|r| format!("{}: {:<47}  {}", r.offset_hex, r.hex, r.ascii))
            .collect::<Vec<_>>()
            .join("\n");
        return Ok(json!({
            "path": path_str,
            "offset": offset,
            "length": length,
            "total_size": total_size,
            "row_count": rows.len(),
            "rows": rows,
            "dump": dump_text,
        }));
    }

    if let Some(text) = params.get("text").and_then(|v| v.as_str()) {
        let bytes = text.as_bytes();
        let start = (offset as usize).min(bytes.len());
        let end = start.saturating_add(length).min(bytes.len());
        let rows = format_hex_rows(&bytes[start..end], offset);
        return Ok(json!({
            "offset": offset,
            "length": length,
            "total_size": bytes.len(),
            "row_count": rows.len(),
            "rows": rows,
        }));
    }

    Err(KitError::InvalidInput(
        "hex-viewer requires 'path' or 'text'".to_string(),
    ))
}

fn execute_file_compare(params: &Value) -> KitResult<Value> {
    let paths = parse_paths_array(params, "paths")?;
    let files = compare_files(&paths)?;

    let mut groups_map: BTreeMap<String, (u64, Vec<String>)> = BTreeMap::new();
    for f in &files {
        groups_map
            .entry(f.sha256.clone())
            .or_insert_with(|| (f.byte_size, Vec::new()))
            .1
            .push(f.path.clone());
    }

    let unique_hashes = groups_map.len();
    let all_identical = unique_hashes == 1;
    let groups: Vec<Value> = groups_map
        .into_iter()
        .map(|(sha256, (byte_size, paths))| {
            json!({
                "sha256": sha256,
                "byte_size": byte_size,
                "paths": paths,
            })
        })
        .collect();

    Ok(json!({
        "file_count": files.len(),
        "all_identical": all_identical,
        "unique_hashes": unique_hashes,
        "files": files,
        "groups": groups,
    }))
}

fn execute_duplicate_files(params: &Value) -> KitResult<Value> {
    let paths = parse_one_or_many_paths(params)?;
    let min_size = params.get("min_size").and_then(|v| v.as_u64()).unwrap_or(0);
    let (scanned_files, groups) = find_duplicates(&paths, min_size)?;

    let total_duplicate_files: usize = groups.iter().map(|g| g.files.len()).sum();
    let total_wasted_bytes: u64 = groups.iter().map(|g| g.wasted_bytes).sum();

    Ok(json!({
        "scanned_files": scanned_files,
        "group_count": groups.len(),
        "total_duplicate_files": total_duplicate_files,
        "total_wasted_bytes": total_wasted_bytes,
        "duplicate_groups": groups,
    }))
}

fn execute_batch_rename(params: &Value) -> KitResult<Value> {
    let paths = parse_paths_array(params, "paths")?;
    let apply = params
        .get("apply")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let rules = RenameRules {
        prefix: params
            .get("prefix")
            .and_then(|v| v.as_str())
            .map(String::from),
        suffix: params
            .get("suffix")
            .and_then(|v| v.as_str())
            .map(String::from),
        find: params
            .get("find")
            .and_then(|v| v.as_str())
            .map(String::from),
        replace: params
            .get("replace")
            .and_then(|v| v.as_str())
            .map(String::from),
        numbering_start: params
            .get("numbering_start")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize),
        numbering_pad: params
            .get("numbering_pad")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize),
    };

    let (items, has_conflicts) = batch_rename(&paths, &rules, apply)?;
    Ok(json!({
        "applied": apply,
        "has_conflicts": has_conflicts,
        "count": items.len(),
        "items": items,
    }))
}

fn execute_file_size_analyzer(params: &Value) -> KitResult<Value> {
    let inputs = parse_one_or_many_paths(params)?;
    let mut dir_count = 0usize;
    let mut file_paths = Vec::new();
    let mut seen = HashSet::new();

    for target in &inputs {
        if !target.exists() {
            return Err(KitError::InvalidInput(format!(
                "Path does not exist: {}",
                target.display()
            )));
        }
        if target.is_dir() {
            for entry in WalkDir::new(target).into_iter().filter_map(Result::ok) {
                let p = entry.path();
                if p.is_dir() {
                    dir_count += 1;
                } else if p.is_file() && seen.insert(p.to_path_buf()) {
                    file_paths.push(p.to_path_buf());
                }
            }
        } else if target.is_file() && seen.insert(target.to_path_buf()) {
            file_paths.push(target.to_path_buf());
        }
    }
    file_paths.sort();

    let hashed_infos: Vec<FileHashInfo> = file_paths
        .par_iter()
        .map(|p| hash_file_info(p))
        .collect::<KitResult<Vec<_>>>()?;

    let total_bytes: u64 = hashed_infos.iter().map(|f| f.byte_size).sum();
    let mut ext_map: BTreeMap<String, (usize, u64)> = BTreeMap::new();
    let mut files_json = Vec::with_capacity(hashed_infos.len());

    for info in &hashed_infos {
        let ext = Path::new(&info.path)
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .unwrap_or_else(|| "(none)".to_string());
        let entry = ext_map.entry(ext.clone()).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += info.byte_size;

        files_json.push(json!({
            "path": info.path,
            "name": info.name,
            "extension": ext,
            "byte_size": info.byte_size,
            "kb": (info.byte_size as f64 / 1024.0 * 100.0).round() / 100.0,
            "sha256": info.sha256,
        }));
    }

    let mut extensions_breakdown: Vec<ExtensionStats> = ext_map
        .into_iter()
        .map(|(extension, (count, bytes))| {
            let percentage = if total_bytes > 0 {
                (bytes as f64 / total_bytes as f64 * 10000.0).round() / 100.0
            } else {
                0.0
            };
            ExtensionStats {
                extension,
                count,
                total_bytes: bytes,
                percentage,
            }
        })
        .collect();
    extensions_breakdown.sort_by(|a, b| b.total_bytes.cmp(&a.total_bytes));

    Ok(json!({
        "file_count": hashed_infos.len(),
        "dir_count": dir_count,
        "total_bytes": total_bytes,
        "total_kb": (total_bytes as f64 / 1024.0 * 100.0).round() / 100.0,
        "total_mb": (total_bytes as f64 / (1024.0 * 1024.0) * 1000.0).round() / 1000.0,
        "extensions_breakdown": extensions_breakdown,
        "files": files_json,
    }))
}

fn hash_file_info(path: &Path) -> KitResult<FileHashInfo> {
    let byte_size = std::fs::metadata(path)?.len();
    let sha256 = sha256_file(path)?;
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    Ok(FileHashInfo {
        path: path.display().to_string(),
        name,
        byte_size,
        sha256,
    })
}

fn sha256_file(path: &Path) -> KitResult<String> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 16384];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn collect_all_files(paths: &[PathBuf]) -> KitResult<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for target in paths {
        if !target.exists() {
            return Err(KitError::InvalidInput(format!(
                "Path does not exist: {}",
                target.display()
            )));
        }
        if target.is_file() {
            if seen.insert(target.clone()) {
                out.push(target.clone());
            }
        } else if target.is_dir() {
            for entry in WalkDir::new(target).into_iter().filter_map(Result::ok) {
                let p = entry.path();
                if p.is_file() && seen.insert(p.to_path_buf()) {
                    out.push(p.to_path_buf());
                }
            }
        }
    }
    out.sort();
    Ok(out)
}

fn ensure_existing_file(path: &Path) -> KitResult<()> {
    if !path.exists() {
        return Err(KitError::InvalidInput(format!(
            "File does not exist: {}",
            path.display()
        )));
    }
    if path.is_dir() {
        return Err(KitError::InvalidInput(format!(
            "Expected a file but got directory: {}",
            path.display()
        )));
    }
    Ok(())
}

fn require_str<'a>(params: &'a Value, key: &str) -> KitResult<&'a str> {
    params
        .get(key)
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| KitError::InvalidInput(format!("Missing required string parameter '{key}'")))
}

fn parse_paths_array(params: &Value, key: &str) -> KitResult<Vec<PathBuf>> {
    let arr = params
        .get(key)
        .and_then(|v| v.as_array())
        .ok_or_else(|| KitError::InvalidInput(format!("Missing required array parameter '{key}'")))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item.as_str().ok_or_else(|| {
            KitError::InvalidInput(format!("Each element in '{key}' must be a string"))
        })?;
        out.push(PathBuf::from(s));
    }
    Ok(out)
}

fn parse_one_or_many_paths(params: &Value) -> KitResult<Vec<PathBuf>> {
    let mut out = Vec::new();
    if let Some(p) = params.get("path").and_then(|v| v.as_str()) {
        out.push(PathBuf::from(p));
    }
    if let Some(arr) = params.get("paths").and_then(|v| v.as_array()) {
        for item in arr {
            let s = item.as_str().ok_or_else(|| {
                KitError::InvalidInput("Each element in 'paths' must be a string".to_string())
            })?;
            out.push(PathBuf::from(s));
        }
    }
    if out.is_empty() {
        return Err(KitError::InvalidInput(
            "Expected 'path' or 'paths' parameter".to_string(),
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_create_list_and_safe_extract() {
        let dir = tempfile::tempdir().unwrap();
        let f1 = dir.path().join("alpha.txt");
        let sub = dir.path().join("nested");
        std::fs::create_dir_all(&sub).unwrap();
        let f2 = sub.join("beta.txt");
        std::fs::write(&f1, b"Hello Alpha").unwrap();
        std::fs::write(&f2, b"Hello Beta").unwrap();

        let zip_path = dir.path().join("out.zip");
        let created = execute(
            "zip-create",
            json!({
                "paths": [f1.to_string_lossy(), sub.to_string_lossy()],
                "output_path": zip_path.to_string_lossy(),
            }),
        )
        .unwrap();
        assert_eq!(created["entry_count"], 2);
        assert!(zip_path.exists());

        let listed = execute(
            "zip-browser",
            json!({ "path": zip_path.to_string_lossy() }),
        )
        .unwrap();
        assert_eq!(listed["entry_count"], 2);

        let extract_dir = dir.path().join("extracted");
        let extracted = execute(
            "zip-tool",
            json!({
                "path": zip_path.to_string_lossy(),
                "output_dir": extract_dir.to_string_lossy(),
            }),
        )
        .unwrap();
        assert_eq!(extracted["extracted_count"], 2);
        assert_eq!(
            std::fs::read_to_string(extract_dir.join("alpha.txt")).unwrap(),
            "Hello Alpha"
        );
        assert_eq!(
            std::fs::read_to_string(extract_dir.join("nested").join("beta.txt")).unwrap(),
            "Hello Beta"
        );
    }

    #[test]
    fn zip_slip_traversal_is_blocked() {
        let dir = tempfile::tempdir().unwrap();
        let evil_zip = dir.path().join("evil.zip");
        {
            let file = File::create(&evil_zip).unwrap();
            let mut writer = ZipWriter::new(file);
            writer
                .start_file("../../escape.txt", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"pwned").unwrap();
            writer.finish().unwrap();
        }

        let extract_dir = dir.path().join("safe_out");
        let err = execute(
            "zip-tool",
            json!({
                "path": evil_zip.to_string_lossy(),
                "output_dir": extract_dir.to_string_lossy(),
            }),
        )
        .unwrap_err();
        assert!(matches!(err, KitError::InvalidInput(_)));
        assert!(!dir.path().join("escape.txt").exists());
    }

    #[test]
    fn hex_viewer_reads_offset_and_length() {
        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("data.bin");
        std::fs::write(&file_path, b"0123456789ABCDEFHello\x00World!").unwrap();

        let res = execute(
            "hex-viewer",
            json!({
                "path": file_path.to_string_lossy(),
                "offset": 16,
                "length": 12,
            }),
        )
        .unwrap();
        assert_eq!(res["total_size"], 28);
        assert_eq!(res["row_count"], 1);
        assert_eq!(res["rows"][0]["offset_hex"], "00000010");
        assert_eq!(res["rows"][0]["ascii"], "Hello.World!");
    }

    #[test]
    fn file_compare_and_duplicate_files() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        let sub = dir.path().join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        let c = sub.join("c.txt");
        let d = sub.join("unique.txt");

        std::fs::write(&a, b"identical payload").unwrap();
        std::fs::write(&b, b"identical payload").unwrap();
        std::fs::write(&c, b"identical payload").unwrap();
        std::fs::write(&d, b"different payload").unwrap();

        let cmp_same = execute(
            "file-compare",
            json!({ "paths": [a.to_string_lossy(), b.to_string_lossy()] }),
        )
        .unwrap();
        assert_eq!(cmp_same["all_identical"], true);

        let cmp_diff = execute(
            "file-compare",
            json!({ "paths": [a.to_string_lossy(), d.to_string_lossy()] }),
        )
        .unwrap();
        assert_eq!(cmp_diff["all_identical"], false);
        assert_eq!(cmp_diff["unique_hashes"], 2);

        let dups = execute(
            "duplicate-files",
            json!({ "path": dir.path().to_string_lossy() }),
        )
        .unwrap();
        assert_eq!(dups["scanned_files"], 4);
        assert_eq!(dups["group_count"], 1);
        assert_eq!(dups["total_duplicate_files"], 3);
        assert_eq!(dups["total_wasted_bytes"], 34);
    }

    #[test]
    fn batch_rename_preview_conflict_and_apply() {
        let dir = tempfile::tempdir().unwrap();
        let f1 = dir.path().join("old_one.txt");
        let f2 = dir.path().join("old_two.txt");
        std::fs::write(&f1, b"1").unwrap();
        std::fs::write(&f2, b"2").unwrap();

        // Preview mode does not modify files
        let preview = execute(
            "batch-rename",
            json!({
                "paths": [f1.to_string_lossy(), f2.to_string_lossy()],
                "prefix": "pre_",
                "find": "old_",
                "replace": "new_",
                "numbering_start": 1,
                "apply": false,
            }),
        )
        .unwrap();
        assert_eq!(preview["applied"], false);
        assert_eq!(preview["has_conflicts"], false);
        assert_eq!(preview["items"][0]["new_name"], "pre_new_one_1.txt");
        assert_eq!(preview["items"][1]["new_name"], "pre_new_two_2.txt");
        assert!(f1.exists());

        // Conflict detection when two inputs collide onto same target
        let dup_conflict = execute(
            "batch-rename",
            json!({
                "paths": [f1.to_string_lossy(), f2.to_string_lossy()],
                "find": "two",
                "replace": "one",
                "apply": false,
            }),
        )
        .unwrap();
        assert_eq!(dup_conflict["has_conflicts"], true);
        let err_dup = execute(
            "batch-rename",
            json!({
                "paths": [f1.to_string_lossy(), f2.to_string_lossy()],
                "find": "two",
                "replace": "one",
                "apply": true,
            }),
        )
        .unwrap_err();
        assert!(matches!(err_dup, KitError::InvalidInput(_)));

        let existing_blocker = dir.path().join("pre_new_one_1.txt");
        std::fs::write(&existing_blocker, b"blocker").unwrap();
        let err = execute(
            "batch-rename",
            json!({
                "paths": [f1.to_string_lossy(), f2.to_string_lossy()],
                "prefix": "pre_",
                "find": "old_",
                "replace": "new_",
                "numbering_start": 1,
                "apply": true,
            }),
        )
        .unwrap_err();
        assert!(matches!(err, KitError::InvalidInput(_)));
        std::fs::remove_file(&existing_blocker).unwrap();

        // Apply cleanly
        let applied = execute(
            "batch-rename",
            json!({
                "paths": [f1.to_string_lossy(), f2.to_string_lossy()],
                "prefix": "pre_",
                "find": "old_",
                "replace": "new_",
                "numbering_start": 1,
                "apply": true,
            }),
        )
        .unwrap();
        assert_eq!(applied["applied"], true);
        assert!(!f1.exists());
        assert!(dir.path().join("pre_new_one_1.txt").exists());
        assert!(dir.path().join("pre_new_two_2.txt").exists());
    }

    #[test]
    fn file_size_analyzer_breaks_down_extensions() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.json"), b"{}").unwrap();
        std::fs::write(dir.path().join("b.json"), b"{\"x\":1}").unwrap();
        std::fs::write(dir.path().join("c.txt"), b"hello world!").unwrap();

        let res = execute(
            "file-size-analyzer",
            json!({ "path": dir.path().to_string_lossy() }),
        )
        .unwrap();
        assert_eq!(res["file_count"], 3);
        assert_eq!(res["total_bytes"], 21);
        let breakdown = res["extensions_breakdown"].as_array().unwrap();
        assert_eq!(breakdown.len(), 2);
    }
}
