import { formatBytes, isImagePath } from "./categories";
import { assetUrl } from "./tauri";

export interface BinaryArtifact {
  filename: string;
  ext: string;
  mimeType: string;
  base64?: string;
  sourcePath?: string;
  byteSize?: number;
  subtitle?: string;
  diskPath?: string;
  previewSrc?: string;
}

export interface MetricPill {
  label: string;
  value: string;
  tone?: "accent" | "success" | "neutral";
}

export interface TableView {
  columns: string[];
  rows: Record<string, string>[];
  totalRows?: number;
}

export function estimateBase64Bytes(b64: string): number {
  const clean = b64.includes(";base64,") ? b64.split(";base64,")[1] : b64;
  return Math.floor((clean.length * 3) / 4);
}

export function stripDataUriPrefix(raw: string): string {
  const idx = raw.indexOf(";base64,");
  return idx >= 0 ? raw.slice(idx + 8) : raw;
}

export function mimeForExt(ext: string): string {
  switch (ext.toLowerCase()) {
    case "pdf": return "application/pdf";
    case "png": return "image/png";
    case "jpg":
    case "jpeg": return "image/jpeg";
    case "webp": return "image/webp";
    case "gif": return "image/gif";
    case "svg": return "image/svg+xml";
    case "ico": return "image/x-icon";
    case "wav": return "audio/wav";
    case "mp3": return "audio/mpeg";
    case "ogg": return "audio/ogg";
    case "flac": return "audio/flac";
    case "m4a": return "audio/mp4";
    case "mp4": return "video/mp4";
    case "webm": return "video/webm";
    case "zip": return "application/zip";
    default: return "application/octet-stream";
  }
}

export function extFromFilename(name: string, fallback = "bin"): string {
  const dot = name.lastIndexOf(".");
  if (dot >= 0 && dot < name.length - 1) return name.slice(dot + 1).toLowerCase();
  return fallback;
}

