import rawCatalog from "../../../crates/rustykit-core/src/catalog.json";
import type {
  DetectionResult,
  InputKind,
  SuggestedPipeline,
  SuggestedTool,
  ToolDefinition,
} from "../types/rustykit";
import { fileBasename } from "./categories";

export const CATALOG = rawCatalog as unknown as ToolDefinition[];

export const CATALOG_BY_SLUG: Map<string, ToolDefinition> = new Map(
  CATALOG.map((tool) => [tool.slug, tool])
);

const EXTENSION_KINDS: Record<string, InputKind> = {
  png: "Image",
  jpg: "Image",
  jpeg: "Image",
  webp: "Image",
  gif: "Image",
  bmp: "Image",
  svg: "Svg",
  ico: "Image",
  avif: "Image",
  tiff: "Image",
  heic: "Image",
  pdf: "Pdf",
  zip: "Archive",
  tar: "Archive",
  gz: "Archive",
  rar: "Archive",
  "7z": "Archive",
  mp3: "Audio",
  wav: "Audio",
  ogg: "Audio",
  flac: "Audio",
  m4a: "Audio",
  aac: "Audio",
  mp4: "Video",
  mov: "Video",
  mkv: "Video",
  webm: "Video",
  avi: "Video",
  dxf: "Dxf",
  ttf: "Font",
  otf: "Font",
  woff: "Font",
  woff2: "Font",
  csv: "Csv",
  tsv: "Tsv",
  json: "Json",
  yaml: "Yaml",
  yml: "Yaml",
  xml: "Xml",
  html: "Html",
  htm: "Html",
  sql: "Sql",
  md: "Markdown",
  markdown: "Markdown",
  xlsx: "Spreadsheet",
  xls: "Spreadsheet",
  ods: "Spreadsheet",
  docx: "Document",
  doc: "Document",
  pptx: "Document",
  ppt: "Document",
  epub: "Document",
  gpg: "Encrypted",
  age: "Encrypted",
};

const KIND_LABELS: Record<InputKind, string> = {
  AnyFile: "File",
  Image: "Image",
  Svg: "SVG",
  Pdf: "PDF",
  Archive: "Archive",
  Json: "JSON",
  Csv: "CSV",
  Tsv: "TSV",
  Yaml: "YAML",
  Xml: "XML",
  Html: "HTML",
  Sql: "SQL",
  Markdown: "Markdown",
  Dxf: "DXF",
  Audio: "Audio",
  Video: "Video",
  Text: "Text",
  Encrypted: "Encrypted file",
  Font: "Font",
  Spreadsheet: "Spreadsheet",
  Document: "Document",
};

const KIND_CATEGORY: Partial<Record<InputKind, string>> = {
  Image: "Images",
  Svg: "Images",
  Pdf: "Pdf",
  Archive: "Files",
  Json: "Data",
  Csv: "Data",
  Tsv: "Data",
  Yaml: "Data",
  Xml: "Data",
  Sql: "Data",
  Html: "Developer",
  Markdown: "Text",
  Dxf: "Design",
  Audio: "Media",
  Video: "Media",
  Font: "Design",
  Spreadsheet: "Data",
  Document: "Pdf",
  Encrypted: "Security",
};

export function detectKindFromName(name: string): InputKind {
  const ext = name.split(".").pop()?.toLowerCase() ?? "";
  return EXTENSION_KINDS[ext] ?? "AnyFile";
}

