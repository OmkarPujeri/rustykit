import type { Category, EngineId } from "../types/rustykit";

export const ALL_CATEGORIES: Category[] = [
  "Images",
  "Pdf",
  "Data",
  "Developer",
  "Text",
  "Design",
  "Files",
  "Utilities",
  "Business",
  "Social",
  "Security",
  "Media",
];

export interface CategoryMeta {
  id: Category;
  label: string;
  shortDesc: string;
  accent: string;
}

export const CATEGORY_META: Record<Category, CategoryMeta> = {
  Images: {
    id: "Images",
    label: "Images",
    shortDesc: "Convert, resize, compress, crop & inspect raster/vector images",
    accent: "#f97316",
  },
  Pdf: {
    id: "Pdf",
    label: "PDF",
    shortDesc: "Merge, split, rotate, watermark, compress & extract PDFs",
    accent: "#ef4444",
  },
  Data: {
    id: "Data",
    label: "Data",
    shortDesc: "Transform JSON, CSV, YAML, XML, TOML, SQL & tabular datasets",
    accent: "#3b82f6",
  },
  Developer: {
    id: "Developer",
    label: "Developer",
    shortDesc: "Formatters, regex, JWT, diff, HTTP, encoding & code utilities",
    accent: "#8b5cf6",
  },
  Text: {
    id: "Text",
    label: "Text",
    shortDesc: "Case conversion, stats, cleanup, markdown & string pipelines",
    accent: "#06b6d4",
  },
  Design: {
    id: "Design",
    label: "Design",
    shortDesc: "Color palettes, contrast, CSS generators, SVG & typography",
    accent: "#ec4899",
  },
  Files: {
    id: "Files",
    label: "Files & Archives",
    shortDesc: "ZIP/TAR archives, checksums, inspection & file detection",
    accent: "#eab308",
  },
  Utilities: {
    id: "Utilities",
    label: "Utilities",
    shortDesc: "QR codes, barcodes, unit converters, calculators & timers",
    accent: "#10b981",
  },
  Business: {
    id: "Business",
    label: "Business",
    shortDesc: "Invoices, financial math, margins, schedules & reporting",
    accent: "#6366f1",
  },
  Social: {
    id: "Social",
    label: "Social",
    shortDesc: "OpenGraph, aspect crops, captions, UTM & social assets",
    accent: "#f43f5e",
  },
  Security: {
    id: "Security",
    label: "Security & Crypto",
    shortDesc: "Hashing, HMAC, AES/ChaCha encryption, UUIDs & passwords",
    accent: "#14b8a6",
  },
  Media: {
    id: "Media",
    label: "Audio & Media",
    shortDesc: "Audio waveforms, metadata, conversion & media inspection",
    accent: "#a855f7",
  },
};

export const ENGINE_LABELS: Record<EngineId, string> = {
  Detect: "Detect Engine",
  Data: "Data Engine",
  Dev: "Dev Engine",
  Text: "Text Engine",
  Crypto: "Crypto Engine",
  Image: "Image Engine",
  Pdf: "PDF Engine",
  Archive: "Archive Engine",
  Barcodes: "Barcode Engine",
  Media: "Media Engine",
  Calc: "Calc Engine",
  Cad: "CAD Engine",
  WebPlayground: "Interactive Canvas",
};

export function isFileEngine(engine: EngineId, slug = ""): boolean {
  if (
    engine === "Image" ||
    engine === "Pdf" ||
    engine === "Archive" ||
    engine === "Cad" ||
    engine === "Media" ||
    engine === "Detect"
  ) {
    return true;
  }
  if (engine === "Crypto") {
    return (
      slug.includes("file") ||
      slug.includes("checksum") ||
      slug.includes("encrypt-file") ||
      slug.includes("decrypt-file")
    );
  }
  return false;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unitIdx = 0;
  while (value >= 1024 && unitIdx < units.length - 1) {
    value /= 1024;
    unitIdx++;
  }
  return `${value.toFixed(value >= 100 ? 0 : value >= 10 ? 1 : 2)} ${units[unitIdx]}`;
}

export function fileBasename(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function isImagePath(path: string): boolean {
  return /\.(png|jpe?g|webp|gif|bmp|svg|ico|avif)$/i.test(path);
}
