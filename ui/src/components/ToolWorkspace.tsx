import { useEffect, useMemo, useState } from "react";
import {
  AlertCircle,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Copy,
  Download,
  FileText,
  FolderOpen,
  Image as ImageIcon,
  Play,
  SlidersHorizontal,
  Trash2,
  Upload,
  Waypoints,
} from "lucide-react";
import {
  CATEGORY_META,
  fileBasename,
  formatBytes,
  isImagePath,
} from "../lib/categories";
import {
  assetUrl,
  executeTool,
  isTauriRuntime,
  pickFiles,
  pickSavePath,
  revealInFolder,
  saveBase64File,
  saveBase64FilesToDir,
} from "../lib/tauri";
import { getToolUiSpec } from "../lib/toolSchemas";
import type { StagedInput, ToolDefinition } from "../types/rustykit";

interface ToolWorkspaceProps {
  tool: ToolDefinition;
  staged: StagedInput | null;
  onSendToPipeline: (tool: ToolDefinition, paths: string[]) => void;
}

interface BinaryArtifact {
  filename: string;
  ext: string;
  mimeType: string;
  base64: string;
  byteSize?: number;
  subtitle?: string;
  diskPath?: string;
  previewSrc?: string;
}

interface MetricPill {
  label: string;
  value: string;
  tone?: "accent" | "success" | "neutral";
}

function estimateBase64Bytes(b64: string): number {
  const clean = b64.includes(";base64,") ? b64.split(";base64,")[1] : b64;
  return Math.floor((clean.length * 3) / 4);
}

function stripDataUriPrefix(raw: string): string {
  const idx = raw.indexOf(";base64,");
  return idx >= 0 ? raw.slice(idx + 8) : raw;
}

function mimeForExt(ext: string): string {
  switch (ext.toLowerCase()) {
    case "pdf":
      return "application/pdf";
    case "png":
      return "image/png";
    case "jpg":
    case "jpeg":
      return "image/jpeg";
    case "webp":
      return "image/webp";
    case "gif":
      return "image/gif";
    case "svg":
      return "image/svg+xml";
    case "ico":
      return "image/x-icon";
    case "wav":
      return "audio/wav";
    case "mp3":
      return "audio/mpeg";
    case "ogg":
      return "audio/ogg";
    case "flac":
      return "audio/flac";
    case "m4a":
      return "audio/mp4";
    case "mp4":
      return "video/mp4";
    case "webm":
      return "video/webm";
    case "zip":
      return "application/zip";
    default:
      return "application/octet-stream";
  }
}

function extFromFilename(name: string, fallback = "bin"): string {
  const dot = name.lastIndexOf(".");
  if (dot >= 0 && dot < name.length - 1) return name.slice(dot + 1).toLowerCase();
  return fallback;
}