export function base64ToBytes(b64: string): Uint8Array {
  const bin = atob(stripDataUriPrefix(b64));
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

export function triggerBrowserBlobDownload(bytes: Uint8Array, filename: string, mimeType: string) {
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  const blob = new Blob([copy], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

export function sanitizeJsonForDisplay(value: unknown): unknown {
  if (typeof value === "string") {
    if (
      value.length > 260 &&
      (/^[A-Za-z0-9+/=\s]+$/.test(value.slice(0, 120)) || value.startsWith("data:"))
    ) {
      return `[binary data · ${formatBytes(estimateBase64Bytes(value))}]`;
    }
    return value;
  }
  if (Array.isArray(value)) return value.map(sanitizeJsonForDisplay);
  if (value && typeof value === "object") {
    const out: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(value as Record<string, unknown>)) {
      if (k.includes("base64") && typeof v === "string" && v.length > 100) {
        out[k] = `[base64 · ${formatBytes(estimateBase64Bytes(v))}]`;
      } else {
        out[k] = sanitizeJsonForDisplay(v);
      }
    }
    return out;
  }
  return value;
}

function previewFrom(
  mime: string,
  base64: unknown,
  sourcePath: string | undefined
): string | undefined {
  if (!mime.startsWith("image/")) return undefined;
  if (typeof base64 === "string" && base64) {
    const clean = stripDataUriPrefix(base64);
    return `data:${mime};base64,${clean}`;
  }
  return sourcePath ? assetUrl(sourcePath) : undefined;
}

function artifactSource(
  obj: Record<string, unknown>
): { sourcePath?: string; base64?: string } {
  const sourcePath =
    (typeof obj.path === "string" && obj.path) ||
    (typeof obj.output_path === "string" && obj.output_path) ||
    undefined;
  const base64 = typeof obj.base64 === "string" ? obj.base64 : undefined;
  return { sourcePath, base64 };
}

export function extractMultiFileArtifacts(
  result: Record<string, unknown>,
  toolSlug: string
): BinaryArtifact[] {
  const items: BinaryArtifact[] = [];

  if (Array.isArray(result.parts)) {
    result.parts.forEach((raw, idx) => {
      if (!raw || typeof raw !== "object") return;
      const p = raw as Record<string, unknown>;
      const { sourcePath, base64 } = artifactSource(p);
      if (!base64 && !sourcePath) return;
      const filename =
        typeof p.filename === "string" ? p.filename : `${toolSlug}_part_${idx + 1}.pdf`;
      const ext = extFromFilename(filename, "pdf");
      const pages =
        typeof p.page_count === "number"
          ? `${p.page_count} ${p.page_count === 1 ? "page" : "pages"}`
          : undefined;
      const size =
        typeof p.byte_size === "number"
          ? p.byte_size
          : base64
            ? estimateBase64Bytes(base64)
            : undefined;
      items.push({
        filename,
        ext,
        mimeType: mimeForExt(ext),
        base64,
        sourcePath,
        byteSize: size,
        subtitle: [pages, size !== undefined ? formatBytes(size) : undefined]
          .filter(Boolean)
          .join(" · "),
        diskPath: sourcePath,
      });
    });
  }

  if (Array.isArray(result.pages)) {
    result.pages.forEach((raw, idx) => {
      if (!raw || typeof raw !== "object") return;
      const p = raw as Record<string, unknown>;
      const { sourcePath, base64 } = artifactSource(p);
      if (!base64 && !sourcePath) return;
      const ext = typeof p.format === "string" ? p.format.toLowerCase() : "png";
      const pageNum = typeof p.page === "number" ? p.page : idx + 1;
      const mime = typeof p.mime_type === "string" ? p.mime_type : mimeForExt(ext);
      const size =
        typeof p.byte_size === "number"
          ? p.byte_size
          : base64
            ? estimateBase64Bytes(base64)
            : undefined;
      const dims =
        typeof p.width === "number" && typeof p.height === "number"
          ? `${p.width}×${p.height}`
          : undefined;
      items.push({
        filename: `page_${String(pageNum).padStart(3, "0")}.${ext}`,
        ext,
        mimeType: mime,
        base64,
        sourcePath,
        byteSize: size,
        subtitle: [dims, size !== undefined ? formatBytes(size) : undefined]
          .filter(Boolean)
          .join(" · "),
        diskPath: sourcePath,
        previewSrc: previewFrom(mime, base64, sourcePath),
      });
    });
  }

  for (const key of ["images", "frames", "thumbnails", "extracted_files"] as const) {
    const arr = result[key];
    if (!Array.isArray(arr)) continue;
    arr.forEach((raw, idx) => {
      if (!raw || typeof raw !== "object") return;
      const p = raw as Record<string, unknown>;
      const { sourcePath, base64 } = artifactSource(p);
      if (!base64 && !sourcePath) return;
      const ext = typeof p.format === "string" ? p.format.toLowerCase() : "png";
      const mime = typeof p.mime_type === "string" ? p.mime_type : mimeForExt(ext);
      const size =
        typeof p.byte_size === "number"
          ? p.byte_size
          : base64
            ? estimateBase64Bytes(base64)
            : undefined;
      items.push({
        filename: `${key.slice(0, -1)}_${String(idx + 1).padStart(3, "0")}.${ext}`,
        ext,
        mimeType: mime,
        base64,
        sourcePath,
        byteSize: size,
        subtitle: size !== undefined ? formatBytes(size) : undefined,
        diskPath: sourcePath,
        previewSrc: previewFrom(mime, base64, sourcePath),
      });
    });
  }

  return items;
}

export function extractSingleBinaryArtifact(
  result: Record<string, unknown>,
  toolSlug: string
): BinaryArtifact | null {
  if (typeof result.output_base64 === "string" && result.output_base64.length > 0) {
    const ext = typeof result.format === "string" ? result.format.toLowerCase() : "bin";
    const mime = typeof result.mime_type === "string" ? result.mime_type : mimeForExt(ext);
    const size =
      typeof result.byte_size === "number"
        ? result.byte_size
        : estimateBase64Bytes(result.output_base64);
    return {
      filename: `${toolSlug}.${ext}`,
      ext,
      mimeType: mime,
      base64: result.output_base64,
      byteSize: size,
      diskPath: typeof result.output_path === "string" ? result.output_path : undefined,
      previewSrc: mime.startsWith("image/") ? `data:${mime};base64,${result.output_base64}` : undefined,
    };
  }

  if (typeof result.pdf_base64 === "string" && result.pdf_base64.length > 0) {
    const size =
      typeof result.pdf_size_bytes === "number"
        ? result.pdf_size_bytes
        : estimateBase64Bytes(result.pdf_base64);
    return {
      filename: `${toolSlug}.pdf`,
      ext: "pdf",
      mimeType: "application/pdf",
      base64: result.pdf_base64,
      byteSize: size,
      diskPath: typeof result.output_path === "string" ? result.output_path : undefined,
    };
  }

  // Path-only binary results (PDF/media engines writing to a temp or user path):
  // preview + save use convertFileSrc / a Rust copy command instead of base64.
  if (
    typeof result.output_path === "string" &&
    result.output_path.length > 0 &&
    typeof result.mime_type === "string"
  ) {
    const sourcePath = result.output_path;
    const mime = result.mime_type;
    const ext =
      typeof result.format === "string" && result.format
        ? result.format.toLowerCase()
        : extFromFilename(sourcePath, "bin");
    const size =
      typeof result.byte_size === "number"
        ? result.byte_size
        : typeof result.bytes_out === "number"
          ? result.bytes_out
          : undefined;
    return {
      filename: `${toolSlug}.${ext}`,
      ext,
      mimeType: mime,
      sourcePath,
      byteSize: size,
      diskPath: sourcePath,
      previewSrc: previewFrom(mime, undefined, sourcePath),
    };
  }

  const imgB64 =
    (typeof result.png_base64 === "string" && result.png_base64) ||
    (typeof result.png_data_uri === "string" && result.png_data_uri) ||
    (typeof result.data_uri === "string" &&
      result.data_uri.startsWith("data:image") &&
      result.data_uri) ||
    null;

  if (imgB64) {
    const clean = stripDataUriPrefix(imgB64);
    const mime = imgB64.startsWith("data:image/jpeg")
      ? "image/jpeg"
      : imgB64.startsWith("data:image/webp")
        ? "image/webp"
        : "image/png";
    const ext = mime === "image/jpeg" ? "jpg" : mime === "image/webp" ? "webp" : "png";
    return {
      filename: `${toolSlug}.${ext}`,
      ext,
      mimeType: mime,
      base64: clean,
      byteSize: estimateBase64Bytes(clean),
      diskPath: typeof result.output_path === "string" ? result.output_path : undefined,
      previewSrc: `data:${mime};base64,${clean}`,
    };
  }

  return null;
}

export function extractImagePreview(result: Record<string, unknown>): string | null {
  for (const key of [
    "preview_data_uri",
    "data_uri",
    "png_data_uri",
    "data_url",
    "image_data_url",
    "preview_data_url",
  ]) {
    const val = result[key];
    if (typeof val === "string" && val.startsWith("data:image")) return val;
  }
  if (typeof result.png_base64 === "string" && result.png_base64.length > 0) {
    return `data:image/png;base64,${result.png_base64}`;
  }
  if (typeof result.output_path === "string" && isImagePath(result.output_path)) {
    return assetUrl(result.output_path);
  }
  return null;
}

export function extractSvg(result: Record<string, unknown>): string | null {
  if (typeof result.svg === "string" && result.svg.includes("<svg")) return result.svg;
  if (typeof result.output === "string" && result.output.trim().startsWith("<svg")) {
    return result.output;
  }
  return null;
}

export function extractDiskPaths(result: Record<string, unknown>): string[] {
  const out: string[] = [];
  const push = (p: unknown) => {
    if (typeof p === "string" && p.trim() && !out.includes(p)) out.push(p);
  };
  push(result.output_path);
  push(result.output_zip);
  if (Array.isArray(result.output_paths)) result.output_paths.forEach(push);
  if (Array.isArray(result.extracted_files)) {
    for (const f of result.extracted_files) {
      if (typeof f === "string") push(f);
      else if (f && typeof f === "object") push((f as Record<string, unknown>).output_path);
    }
  }
  if (Array.isArray(result.files)) {
    for (const f of result.files) {
      if (typeof f === "string") push(f);
      else if (f && typeof f === "object") {
        const row = f as Record<string, unknown>;
        push(row.output_path);
        push(row.path);
      }
    }
  }
  if (Array.isArray(result.tiles)) {
    for (const tile of result.tiles) {
      if (tile && typeof tile === "object") push((tile as Record<string, unknown>).path);
    }
  }
  return out;
}

const TEXT_KEYS: Record<string, string[]> = {
  html: ["html", "output"],
  css: ["css", "output"],
  md: ["markdown", "output"],
  sql: ["sql", "sql_text", "output"],
  json: ["output", "json", "formatted"],
  svg: ["svg", "output"],
  xml: ["xml", "output"],
  yaml: ["yaml", "output"],
  csv: ["content", "csv", "output"],
  ts: ["output", "code", "typescript"],
  js: ["output", "code"],
  txt: ["output", "text", "content", "base64", "data_uri"],
};

const DEFAULT_TEXT_KEYS = [
  "output",
  "text",
  "content",
  "markdown",
  "html",
  "css",
  "sql",
  "yaml",
  "xml",
  "csv",
  "code",
  "formatted",
  "ascii",
  "token",
  "ciphertext",
  "plaintext",
  "password",
  "url",
  "query",
  "result",
  "body",
  "public_key",
  "private_key_pem",
];

export function extractPrimaryText(
  result: Record<string, unknown>,
  outputExt?: string
): string | null {
  if (outputExt === "txt") {
    for (const key of ["passwords", "passphrases", "pins", "ids", "values", "names", "colors"]) {
      const arr = result[key];
      if (Array.isArray(arr) && arr.length > 0 && arr.every((v) => typeof v === "string")) {
        return arr.join("\n");
      }
    }
  }
  const keys = outputExt ? [...(TEXT_KEYS[outputExt] ?? []), ...DEFAULT_TEXT_KEYS] : DEFAULT_TEXT_KEYS;
  for (const k of keys) {
    const v = result[k];
    if (typeof v !== "string" || v.length === 0) continue;
    if (v.startsWith("data:image") && k !== "data_uri" && k !== "base64") continue;
    if (outputExt === "json") {
      const trimmed = v.trim();
      if ((trimmed.startsWith("{") && trimmed.endsWith("}")) || (trimmed.startsWith("[") && trimmed.endsWith("]"))) {
        try {
          return JSON.stringify(JSON.parse(trimmed), null, 2);
        } catch {
          return v;
        }
      }
    }
    return v;
  }
  return null;
}

const METRIC_KEYS: [string, string][] = [
  ["words", "Words"],
  ["characters", "Characters"],
  ["chars", "Characters"],
  ["lines", "Lines"],
  ["sentences", "Sentences"],
  ["paragraphs", "Paragraphs"],
  ["unique_words", "Unique words"],
  ["reading_seconds", "Reading time"],
  ["count", "Count"],
  ["row_count", "Rows"],
  ["records", "Records"],
  ["entry_count", "Entries"],
  ["frame_count", "Frames"],
  ["thumbnail_count", "Thumbnails"],
  ["part_count", "Parts"],
  ["page_count", "Pages"],
  ["images_optimized", "Images optimized"],
  ["width", "Width"],
  ["height", "Height"],
  ["duration_secs", "Duration"],
  ["channels", "Channels"],
  ["sample_rate", "Sample rate"],
  ["frequency_hz", "Frequency"],
  ["bpm", "BPM"],
  ["passes", "Checks"],
  ["is_prime", "Prime"],
  ["status", "Status"],
  ["elapsed_ms", "Time"],
];

export function extractMetrics(result: Record<string, unknown>): MetricPill[] {
  const pills: MetricPill[] = [];

  const orig =
    (typeof result.original_bytes === "number" && result.original_bytes) ||
    (typeof result.bytes_in === "number" && result.bytes_in) ||
    (typeof result.uncompressed_bytes === "number" && result.uncompressed_bytes) ||
    null;
  const after =
    (typeof result.compressed_bytes === "number" && result.compressed_bytes) ||
    (typeof result.bytes_out === "number" && result.bytes_out) ||
    (typeof result.byte_size === "number" && result.byte_size) ||
    null;

  if (result.already_optimized === true) {
    pills.push({ label: "Status", value: "Already optimized — kept original", tone: "success" });
  } else if (orig && after && orig > 0) {
    const pct = Math.round(((orig - after) / orig) * 100);
    pills.push({
      label: "Size",
      value: `${formatBytes(orig)} → ${formatBytes(after)}`,
      tone: pct > 0 ? "success" : "neutral",
    });
    if (pct !== 0) {
      pills.push({
        label: pct > 0 ? "Saved" : "Change",
        value: pct > 0 ? `${pct}% smaller` : `+${Math.abs(pct)}%`,
        tone: pct > 0 ? "success" : "neutral",
      });
    }
  } else if (after) {
    pills.push({ label: "Size", value: formatBytes(after) });
  }

  for (const [key, label] of METRIC_KEYS) {
    if (pills.length >= 6) break;
    const v = result[key];
    if (typeof v === "number") {
      let value = String(v);
      if (key === "duration_secs") value = `${v.toFixed(2)}s`;
      if (key === "reading_seconds") value = `${Math.max(1, Math.round(v))}s`;
      if (key === "sample_rate") value = `${v.toLocaleString()} Hz`;
      if (key === "frequency_hz") value = `${v.toFixed(0)} Hz`;
      if (key === "elapsed_ms") value = `${v} ms`;
      if (key === "width" || key === "height") value = `${v}px`;
      if (key === "percentile" || key === "percent") value = `${v}%`;
      if (key === "is_prime") value = v ? "Yes" : "No";
      pills.push({ label, value, tone: key === "page_count" || key === "part_count" ? "accent" : "neutral" });
    }
  }

  if (typeof result.images_optimized === "number" && result.images_optimized > 0) {
    pills.push({ label: "Images optimized", value: String(result.images_optimized) });
  }

  return pills;
}

export function humanizeKey(key: string): string {
  return key
    .replace(/_/g, " ")
    .replace(/\b\w/g, (c) => c.toUpperCase())
    .replace(/\bSha(\d+)\b/g, "SHA-$1")
    .replace(/\bMd5\b/g, "MD5")
    .replace(/\bPdf\b/g, "PDF")
    .replace(/\bUrl\b/g, "URL")
    .replace(/\bIso\b/g, "ISO")
    .replace(/\bBmi\b/g, "BMI")
    .replace(/\bRoi\b/g, "ROI")
    .replace(/\bEmi\b/g, "EMI")
    .replace(/\bCtr\b/g, "CTR")
    .replace(/\bCpc\b/g, "CPC")
    .replace(/\bCpm\b/g, "CPM")
    .replace(/\bRoas\b/g, "ROAS");
}

const KV_SKIP = new Set([
  "mode", "format", "mime_type", "output_base64", "pdf_base64", "png_base64",
  "png_data_uri", "preview_data_uri", "data_uri", "svg", "parts", "pages", "images",
  "frames", "thumbnails", "output", "text", "content", "markdown", "html", "css", "sql",
  "yaml", "xml", "csv", "output_path", "output_paths", "byte_size", "original_bytes",
  "compressed_bytes", "bytes_in", "bytes_out", "page_count", "part_count", "width",
  "height", "duration_secs", "channels", "sample_rate", "words", "characters", "chars",
  "lines", "sentences", "paragraphs", "body", "status", "elapsed_ms",
]);

export function extractKeyValueRows(
  result: Record<string, unknown>
): { key: string; label: string; value: string }[] {
  const rows: { key: string; label: string; value: string }[] = [];
  for (const [k, v] of Object.entries(result)) {
    if (KV_SKIP.has(k) || v === null || v === undefined) continue;
    if (typeof v === "string" || typeof v === "number" || typeof v === "boolean") {
      const str = typeof v === "boolean" ? (v ? "Yes" : "No") : String(v);
      if (str.length <= 240) rows.push({ key: k, label: humanizeKey(k), value: str });
    }
  }
  return rows;
}

function cellToString(value: unknown): string {
  if (value === null || value === undefined) return "";
  if (typeof value === "string") return value;
  if (typeof value === "number" || typeof value === "boolean") return String(value);
  const json = JSON.stringify(value);
  return json.length > 120 ? `${json.slice(0, 117)}…` : json;
}

const TABLE_KEYS = [
  "rows", "records", "data", "entries", "files", "fonts", "attachments", "platforms",
  "matches", "duplicates", "phrases", "parts", "pages", "items", "results", "columns",
  "subnets", "schedule", "upcoming", "palette", "colors", "tiles", "names",
];

export function extractTable(result: Record<string, unknown>): TableView | null {
  for (const key of TABLE_KEYS) {
    const arr = result[key];
    if (!Array.isArray(arr) || arr.length === 0) continue;
    if (typeof arr[0] !== "object" || arr[0] === null || Array.isArray(arr[0])) continue;
    const rows = arr.slice(0, 200).map((row) => {
      const obj = row as Record<string, unknown>;
      const out: Record<string, string> = {};
      for (const [k, v] of Object.entries(obj)) {
        if (typeof v === "string" && v.length > 260) continue;
        out[k] = cellToString(v);
      }
      return out;
    });
    const columns = Array.from(new Set(rows.flatMap((r) => Object.keys(r)))).slice(0, 12);
    if (columns.length === 0) continue;
    return { columns, rows, totalRows: arr.length };
  }
  return null;
}
