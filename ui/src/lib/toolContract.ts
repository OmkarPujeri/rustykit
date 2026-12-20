import type { InputKind, ToolDefinition } from "../types/rustykit";

export type InputMode = "file" | "multi-file" | "text" | "none" | "folder";

export type FieldType =
  | "text"
  | "number"
  | "select"
  | "segment"
  | "checkbox"
  | "password"
  | "range"
  | "textarea"
  | "date"
  | "items"
  | "color";

export interface FieldOption {
  value: string;
  label: string;
}

export interface FieldSpec {
  key: string;
  label: string;
  type: FieldType;
  placeholder?: string;
  helper?: string;
  unit?: string;
  required?: boolean;
  defaultValue?: string | number | boolean;
  options?: FieldOption[];
  min?: number;
  max?: number;
  step?: number;
  showIf?: (values: FieldValues) => boolean;
}

export type FieldValues = Record<string, string | boolean>;

export type ResultKind =
  | "image"
  | "images"
  | "pdf"
  | "file"
  | "files"
  | "text"
  | "code"
  | "json"
  | "table"
  | "keyvalue"
  | "audio"
  | "video"
  | "svg"
  | "chart"
  | "none";

export interface FileFilter {
  name: string;
  extensions: string[];
}

export interface ToolContract {
  input: InputMode;
  accepts?: FileFilter[];
  inputOptional?: boolean;
  minFiles?: number;
  inputLabel?: string;
  inputHint?: string;
  textLabel?: string;
  textPlaceholder?: string;
  textParamKey?: string;
  action: string;
  fields: FieldSpec[];
  resultKind: ResultKind;
  outputExt?: string;
  example?: { label: string; value: string };
  /** Optional coercion for string field values before they reach the engine. */
  coerce?: Record<string, "json" | "number-list" | "lines" | "key-value">;
  note?: string;
  interactive?: boolean;
}

export interface ResolvedContract extends ToolContract {
  source: "bespoke" | "family" | "engine-default";
}

/* ------------------------------- filters -------------------------------- */

export const IMAGE_FILTER: FileFilter[] = [
  {
    name: "Images",
    extensions: ["png", "jpg", "jpeg", "webp", "gif", "bmp", "ico", "avif", "tiff", "svg"],
  },
];
export const PHOTO_FILTER: FileFilter[] = [
  { name: "Photos", extensions: ["png", "jpg", "jpeg", "webp", "bmp", "avif", "tiff"] },
];
export const PDF_FILTER: FileFilter[] = [{ name: "PDF documents", extensions: ["pdf"] }];
export const AUDIO_FILTER: FileFilter[] = [
  { name: "Audio", extensions: ["wav", "mp3", "ogg", "flac", "m4a", "aac"] },
];
export const VIDEO_FILTER: FileFilter[] = [
  { name: "Video", extensions: ["mp4", "mov", "mkv", "webm", "avi"] },
];
export const MEDIA_FILTER: FileFilter[] = [
  { name: "Audio or video", extensions: ["wav", "mp3", "ogg", "flac", "m4a", "aac", "mp4", "mov", "mkv", "webm", "avi"] },
];
export const ZIP_FILTER: FileFilter[] = [{ name: "ZIP archives", extensions: ["zip"] }];
export const DXF_FILTER: FileFilter[] = [{ name: "AutoCAD DXF", extensions: ["dxf"] }];
export const OFFICE_FILTER: FileFilter[] = [
  { name: "Office documents", extensions: ["docx", "pptx", "doc", "ppt", "xlsx", "xls"] },
];
export const ANY_FILTER: FileFilter[] = [{ name: "All files", extensions: ["*"] }];

/* ------------------------------- field helpers -------------------------- */

export function opts(values: (string | [string, string])[]): FieldOption[] {
  return values.map((v) =>
    Array.isArray(v) ? { value: v[0], label: v[1] } : { value: v, label: v }
  );
}

type Extra = Partial<Omit<FieldSpec, "key" | "label" | "type">>;

export const txt = (key: string, label: string, extra: Extra = {}): FieldSpec => ({
  key,
  label,
  type: "text",
  ...extra,
});

export const num = (key: string, label: string, extra: Extra = {}): FieldSpec => ({
  key,
  label,
  type: "number",
  ...extra,
});

export const sel = (
  key: string,
  label: string,
  options: (string | [string, string])[],
  extra: Extra = {}
): FieldSpec => ({ key, label, type: "select", options: opts(options), ...extra });

export const seg = (
  key: string,
  label: string,
  options: (string | [string, string])[],
  extra: Extra = {}
): FieldSpec => ({ key, label, type: "segment", options: opts(options), ...extra });

export const chk = (key: string, label: string, defaultValue = false): FieldSpec => ({
  key,
  label,
  type: "checkbox",
  defaultValue,
});