function triggerBrowserBlobDownload(bytes: Uint8Array, filename: string, mimeType: string) {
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

function base64ToBytes(b64: string): Uint8Array {
  const bin = atob(stripDataUriPrefix(b64));
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

function sanitizeJsonForDisplay(value: unknown): unknown {
  if (typeof value === "string") {
    if (value.length > 260 && (/^[A-Za-z0-9+/=\s]+$/.test(value.slice(0, 120)) || value.startsWith("data:"))) {
      return `[binary data · ${formatBytes(estimateBase64Bytes(value))}]`;
    }
    return value;
  }
  if (Array.isArray(value)) {
    return value.map(sanitizeJsonForDisplay);
  }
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

function extractMultiFileArtifacts(result: Record<string, unknown>, toolSlug: string): BinaryArtifact[] {
  const items: BinaryArtifact[] = [];

  // pdf-split: parts: [{ filename, page_count, byte_size, path, base64 }]
  if (Array.isArray(result.parts)) {
    result.parts.forEach((raw, idx) => {
      if (!raw || typeof raw !== "object") return;
      const p = raw as Record<string, unknown>;
      if (typeof p.base64 !== "string") return;
      const filename = typeof p.filename === "string" ? p.filename : `${toolSlug}_part_${idx + 1}.pdf`;
      const ext = extFromFilename(filename, "pdf");
      const pages = typeof p.page_count === "number" ? `${p.page_count} ${p.page_count === 1 ? "page" : "pages"}` : undefined;
      const size = typeof p.byte_size === "number" ? p.byte_size : estimateBase64Bytes(p.base64);
      items.push({
        filename,
        ext,
        mimeType: mimeForExt(ext),
        base64: p.base64,
        byteSize: size,
        subtitle: [pages, formatBytes(size)].filter(Boolean).join(" · "),
        diskPath: typeof p.path === "string" ? p.path : undefined,
      });
    });
  }

  // pdf-to-images / pdf-to-png / jpg / webp: pages: [{ page, format, mime_type, width, height, byte_size, path, base64 }]
  if (Array.isArray(result.pages)) {
    result.pages.forEach((raw, idx) => {
      if (!raw || typeof raw !== "object") return;
      const p = raw as Record<string, unknown>;
      if (typeof p.base64 !== "string") return;
      const ext = typeof p.format === "string" ? p.format.toLowerCase() : "png";
      const pageNum = typeof p.page === "number" ? p.page : idx + 1;
      const mime = typeof p.mime_type === "string" ? p.mime_type : mimeForExt(ext);
      const size = typeof p.byte_size === "number" ? p.byte_size : estimateBase64Bytes(p.base64);
      const dims = typeof p.width === "number" && typeof p.height === "number" ? `${p.width}×${p.height}` : undefined;
      items.push({
        filename: `page_${String(pageNum).padStart(3, "0")}.${ext}`,
        ext,
        mimeType: mime,
        base64: p.base64,
        byteSize: size,
        subtitle: [dims, formatBytes(size)].filter(Boolean).join(" · "),
        diskPath: typeof p.path === "string" ? p.path : undefined,
        previewSrc: `data:${mime};base64,${p.base64}`,
      });
    });
  }

  // pdf-images / video-frames / video-thumbnails
  for (const key of ["images", "frames", "thumbnails"] as const) {
    const arr = result[key];
    if (!Array.isArray(arr)) continue;
    arr.forEach((raw, idx) => {
      if (!raw || typeof raw !== "object") return;
      const p = raw as Record<string, unknown>;
      if (typeof p.base64 !== "string") return;
      const ext = typeof p.format === "string" ? p.format.toLowerCase() : "png";
      const mime = mimeForExt(ext);
      const size = typeof p.byte_size === "number" ? p.byte_size : estimateBase64Bytes(p.base64);
      items.push({
        filename: `${key.slice(0, -1)}_${String(idx + 1).padStart(3, "0")}.${ext}`,
        ext,
        mimeType: mime,
        base64: p.base64,
        byteSize: size,
        subtitle: formatBytes(size),
        diskPath: typeof p.path === "string" ? p.path : undefined,
        previewSrc: `data:${mime};base64,${p.base64}`,
      });
    });
  }

  return items;
}

function extractSingleBinaryArtifact(
  result: Record<string, unknown>,
  toolSlug: string
): BinaryArtifact | null {
  // 1. Standard engine-pdf / engine-media output_base64
  if (typeof result.output_base64 === "string" && result.output_base64.length > 0) {
    const ext = typeof result.format === "string" ? result.format.toLowerCase() : "bin";
    const mime = typeof result.mime_type === "string" ? result.mime_type : mimeForExt(ext);
    const size = typeof result.byte_size === "number" ? result.byte_size : estimateBase64Bytes(result.output_base64);
    const isImg = mime.startsWith("image/");
    return {
      filename: `${toolSlug}.${ext}`,
      ext,
      mimeType: mime,
      base64: result.output_base64,
      byteSize: size,
      diskPath: typeof result.output_path === "string" ? result.output_path : undefined,
      previewSrc: isImg ? `data:${mime};base64,${result.output_base64}` : undefined,
    };
  }

  // 2. CAD pdf_base64
  if (typeof result.pdf_base64 === "string" && result.pdf_base64.length > 0) {
    const size = typeof result.pdf_size_bytes === "number" ? result.pdf_size_bytes : estimateBase64Bytes(result.pdf_base64);
    return {
      filename: `${toolSlug}.pdf`,
      ext: "pdf",
      mimeType: "application/pdf",
      base64: result.pdf_base64,
      byteSize: size,
      diskPath: typeof result.output_path === "string" ? result.output_path : undefined,
    };
  }

  // 3. Barcodes / CAD / Image png_base64 or data_uri
  const imgB64 =
    (typeof result.png_base64 === "string" && result.png_base64) ||
    (typeof result.png_data_uri === "string" && result.png_data_uri) ||
    (typeof result.data_uri === "string" && result.data_uri.startsWith("data:image") && result.data_uri) ||
    null;
  if (imgB64) {
    const clean = stripDataUriPrefix(imgB64);
    const mime = imgB64.startsWith("data:image/jpeg") ? "image/jpeg" : imgB64.startsWith("data:image/webp") ? "image/webp" : "image/png";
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

function extractImagePreview(result: Record<string, unknown>): string | null {
  for (const key of ["preview_data_uri", "data_uri", "png_data_uri", "data_url", "image_data_url", "preview_data_url"]) {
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

function extractSvg(result: Record<string, unknown>): string | null {
  if (typeof result.svg === "string" && result.svg.includes("<svg")) return result.svg;
  if (typeof result.output === "string" && result.output.trim().startsWith("<svg")) return result.output;
  return null;
}

function extractDiskPaths(result: Record<string, unknown>): string[] {
  const out: string[] = [];
  const push = (p: unknown) => {
    if (typeof p === "string" && p.trim() && !out.includes(p)) out.push(p);
  };
  push(result.output_path);
  push(result.output_zip);
  if (Array.isArray(result.output_paths)) result.output_paths.forEach(push);
  if (Array.isArray(result.extracted_files)) result.extracted_files.forEach(push);
  if (Array.isArray(result.files)) {
    for (const f of result.files) {
      if (f && typeof f === "object") {
        push((f as Record<string, unknown>).output_path);
      }
    }
  }
  return out;
}

function extractPrimaryText(result: Record<string, unknown>): string | null {
  const keys = [
    "output",
    "ciphertext",
    "plaintext",
    "password",
    "passphrase",
    "secret",
    "token",
    "markdown",
    "html",
    "css",
    "text",
    "content",
    "dump",
    "ascii",
    "formatted",
    "private_key_pem",
    "public_key",
    "code",
  ];
  for (const k of keys) {
    const v = result[k];
    if (typeof v === "string" && v.length > 0 && !v.startsWith("data:image")) {
      return v;
    }
  }
  return null;
}

function extractMetrics(result: Record<string, unknown>): MetricPill[] {
  const pills: MetricPill[] = [];

  // Compression comparison (PDF / Image / Archive)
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
    pills.push({
      label: "Status",
      value: "Already optimized — kept original",
      tone: "success",
    });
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
  if (typeof result.images_optimized === "number" && result.images_optimized > 0) {
    pills.push({
      label: "Images optimized",
      value: String(result.images_optimized),
    });
  }

  if (typeof result.page_count === "number") {
    pills.push({ label: "Pages", value: String(result.page_count) });
  }
  if (typeof result.part_count === "number") {
    pills.push({ label: "Split Files", value: String(result.part_count), tone: "accent" });
  }
  if (typeof result.width === "number" && typeof result.height === "number") {
    pills.push({ label: "Dimensions", value: `${result.width} × ${result.height}` });
  }
  if (typeof result.duration_secs === "number") {
    pills.push({ label: "Duration", value: `${result.duration_secs.toFixed(2)}s` });
  }
  if (typeof result.entry_count === "number") {
    pills.push({ label: "Entries", value: String(result.entry_count) });
  }
  if (typeof result.count === "number" && pills.length < 4) {
    pills.push({ label: "Count", value: String(result.count) });
  }
  return pills;
}

function humanizeKey(key: string): string {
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
    .replace(/\bEmi\b/g, "EMI");
}

function extractKeyValueRows(result: Record<string, unknown>): { key: string; label: string; value: string }[] {
  const skip = new Set([
    "mode",
    "format",
    "mime_type",
    "output_base64",
    "pdf_base64",
    "png_base64",
    "png_data_uri",
    "preview_data_uri",
    "data_uri",
    "svg",
    "parts",
    "pages",
    "images",
    "frames",
    "thumbnails",
    "output",
    "text",
    "content",
    "markdown",
    "html",
    "css",
    "dump",
    "ascii",
    "output_path",
    "output_paths",
    "byte_size",
    "original_bytes",
    "compressed_bytes",
    "bytes_in",
    "bytes_out",
    "page_count",
    "part_count",
    "width",
    "height",
  ]);
  const rows: { key: string; label: string; value: string }[] = [];
  for (const [k, v] of Object.entries(result)) {
    if (skip.has(k) || v === null || v === undefined) continue;
    if (typeof v === "string" || typeof v === "number" || typeof v === "boolean") {
      const str = typeof v === "boolean" ? (v ? "Yes" : "No") : String(v);
      if (str.length <= 240) {
        rows.push({ key: k, label: humanizeKey(k), value: str });
      }
    }
  }
  return rows;
}

export function ToolWorkspace({
  tool,
  staged,
  onSendToPipeline,
}: ToolWorkspaceProps) {
  const spec = useMemo(() => getToolUiSpec(tool), [tool]);

  const [inputText, setInputText] = useState("");
  const [inputPaths, setInputPaths] = useState<string[]>([]);
  const [fieldValues, setFieldValues] = useState<Record<string, string | boolean>>({});

  // Advanced drawer (hidden by default for clean UX)
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [outputPath, setOutputPath] = useState("");
  const [outputDir, setOutputDir] = useState("");
  const [jsonParamsText, setJsonParamsText] = useState("{}");

  const [running, setRunning] = useState(false);
  const [elapsedMs, setElapsedMs] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<Record<string, unknown> | null>(null);
  const [showRawJson, setShowRawJson] = useState(false);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [savedNotice, setSavedNotice] = useState<{ label: string; path?: string } | null>(null);

  // Reset state cleanly when switching tools
  useEffect(() => {
    setError(null);
    setResult(null);
    setElapsedMs(null);
    setShowRawJson(false);
    setShowAdvanced(false);
    setSavedNotice(null);
    setJsonParamsText("{}");
    setOutputPath("");
    setOutputDir("");

    const initialFields: Record<string, string | boolean> = {};
    for (const f of spec.fields) {
      if (f.defaultValue !== undefined) {
        initialFields[f.key] = typeof f.defaultValue === "boolean" ? f.defaultValue : String(f.defaultValue);
      }
    }
    setFieldValues(initialFields);

    if (staged?.paths?.length) {
      setInputPaths(staged.paths);
    } else {
      setInputPaths([]);
    }

    if (staged?.text) {
      setInputText(staged.text);
    } else if (tool.engine === "WebPlayground") {
      setInputText(
        `<div style="font-family: system-ui; padding: 24px; color: #f3f4f6; background: #12151a; border-radius: 12px;">\n  <h2 style="margin:0 0 8px; color:#ea5e2b;">rustyKit Playground</h2>\n  <p style="margin:0; opacity:.85;">Edit HTML/CSS/SVG on the left to preview live offline.</p>\n</div>`
      );
    } else {
      setInputText("");
    }
  }, [tool.slug, staged, tool.engine, spec]);

  const copyText = (text: string, key: string) => {
    navigator.clipboard.writeText(text).then(() => {
      setCopiedKey(key);
      setTimeout(() => setCopiedKey((prev) => (prev === key ? null : prev)), 1500);
    });
  };

  const handlePickInputFiles = async () => {
    const multiple = spec.inputMode === "multi-file" || tool.supports_batch;
    const picked = await pickFiles({
      multiple,
      title: `Select file${multiple ? "(s)" : ""} for ${tool.title}`,
      filters: spec.fileFilters,
    });
    if (picked.length > 0) {
      setInputPaths((prev) => (multiple ? Array.from(new Set([...prev, ...picked])) : picked));
    }
  };

  const handleRun = async () => {
    setError(null);
    setSavedNotice(null);
    setRunning(true);
    const t0 = performance.now();

    try {
      if ((spec.inputMode === "file" || spec.inputMode === "multi-file") && inputPaths.length === 0) {
        throw new Error(`Select ${spec.inputMode === "multi-file" ? "at least one file" : "a file"} first.`);
      }

      let extraParams: Record<string, unknown> = {};
      if (jsonParamsText.trim() && jsonParamsText.trim() !== "{}") {
        const parsed = JSON.parse(jsonParamsText);
        if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
          throw new Error("Custom JSON parameters must be a JSON object.");
        }
        extraParams = parsed as Record<string, unknown>;
      }

      const params: Record<string, unknown> = { ...(spec.defaultParams ?? {}) };

      // Tool-specific form fields
      for (const field of spec.fields) {
        const val = fieldValues[field.key];
        if (val === undefined || val === "") continue;
        if (field.type === "number") {
          const num = Number(val);
          if (!Number.isNaN(num)) params[field.key] = num;
        } else if (field.type === "select" && /^\d+$/.test(String(val))) {
          params[field.key] = Number(val);
        } else {
          params[field.key] = val;
        }
      }

      // Text input
      if (inputText.length > 0) {
        params.input = inputText;
        params.text = inputText;
        if (spec.textParamKey) {
          params[spec.textParamKey] = inputText;
        }
      }

      // File inputs
      if (inputPaths.length > 0) {
        params.path = inputPaths[0];
        params.input_path = inputPaths[0];
        params.paths = inputPaths;
        params.input_paths = inputPaths;
        if (inputPaths.length > 1) {
          params.second_path = inputPaths[1];
          params.compare_path = inputPaths[1];
        }
      }

      if (outputPath.trim()) params.output_path = outputPath.trim();
      if (outputDir.trim()) params.output_dir = outputDir.trim();

      const merged = { ...params, ...extraParams };

      if (!isTauriRuntime()) {
        setResult({
          output: `Browser preview mode: launch rustyKit desktop to execute ${tool.title}.`,
        });
        setElapsedMs(Math.round(performance.now() - t0));
        return;
      }

      const res = await executeTool(tool.slug, merged);
      setResult(res);
      setElapsedMs(Math.round(performance.now() - t0));
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setRunning(false);
    }
  };

  const handleSaveBinary = async (artifact: BinaryArtifact) => {
    try {
      setError(null);
      if (isTauriRuntime()) {
        const chosen = await pickSavePath({
          defaultPath: artifact.filename,
          title: `Save ${artifact.filename}`,
          filters: [{ name: artifact.ext.toUpperCase(), extensions: [artifact.ext] }],
        });
        if (!chosen) return;
        await saveBase64File(chosen, artifact.base64);
        setSavedNotice({ label: `Saved ${fileBasename(chosen)}`, path: chosen });
      } else {
        triggerBrowserBlobDownload(base64ToBytes(artifact.base64), artifact.filename, artifact.mimeType);
        setSavedNotice({ label: `Downloaded ${artifact.filename}` });
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveAllToFolder = async (artifacts: BinaryArtifact[]) => {
    try {
      setError(null);
      if (isTauriRuntime()) {
        const picked = await pickFiles({
          directory: true,
          title: `Choose folder to save ${artifacts.length} file(s)`,
        });
        if (!picked[0]) return;
        const saved = await saveBase64FilesToDir(
          picked[0],
          artifacts.map((a) => ({ filename: a.filename, base64: a.base64 }))
        );
        setSavedNotice({ label: `Saved ${saved.length} files to ${fileBasename(picked[0])}`, path: picked[0] });
      } else {
        for (const a of artifacts) {
          triggerBrowserBlobDownload(base64ToBytes(a.base64), a.filename, a.mimeType);
        }
        setSavedNotice({ label: `Downloaded ${artifacts.length} files` });
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveText = async (text: string, ext = "txt") => {
    try {
      setError(null);
      const defaultName = `${tool.slug}.${ext}`;
      if (isTauriRuntime()) {
        const chosen = await pickSavePath({
          defaultPath: defaultName,
          title: `Save ${defaultName}`,
          filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
        });
        if (!chosen) return;
        const b64 = btoa(unescape(encodeURIComponent(text)));
        await saveBase64File(chosen, b64);
        setSavedNotice({ label: `Saved ${fileBasename(chosen)}`, path: chosen });
      } else {
        triggerBrowserBlobDownload(new TextEncoder().encode(text), defaultName, "text/plain;charset=utf-8");
        setSavedNotice({ label: `Downloaded ${defaultName}` });
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const multiArtifacts = useMemo(() => (result ? extractMultiFileArtifacts(result, tool.slug) : []), [result, tool.slug]);
  const singleBinary = useMemo(() => (result && multiArtifacts.length === 0 ? extractSingleBinaryArtifact(result, tool.slug) : null), [result, multiArtifacts.length, tool.slug]);
  const svgPreview = useMemo(() => (result ? extractSvg(result) : null), [result]);
  const imagePreview = useMemo(() => (result ? extractImagePreview(result) : null), [result]);
  const diskPaths = useMemo(() => (result ? extractDiskPaths(result) : []), [result]);
  const primaryText = useMemo(() => (result ? extractPrimaryText(result) : null), [result]);
  const metrics = useMemo(() => (result ? extractMetrics(result) : []), [result]);
  const kvRows = useMemo(() => (result ? extractKeyValueRows(result) : []), [result]);
  const catMeta = CATEGORY_META[tool.primary_category];

  return (
    <div className="mx-auto max-w-6xl space-y-5 pb-12">
      {/* Compact, Clean Tool Header */}
      <header
        className="flex flex-col gap-4 rounded-xl p-5 md:flex-row md:items-center md:justify-between"
        style={{
          background: "var(--bg-surface)",
          border: "1px solid var(--border-subtle)",
        }}
      >
        <div className="space-y-1 min-w-0">
          <div className="flex items-center gap-2">
            <h1 className="text-lg font-semibold tracking-tight" style={{ color: "var(--text-primary)" }}>
              {tool.title}
            </h1>
            <span
              className="rounded-md px-2 py-0.5 text-[11px] font-medium"
              style={{
                background: `${catMeta?.accent ?? "#ea5e2b"}1f`,
                color: catMeta?.accent ?? "var(--accent)",
              }}
            >
              {catMeta?.label ?? tool.primary_category}
            </span>
          </div>
          <p className="text-xs leading-relaxed" style={{ color: "var(--text-secondary)" }}>
            {tool.description}
          </p>
        </div>

        <div className="flex shrink-0 items-center gap-2">
          {tool.supports_pipeline && (
            <button
              type="button"
              onClick={() => onSendToPipeline(tool, inputPaths)}
              className="rk-btn-secondary inline-flex items-center gap-1.5 rounded-lg px-3 py-2 text-xs font-medium cursor-pointer"
            >
              <Waypoints className="h-3.5 w-3.5" />
              Chain
            </button>
          )}
          <button
            type="button"
            onClick={handleRun}
            disabled={running}
            className="rk-btn-primary inline-flex items-center gap-1.5 rounded-lg px-4 py-2 text-sm font-medium disabled:opacity-50 cursor-pointer"
          >
            <Play className="h-3.5 w-3.5 fill-current" />
            {running ? "Processing..." : spec.actionLabel}
          </button>
        </div>
      </header>

      {/* Main Split Workspace */}
      <div className="grid gap-5 lg:grid-cols-2 items-start">
        {/* LEFT PANE: Focused Input + Only Relevant Options */}
        <section
          className="flex flex-col rounded-xl p-5 space-y-4"
          style={{
            background: "var(--bg-surface)",
            border: "1px solid var(--border-subtle)",
          }}
        >
          <div className="flex items-center justify-between">
            <span className="text-xs font-semibold uppercase tracking-wider" style={{ color: "var(--text-muted)" }}>
              {spec.inputMode === "none" ? "Configuration" : spec.inputMode === "text" ? spec.textLabel ?? "Input" : "Input File"}
            </span>
            {(inputText || inputPaths.length > 0) && (
              <button
                type="button"
                onClick={() => {
                  setInputText("");
                  setInputPaths([]);
                  setResult(null);
                  setError(null);
                  setSavedNotice(null);
                }}
                className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-xs cursor-pointer hover:opacity-80"
                style={{ color: "var(--text-muted)" }}
              >
                <Trash2 className="h-3.5 w-3.5" />
                Clear
              </button>
            )}
          </div>

          {/* File Input Picker */}
          {(spec.inputMode === "file" || spec.inputMode === "multi-file") && (
            <div className="space-y-2.5">
              {inputPaths.length > 0 ? (
                <div className="space-y-2">
                  {inputPaths.map((p) => (
                    <div
                      key={p}
                      className="flex items-center justify-between gap-2 rounded-lg px-3 py-2.5 text-xs"
                      style={{
                        background: "var(--bg-well)",
                        border: "1px solid var(--border-strong)",
                      }}
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        {isImagePath(p) ? (
                          <ImageIcon className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
                        ) : (
                          <FileText className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
                        )}
                        <div className="min-w-0">
                          <div className="truncate font-medium" style={{ color: "var(--text-primary)" }}>
                            {fileBasename(p)}
                          </div>
                          <div className="truncate text-[10px] font-mono-code" style={{ color: "var(--text-muted)" }}>
                            {p}
                          </div>
                        </div>
                      </div>
                      <button
                        type="button"
                        onClick={() => setInputPaths((prev) => prev.filter((item) => item !== p))}
                        className="rounded p-1 hover:opacity-80 cursor-pointer"
                        style={{ color: "var(--text-muted)" }}
                        title="Remove file"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  ))}
                  <button
                    type="button"
                    onClick={handlePickInputFiles}
                    className="rk-btn-secondary inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium cursor-pointer"
                  >
                    <FolderOpen className="h-3.5 w-3.5" />
                    {spec.inputMode === "multi-file" ? "Add More Files" : "Change File"}
                  </button>
                </div>
              ) : (
                <button
                  type="button"
                  onClick={handlePickInputFiles}
                  className="rk-drop-well flex w-full flex-col items-center justify-center gap-2.5 rounded-xl py-10 px-4 text-xs cursor-pointer"
                  style={{ color: "var(--text-secondary)" }}
                >
                  <span
                    className="flex h-10 w-10 items-center justify-center rounded-xl"
                    style={{ background: "var(--accent-tint)", color: "var(--accent)" }}
                  >
                    <Upload className="h-5 w-5" />
                  </span>
                  <div className="font-medium text-sm" style={{ color: "var(--text-primary)" }}>
                    Click to select {spec.inputMode === "multi-file" ? "files" : "a file"}
                  </div>
                  <div style={{ color: "var(--text-muted)" }}>
                    Or drag &amp; drop directly onto this window
                  </div>
                </button>
              )}
            </div>
          )}

          {/* Text Input */}
          {spec.inputMode === "text" && (
            <textarea
              value={inputText}
              onChange={(e) => setInputText(e.target.value)}
              rows={11}
              spellCheck={false}
              placeholder={spec.textPlaceholder}
              className="rk-input w-full rounded-lg p-3.5 text-xs font-mono-code outline-none resize-y leading-relaxed"
            />
          )}

          {/* Tool-Specific Options (ONLY what this tool actually uses) */}
          {spec.fields.length > 0 && (
            <div className="space-y-3 pt-1">
              <div className="grid gap-3 sm:grid-cols-2">
                {spec.fields
                  .filter((field) => {
                    if (tool.mode === "pdf-split") {
                      const sm = String(fieldValues["split_mode"] ?? "every");
                      if (field.key === "pages_per_file") return sm === "chunks";
                      if (field.key === "ranges") return sm === "ranges";
                    }
                    return true;
                  })
                  .map((field) => (
                  <label key={field.key} className="block space-y-1.5">
                    <span className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                      {field.label}
                    </span>
                    {field.type === "select" ? (
                      <select
                        value={String(fieldValues[field.key] ?? "")}
                        onChange={(e) => setFieldValues((prev) => ({ ...prev, [field.key]: e.target.value }))}
                        className="rk-input w-full rounded-lg px-3 py-2 text-xs outline-none"
                      >
                        {(field.options ?? []).map((opt) => (
                          <option key={opt.value} value={opt.value}>
                            {opt.label}
                          </option>
                        ))}
                      </select>
                    ) : field.type === "checkbox" ? (
                      <div className="flex items-center gap-2 pt-1">
                        <input
                          type="checkbox"
                          checked={Boolean(fieldValues[field.key])}
                          onChange={(e) => setFieldValues((prev) => ({ ...prev, [field.key]: e.target.checked }))}
                          className="h-4 w-4 accent-[var(--accent)]"
                        />
                        <span className="text-xs" style={{ color: "var(--text-primary)" }}>
                          Enabled
                        </span>
                      </div>
                    ) : (
                      <input
                        type={field.type}
                        value={String(fieldValues[field.key] ?? "")}
                        placeholder={field.placeholder}
                        onChange={(e) => setFieldValues((prev) => ({ ...prev, [field.key]: e.target.value }))}
                        className="rk-input w-full rounded-lg px-3 py-2 text-xs font-mono-code outline-none"
                      />
                    )}
                  </label>
                ))}
              </div>
            </div>
          )}

          {/* Collapsed Advanced Drawer */}
          <div className="pt-2" style={{ borderTop: "1px solid var(--border-subtle)" }}>
            <button
              type="button"
              onClick={() => setShowAdvanced((v) => !v)}
              className="inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer"
              style={{ color: "var(--text-muted)" }}
            >
              {showAdvanced ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
              <SlidersHorizontal className="h-3 w-3" />
              Advanced Options
            </button>

            {showAdvanced && (
              <div className="mt-3 space-y-3">
                {(spec.inputMode === "file" || spec.inputMode === "multi-file") && (
                  <div className="grid gap-2.5 sm:grid-cols-2">
                    <label className="block space-y-1">
                      <span className="text-[11px]" style={{ color: "var(--text-secondary)" }}>
                        Custom Output File Path
                      </span>
                      <input
                        type="text"
                        value={outputPath}
                        onChange={(e) => setOutputPath(e.target.value)}
                        placeholder="Optional"
                        className="rk-input w-full rounded-lg px-2.5 py-1.5 text-xs font-mono-code outline-none"
                      />
                    </label>
                    <label className="block space-y-1">
                      <span className="text-[11px]" style={{ color: "var(--text-secondary)" }}>
                        Custom Output Folder
                      </span>
                      <input
                        type="text"
                        value={outputDir}
                        onChange={(e) => setOutputDir(e.target.value)}
                        placeholder="Optional"
                        className="rk-input w-full rounded-lg px-2.5 py-1.5 text-xs font-mono-code outline-none"
                      />
                    </label>
                  </div>
                )}
                <label className="block space-y-1">
                  <span className="text-[11px]" style={{ color: "var(--text-secondary)" }}>
                    Extra JSON Parameters (overrides form)
                  </span>
                  <textarea
                    value={jsonParamsText}
                    onChange={(e) => setJsonParamsText(e.target.value)}
                    rows={3}
                    spellCheck={false}
                    className="rk-input w-full rounded-lg p-2.5 text-xs font-mono-code outline-none resize-y"
                  />
                </label>
              </div>
            )}
          </div>
        </section>

        {/* RIGHT PANE: Clean, Actionable Output */}
        <section
          className="flex flex-col rounded-xl p-5 space-y-4 min-h-[340px]"
          style={{
            background: "var(--bg-surface)",
            border: "1px solid var(--border-subtle)",
          }}
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <span className="text-xs font-semibold uppercase tracking-wider" style={{ color: "var(--text-muted)" }}>
                Output
              </span>
              {elapsedMs !== null && (
                <span
                  className="rounded-md px-1.5 py-0.5 text-[11px] font-mono-code tabular-nums"
                  style={{ background: "rgba(16, 185, 129, 0.14)", color: "var(--success)" }}
                >
                  {elapsedMs} ms
                </span>
              )}
            </div>

            {result && (
              <button
                type="button"
                onClick={() => setShowRawJson((v) => !v)}
                className="rounded-md px-2 py-1 text-[11px] font-medium cursor-pointer"
                style={{
                  background: showRawJson ? "var(--accent-tint)" : "var(--bg-elevated)",
                  color: showRawJson ? "var(--accent)" : "var(--text-muted)",
                }}
              >
                {showRawJson ? "Clean View" : "Raw JSON"}
              </button>
            )}
          </div>

          {/* Error Banner */}
          {error && (
            <div
              className="flex items-start gap-2.5 rounded-lg p-3.5 text-xs"
              style={{
                background: "rgba(239, 68, 68, 0.12)",
                color: "var(--danger)",
                border: "1px solid rgba(239, 68, 68, 0.3)",
              }}
            >
              <AlertCircle className="h-4 w-4 shrink-0 mt-0.5" />
              <div className="break-words">{error}</div>
            </div>
          )}

          {/* Saved Toast Banner */}
          {savedNotice && (
            <div
              className="flex items-center justify-between gap-2 rounded-lg px-3.5 py-2.5 text-xs"
              style={{
                background: "rgba(16, 185, 129, 0.12)",
                color: "var(--success)",
                border: "1px solid rgba(16, 185, 129, 0.3)",
              }}
            >
              <span className="flex items-center gap-2 font-medium truncate">
                <CheckCircle2 className="h-4 w-4 shrink-0" />
                {savedNotice.label}
              </span>
              {savedNotice.path && isTauriRuntime() && (
                <button
                  type="button"
                  onClick={() => void revealInFolder(savedNotice.path!)}
                  className="shrink-0 rounded-md px-2.5 py-1 text-[11px] font-semibold cursor-pointer"
                  style={{ background: "rgba(16, 185, 129, 0.18)", color: "var(--success)" }}
                >
                  Show in Finder
                </button>
              )}
            </div>
          )}

          {/* Live WebPlayground Preview */}
          {tool.engine === "WebPlayground" && !result && (
            <div className="flex-1 min-h-[280px] overflow-hidden rounded-lg" style={{ border: "1px solid var(--border-strong)" }}>
              <iframe
                title="Web Playground Preview"
                sandbox="allow-scripts"
                srcDoc={inputText}
                className="h-full min-h-[280px] w-full bg-white"
              />
            </div>
          )}

          {/* Empty State */}
          {!result && !error && tool.engine !== "WebPlayground" && (
            <div
              className="flex flex-1 min-h-[240px] flex-col items-center justify-center rounded-xl text-center p-6 text-xs"
              style={{
                background: "var(--bg-well)",
                border: "1px solid var(--border-subtle)",
                color: "var(--text-muted)",
              }}
            >
              <Play className="h-5 w-5 mb-2 opacity-50" />
              <div>
                Your output will appear here ready to preview, copy, or save.
              </div>
            </div>
          )}

          {/* Raw JSON Mode (base64 safely truncated) */}
          {result && showRawJson && (
            <pre
              className="max-h-[480px] overflow-auto rounded-lg p-3.5 text-xs font-mono-code leading-relaxed"
              style={{
                background: "var(--bg-well)",
                color: "var(--text-primary)",
                border: "1px solid var(--border-strong)",
              }}
            >
              {JSON.stringify(sanitizeJsonForDisplay(result), null, 2)}
            </pre>
          )}

          {/* CLEAN OUTPUT VIEW */}
          {result && !showRawJson && (
            <div className="space-y-4">
              {/* Summary Metric Pills */}
              {metrics.length > 0 && (
                <div className="flex flex-wrap gap-2">
                  {metrics.map((m) => (
                    <div
                      key={m.label}
                      className="rounded-lg px-3 py-1.5 text-xs"
                      style={{
                        background:
                          m.tone === "success"
                            ? "rgba(16, 185, 129, 0.12)"
                            : m.tone === "accent"
                              ? "var(--accent-tint)"
                              : "var(--bg-well)",
                        border: "1px solid var(--border-subtle)",
                      }}
                    >
                      <span style={{ color: "var(--text-muted)" }}>{m.label}: </span>
                      <span
                        className="font-semibold tabular-nums"
                        style={{
                          color:
                            m.tone === "success"
                              ? "var(--success)"
                              : m.tone === "accent"
                                ? "var(--accent)"
                                : "var(--text-primary)",
                        }}
                      >
                        {m.value}
                      </span>
                    </div>
                  ))}
                </div>
              )}

              {/* 1. MULTI-FILE OUTPUT (e.g. pdf-split, pdf-to-images, video-frames) */}
              {multiArtifacts.length > 0 && (
                <div className="space-y-3">
                  <div className="flex items-center justify-between gap-2">
                    <div className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                      {multiArtifacts.length} {multiArtifacts.length === 1 ? "file" : "files"} generated
                    </div>
                    <button
                      type="button"
                      onClick={() => void handleSaveAllToFolder(multiArtifacts)}
                      className="rk-btn-primary inline-flex items-center gap-1.5 rounded-lg px-3.5 py-2 text-xs font-medium cursor-pointer"
                    >
                      <Download className="h-3.5 w-3.5" />
                      Save All to Folder
                    </button>
                  </div>

                  <div className="max-h-[360px] overflow-y-auto space-y-2 pr-1">
                    {multiArtifacts.map((item) => (
                      <div
                        key={item.filename}
                        className="flex items-center justify-between gap-3 rounded-lg px-3 py-2.5"
                        style={{
                          background: "var(--bg-well)",
                          border: "1px solid var(--border-subtle)",
                        }}
                      >
                        <div className="flex items-center gap-3 min-w-0">
                          {item.previewSrc ? (
                            <img
                              src={item.previewSrc}
                              alt={item.filename}
                              className="h-10 w-10 shrink-0 rounded object-cover"
                              style={{ border: "1px solid var(--border-subtle)" }}
                            />
                          ) : (
                            <div
                              className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg"
                              style={{ background: "var(--accent-tint)", color: "var(--accent)" }}
                            >
                              <FileText className="h-4 w-4" />
                            </div>
                          )}
                          <div className="min-w-0">
                            <div className="truncate text-xs font-medium" style={{ color: "var(--text-primary)" }}>
                              {item.filename}
                            </div>
                            {item.subtitle && (
                              <div className="text-[11px] tabular-nums" style={{ color: "var(--text-muted)" }}>
                                {item.subtitle}
                              </div>
                            )}
                          </div>
                        </div>

                        <button
                          type="button"
                          onClick={() => void handleSaveBinary(item)}
                          className="rk-btn-secondary shrink-0 inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium cursor-pointer"
                        >
                          <Download className="h-3.5 w-3.5" />
                          Save
                        </button>
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {/* 2. SINGLE BINARY FILE OUTPUT (e.g. pdf-compress, pdf-merge, audio, video, qr, barcode, cad) */}
              {singleBinary && (
                <div
                  className="rounded-xl p-4 space-y-3"
                  style={{
                    background: "var(--bg-well)",
                    border: "1px solid var(--border-strong)",
                  }}
                >
                  {/* Visual / Audio / Video preview if applicable */}
                  {svgPreview ? (
                    <div className="flex items-center justify-center rounded-lg bg-white p-4">
                      <img
                        src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(svgPreview)}`}
                        alt="SVG Preview"
                        className="max-h-56 max-w-full object-contain"
                      />
                    </div>
                  ) : singleBinary.previewSrc ? (
                    <div className="flex items-center justify-center rounded-lg p-2" style={{ background: "var(--bg-canvas)" }}>
                      <img
                        src={singleBinary.previewSrc}
                        alt="Output Preview"
                        className="max-h-64 max-w-full rounded object-contain"
                      />
                    </div>
                  ) : singleBinary.mimeType.startsWith("audio/") ? (
                    <audio
                      controls
                      src={`data:${singleBinary.mimeType};base64,${singleBinary.base64}`}
                      className="w-full"
                    />
                  ) : singleBinary.mimeType.startsWith("video/") ? (
                    <video
                      controls
                      src={`data:${singleBinary.mimeType};base64,${singleBinary.base64}`}
                      className="max-h-64 w-full rounded-lg bg-black"
                    />
                  ) : null}

                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div className="flex items-center gap-2.5 min-w-0">
                      <div
                        className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg"
                        style={{ background: "var(--accent-tint)", color: "var(--accent)" }}
                      >
                        <FileText className="h-4 w-4" />
                      </div>
                      <div className="min-w-0">
                        <div className="truncate text-sm font-medium" style={{ color: "var(--text-primary)" }}>
                          {singleBinary.filename}
                        </div>
                        <div className="text-xs tabular-nums" style={{ color: "var(--text-muted)" }}>
                          {singleBinary.ext.toUpperCase()}
                          {singleBinary.byteSize ? ` · ${formatBytes(singleBinary.byteSize)}` : ""}
                        </div>
                      </div>
                    </div>

                    <div className="flex items-center gap-2">
                      {svgPreview && (
                        <button
                          type="button"
                          onClick={() => void handleSaveText(svgPreview, "svg")}
                          className="rk-btn-secondary inline-flex items-center gap-1.5 rounded-lg px-3 py-2 text-xs font-medium cursor-pointer"
                        >
                          <Download className="h-3.5 w-3.5" />
                          Save SVG
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => void handleSaveBinary(singleBinary)}
                        className="rk-btn-primary inline-flex items-center gap-1.5 rounded-lg px-4 py-2 text-xs font-medium cursor-pointer"
                      >
                        <Download className="h-3.5 w-3.5" />
                        Save {singleBinary.ext.toUpperCase()}
                      </button>
                    </div>
                  </div>
                </div>
              )}

              {/* 3. DISK-WRITTEN OUTPUTS (e.g. engine-image, zip-create, encrypt-file) */}
              {!singleBinary && multiArtifacts.length === 0 && (imagePreview || diskPaths.length > 0) && (
                <div
                  className="rounded-xl p-4 space-y-3"
                  style={{
                    background: "var(--bg-well)",
                    border: "1px solid var(--border-strong)",
                  }}
                >
                  {imagePreview && (
                    <div className="flex items-center justify-center rounded-lg p-2" style={{ background: "var(--bg-canvas)" }}>
                      <img
                        src={imagePreview}
                        alt="Output Preview"
                        className="max-h-64 max-w-full rounded object-contain"
                      />
                    </div>
                  )}

                  {diskPaths.length > 0 && (
                    <div className="space-y-2">
                      {diskPaths.map((p) => (
                        <div
                          key={p}
                          className="flex items-center justify-between gap-2 rounded-lg px-3 py-2 text-xs"
                          style={{
                            background: "var(--bg-surface)",
                            border: "1px solid var(--border-subtle)",
                          }}
                        >
                          <div className="min-w-0">
                            <div className="truncate font-medium" style={{ color: "var(--text-primary)" }}>
                              {fileBasename(p)}
                            </div>
                            <div className="truncate text-[10px] font-mono-code" style={{ color: "var(--text-muted)" }}>
                              {p}
                            </div>
                          </div>
                          <div className="flex shrink-0 items-center gap-1.5">
                            {isTauriRuntime() && (
                              <button
                                type="button"
                                onClick={() => void revealInFolder(p)}
                                className="rk-btn-primary rounded-md px-2.5 py-1 text-[11px] font-medium cursor-pointer"
                              >
                                Show in Finder
                              </button>
                            )}
                            <button
                              type="button"
                              onClick={() => copyText(p, p)}
                              className="rk-btn-secondary rounded-md px-2 py-1 text-[11px] cursor-pointer"
                            >
                              {copiedKey === p ? "Copied" : "Copy Path"}
                            </button>
                          </div>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              )}

              {/* 4. PRIMARY TEXT / CODE OUTPUT */}
              {primaryText !== null && (
                <div className="space-y-2">
                  <div className="flex items-center justify-end gap-1.5">
                    <button
                      type="button"
                      onClick={() => copyText(primaryText, "primary")}
                      className="rk-btn-secondary inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs cursor-pointer"
                    >
                      {copiedKey === "primary" ? (
                        <Check className="h-3.5 w-3.5" style={{ color: "var(--success)" }} />
                      ) : (
                        <Copy className="h-3.5 w-3.5" />
                      )}
                      {copiedKey === "primary" ? "Copied" : "Copy"}
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        void handleSaveText(
                          primaryText,
                          tool.slug.includes("json")
                            ? "json"
                            : tool.slug.includes("csv")
                              ? "csv"
                              : tool.slug.includes("html")
                                ? "html"
                                : tool.slug.includes("markdown")
                                  ? "md"
                                  : tool.slug.includes("sql")
                                    ? "sql"
                                    : "txt"
                        )
                      }
                      className="rk-btn-secondary inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs cursor-pointer"
                    >
                      <Download className="h-3.5 w-3.5" />
                      Save File
                    </button>
                  </div>
                  <pre
                    className="max-h-[420px] overflow-auto rounded-lg p-3.5 text-xs font-mono-code whitespace-pre-wrap break-words leading-relaxed"
                    style={{
                      background: "var(--bg-well)",
                      color: "var(--text-primary)",
                      border: "1px solid var(--border-strong)",
                    }}
                  >
                    {primaryText}
                  </pre>
                </div>
              )}

              {/* 5. STRUCTURED KEY-VALUE RESULTS (calculators, hashes, counters, inspectors) */}
              {!singleBinary && multiArtifacts.length === 0 && primaryText === null && kvRows.length > 0 && (
                <div
                  className="divide-y rounded-xl overflow-hidden"
                  style={{
                    background: "var(--bg-well)",
                    border: "1px solid var(--border-subtle)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  {kvRows.map((row) => (
                    <div
                      key={row.key}
                      className="flex items-center justify-between gap-3 px-3.5 py-2.5 text-xs"
                      style={{ borderColor: "var(--border-subtle)" }}
                    >
                      <span className="shrink-0 font-medium" style={{ color: "var(--text-secondary)" }}>
                        {row.label}
                      </span>
                      <div className="flex items-center gap-2 min-w-0">
                        <span className="truncate font-mono-code font-medium" style={{ color: "var(--text-primary)" }}>
                          {row.value}
                        </span>
                        <button
                          type="button"
                          onClick={() => copyText(row.value, row.key)}
                          className="shrink-0 rounded p-1 hover:opacity-80 cursor-pointer"
                          style={{ color: copiedKey === row.key ? "var(--success)" : "var(--text-muted)" }}
                          title="Copy value"
                        >
                          {copiedKey === row.key ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}

              {/* 6. Fallback clean JSON only if none of the above matched */}
              {!singleBinary &&
                multiArtifacts.length === 0 &&
                !imagePreview &&
                diskPaths.length === 0 &&
                primaryText === null &&
                kvRows.length === 0 && (
                  <pre
                    className="max-h-[420px] overflow-auto rounded-lg p-3.5 text-xs font-mono-code leading-relaxed"
                    style={{
                      background: "var(--bg-well)",
                      color: "var(--text-primary)",
                      border: "1px solid var(--border-strong)",
                    }}
                  >
                    {JSON.stringify(sanitizeJsonForDisplay(result), null, 2)}
                  </pre>
                )}
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