export function detectKindFromText(name: string, text: string): InputKind {
  const byName = detectKindFromName(name);
  if (byName !== "AnyFile") return byName;

  const trimmed = text.trim();
  if (!trimmed) return "Text";
  if (trimmed.startsWith("{") || trimmed.startsWith("[")) {
    try {
      JSON.parse(trimmed);
      return "Json";
    } catch {
      // fall through
    }
  }
  if (/^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$/.test(trimmed) && trimmed.split(".").length === 3) {
    return "Text";
  }
  if (/^<svg[\s>]/i.test(trimmed)) return "Svg";
  if (/^<!doctype html|<html[\s>]/i.test(trimmed)) return "Html";
  if (/^<\?xml|^<[A-Za-z][^>]*>[\s\S]*<\/[A-Za-z]/.test(trimmed)) return "Xml";
  if (/^(select|insert|update|delete|create|alter)\s+/i.test(trimmed)) return "Sql";
  if (/^#{1,6}\s+\S/m.test(trimmed)) return "Markdown";

  const lines = trimmed.split("\n").filter((l) => l.trim());
  if (lines.length >= 2 && lines.every((l) => l.includes(","))) {
    const counts = lines.map((l) => l.split(",").length);
    if (new Set(counts).size === 1) return "Csv";
  }
  if (lines.length >= 2 && lines.every((l) => /^[\w .-]+:\s*\S/.test(l.trim()))) {
    return "Yaml";
  }
  return "Text";
}

function suggestionsFor(kind: InputKind): SuggestedTool[] {
  const preferredCategory = KIND_CATEGORY[kind];
  const matching = CATALOG.filter(
    (tool) => tool.accepted_inputs.includes(kind) || tool.accepted_inputs.includes("AnyFile")
  );
  const sorted = [...matching].sort((a, b) => {
    const aPreferred = a.primary_category === preferredCategory ? 1 : 0;
    const bPreferred = b.primary_category === preferredCategory ? 1 : 0;
    if (aPreferred !== bPreferred) return bPreferred - aPreferred;
    return Number(b.supports_batch) - Number(a.supports_batch);
  });
  return sorted.slice(0, 8).map((tool) => ({
    slug: tool.slug,
    title: tool.title,
    category: tool.primary_category,
    engine: tool.engine,
    action_group: tool.primary_category,
    confidence: 0.9,
    reason: `Accepts ${KIND_LABELS[kind].toLowerCase()} input`,
  }));
}

function pipelinesFor(kind: InputKind): SuggestedPipeline[] {
  switch (kind) {
    case "Image":
      return [
        {
          id: "image-web-ready",
          title: "Resize, compress, convert",
          description: "Resize to 1600px, compress, then export WebP.",
          steps: ["image-resize", "image-compress", "image-convert"],
        },
        {
          id: "image-to-pdf",
          title: "Image to PDF",
          description: "Compress the image and wrap it in a PDF.",
          steps: ["image-compress", "images-to-pdf"],
        },
      ];
    case "Pdf":
      return [
        {
          id: "pdf-cleanup",
          title: "Compress and split",
          description: "Shrink the file, then split it into single pages.",
          steps: ["pdf-compress", "pdf-split"],
        },
        {
          id: "pdf-to-images",
          title: "PDF to images",
          description: "Render pages to PNG, then optimize them.",
          steps: ["pdf-to-png", "image-compress"],
        },
      ];
    case "Csv":
      return [
        {
          id: "csv-cleanup",
          title: "Clean and convert",
          description: "Clean the table, then convert it to JSON.",
          steps: ["csv-cleaner", "csv-to-json"],
        },
      ];
    case "Json":
      return [
        {
          id: "json-cleanup",
          title: "Format and convert",
          description: "Sort keys, format, then export CSV.",
          steps: ["json-sort-keys", "json-formatter", "json-to-csv"],
        },
      ];
    case "Markdown":
      return [
        {
          id: "markdown-doc",
          title: "Markdown to PDF",
          description: "Format the Markdown, then export a PDF.",
          steps: ["markdown-formatter", "markdown-to-pdf"],
        },
      ];
    case "Audio":
      return [
        {
          id: "audio-web",
          title: "Normalize and convert",
          description: "Normalize loudness, then export MP3.",
          steps: ["normalize-audio", "audio-converter"],
        },
      ];
    case "Video":
      return [
        {
          id: "video-web",
          title: "Compress and convert",
          description: "Compress the video, then convert to WebM.",
          steps: ["video-compress", "video-converter"],
        },
      ];
    default:
      return [];
  }
}

export function mockDetect(name: string, text?: string): DetectionResult {
  const kind = text !== undefined ? detectKindFromText(name, text) : detectKindFromName(name);
  const byteSize = text !== undefined ? new TextEncoder().encode(text).length : 0;
  const isText = text !== undefined;

  return {
    source_name: isText ? name : fileBasename(name),
    path: isText ? null : name,
    byte_size: byteSize,
    detected_kind: kind,
    mime_type: isText ? "text/plain" : "application/octet-stream",
    format_label: KIND_LABELS[kind],
    stage: isText ? "preview-content" : "preview-extension",
    confidence: isText ? 0.82 : 0.9,
    magic_hex: "",
    details: [
      isText
        ? `Detected ${KIND_LABELS[kind]} from the pasted content`
        : `Detected from the .${name.split(".").pop() ?? "file"} extension`,
    ],
    suggested_tools: suggestionsFor(kind),
    suggested_pipelines: pipelinesFor(kind),
  };
}