export const pw = (key: string, label: string, extra: Extra = {}): FieldSpec => ({
  key,
  label,
  type: "password",
  ...extra,
});

export const rng = (
  key: string,
  label: string,
  min: number,
  max: number,
  extra: Extra = {}
): FieldSpec => ({ key, label, type: "range", min, max, ...extra });

export const area = (key: string, label: string, extra: Extra = {}): FieldSpec => ({
  key,
  label,
  type: "textarea",
  ...extra,
});

export const date = (key: string, label: string, extra: Extra = {}): FieldSpec => ({
  key,
  label,
  type: "date",
  ...extra,
});

export const items = (key: string, label: string, extra: Extra = {}): FieldSpec => ({
  key,
  label,
  type: "items",
  ...extra,
});

export const clr = (key: string, label: string, extra: Extra = {}): FieldSpec => ({
  key,
  label,
  type: "color",
  ...extra,
});

/* --------------------------- contract factories ------------------------- */

export function fileContract(
  accepts: FileFilter[],
  action: string,
  fields: FieldSpec[] = [],
  extra: Partial<ToolContract> = {}
): ToolContract {
  return { input: "file", accepts, action, fields, resultKind: "file", ...extra };
}

export function multiFileContract(
  accepts: FileFilter[],
  action: string,
  fields: FieldSpec[] = [],
  extra: Partial<ToolContract> = {}
): ToolContract {
  return { input: "multi-file", accepts, action, fields, resultKind: "files", ...extra };
}

export function textContract(
  action: string,
  fields: FieldSpec[] = [],
  extra: Partial<ToolContract> = {}
): ToolContract {
  return { input: "text", action, fields, resultKind: "text", ...extra };
}

export function formContract(
  action: string,
  fields: FieldSpec[],
  extra: Partial<ToolContract> = {}
): ToolContract {
  return { input: "none", action, fields, resultKind: "keyvalue", ...extra };
}

/* ------------------------------- resolution ----------------------------- */

const REGISTRY: Record<string, ToolContract> = {};
const SOURCES = new Map<string, ResolvedContract["source"]>();

export function registerContracts(
  table: Record<string, ToolContract>,
  source: "bespoke" | "family" = "bespoke"
) {
  for (const [mode, contract] of Object.entries(table)) {
    REGISTRY[mode] = contract;
    SOURCES.set(mode, source);
  }
}

const FILE_INPUTS: InputKind[] = [
  "Image",
  "Svg",
  "Pdf",
  "Archive",
  "Dxf",
  "Audio",
  "Video",
  "Font",
  "Encrypted",
  "Document",
  "Spreadsheet",
  "AnyFile",
];

function looksLikeFileTool(tool: ToolDefinition): boolean {
  return tool.accepted_inputs.some((kind) => FILE_INPUTS.includes(kind));
}

function engineDefault(tool: ToolDefinition): ToolContract {
  if (looksLikeFileTool(tool)) {
    const multi = tool.supports_batch;
    return {
      input: multi ? "multi-file" : "file",
      action: `Run ${tool.title}`,
      fields: [],
      resultKind: multi ? "files" : "file",
    };
  }
  return {
    input: "text",
    action: `Run ${tool.title}`,
    fields: [],
    resultKind: "text",
    textPlaceholder: "Paste or type input here…",
  };
}

export function resolveContract(tool: ToolDefinition): ResolvedContract {
  const exact = REGISTRY[tool.mode];
  if (exact) return { ...exact, source: SOURCES.get(tool.mode) ?? "bespoke" };
  const fallback = engineDefault(tool);
  return { ...fallback, source: "engine-default" };
}

export function contractCoverage(tools: ToolDefinition[]) {
  return tools.map((tool) => ({
    slug: tool.slug,
    mode: tool.mode,
    engine: tool.engine,
    title: tool.title,
    contract: resolveContract(tool),
  }));
}

export function auditContracts(tools: ToolDefinition[]) {
  const rows = contractCoverage(tools);
  const missing = rows.filter((r) => r.contract.source === "engine-default");
  const suspicious = rows.filter((r) => {
    const c = r.contract;
    const tool = toolByMode(tools, r.mode)!;
    if (c.input === "text" && c.textParamKey) return false;
    if (c.interactive || c.note) return false;
    if (looksLikeFileTool(tool) && c.input === "text") return true;
    return false;
  });
  return {
    total: rows.length,
    resolved: rows.length - missing.length,
    missing: missing.map((r) => `${r.engine}/${r.mode}`),
    suspicious: suspicious.map((r) => `${r.engine}/${r.mode}`),
  };
}

function toolByMode(tools: ToolDefinition[], mode: string): ToolDefinition | undefined {
  return tools.find((t) => t.mode === mode);
}
