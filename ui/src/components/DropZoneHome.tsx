import { useMemo, useState } from "react";
import {
  ArrowRight,
  Briefcase,
  ClipboardPaste,
  Code2,
  Database,
  FileArchive,
  FileSearch,
  FileText,
  Film,
  FolderOpen,
  Image as ImageIcon,
  Layers,
  Palette,
  Share2,
  Shield,
  Type,
  Upload,
  Waypoints,
  Wrench,
  X,
} from "lucide-react";
import {
  ALL_CATEGORIES,
  CATEGORY_META,
  formatBytes,
} from "../lib/categories";
import type {
  Category,
  DetectionResult,
  StagedInput,
  SuggestedPipeline,
  ToolDefinition,
} from "../types/rustykit";

interface DropZoneHomeProps {
  tools: ToolDefinition[];
  staged: StagedInput | null;
  isDragging: boolean;
  detecting: boolean;
  detectError: string | null;
  onPickFiles: () => void;
  onDetectText: (name: string, text: string) => void;
  onClearStaged: () => void;
  onSelectTool: (tool: ToolDefinition, withStaged?: boolean) => void;
  onSelectCategory: (category: Category) => void;
  onLaunchPipeline: (pipeline: SuggestedPipeline, paths: string[]) => void;
}

const CATEGORY_ICONS: Record<Category, typeof Layers> = {
  Images: ImageIcon,
  Pdf: FileText,
  Data: Database,
  Developer: Code2,
  Text: Type,
  Design: Palette,
  Files: FileArchive,
  Utilities: Wrench,
  Business: Briefcase,
  Social: Share2,
  Security: Shield,
  Media: Film,
};

const POPULAR_SLUGS = [
  "json-formatter",
  "image-convert",
  "pdf-merge",
  "sha256-hash",
  "qr-code-generator",
  "csv-to-json",
  "jwt-decoder",
  "zip-create",
];

export function DropZoneHome({
  tools,
  staged,
  isDragging,
  detecting,
  detectError,
  onPickFiles,
  onDetectText,
  onClearStaged,
  onSelectTool,
  onSelectCategory,
  onLaunchPipeline,
}: DropZoneHomeProps) {
  const [pasteMode, setPasteMode] = useState(false);
  const [pasteText, setPasteText] = useState("");
  const [localDragOver, setLocalDragOver] = useState(false);

  const toolBySlug = useMemo(() => {
    const map = new Map<string, ToolDefinition>();
    for (const t of tools) map.set(t.slug, t);
    return map;
  }, [tools]);

  const categoryCounts = useMemo(() => {
    const counts: Record<string, number> = {};
    for (const cat of ALL_CATEGORIES) counts[cat] = 0;
    for (const t of tools) {
      counts[t.primary_category] = (counts[t.primary_category] ?? 0) + 1;
    }
    return counts;
  }, [tools]);

  const popularTools = useMemo(() => {
    const found = POPULAR_SLUGS.map((s) => toolBySlug.get(s)).filter(
      (t): t is ToolDefinition => Boolean(t)
    );
    return found.length >= 4 ? found : tools.slice(0, 8);
  }, [toolBySlug, tools]);

  const detection: DetectionResult | undefined = staged?.detection;

  const handlePasteSubmit = () => {
    if (!pasteText.trim()) return;
    onDetectText("clipboard-input.txt", pasteText);
    setPasteMode(false);
  };

  const activeDrop = isDragging || localDragOver;

  return (
    <div className="mx-auto max-w-6xl space-y-6 pb-12">
      {/* Universal Drop Zone */}
      <section
        onDragOver={(e) => {
          e.preventDefault();
          setLocalDragOver(true);
        }}
        onDragLeave={() => setLocalDragOver(false)}
        onDrop={(e) => {
          e.preventDefault();
          setLocalDragOver(false);
          const text = e.dataTransfer.getData("text/plain");
          if (text && text.trim()) {
            onDetectText("dropped-text.txt", text);
            return;
          }
          const file = e.dataTransfer.files?.[0];
          if (file) {
            file.text().then((content) => {
              onDetectText(file.name, content.slice(0, 120_000));
            });
          }
        }}
        onPaste={(e) => {
          if (pasteMode) return;
          const text = e.clipboardData.getData("text/plain");
          if (text && text.trim()) {
            onDetectText("pasted-snippet.txt", text);
          }
        }}
        className="relative overflow-hidden transition-all"
        style={{
          background: activeDrop
            ? "var(--accent-tint)"
            : "var(--bg-surface)",
          backgroundImage: activeDrop ? undefined : "var(--hero-glow)",
          border: activeDrop
            ? "1.5px dashed var(--accent)"
            : "1px solid var(--border-strong)",
          borderRadius: "var(--radius-lg)",
        }}
      >
        <div className="p-6 md:p-7">
          <div className="flex flex-col gap-5 md:flex-row md:items-center md:justify-between">
            <div className="space-y-1.5">
              <h1
                className="text-xl font-semibold tracking-tight md:text-2xl"
                style={{ color: "var(--text-primary)" }}
              >
                Drop a file to get started
              </h1>
              <p
                className="max-w-xl text-sm leading-relaxed"
                style={{ color: "var(--text-secondary)" }}
              >
                PDFs, images, archives, audio, video, or code — pick a file or
                drop it anywhere in this window. Everything stays 100% private
                on your device.
              </p>
            </div>

            <div className="flex flex-wrap items-center gap-2.5 shrink-0">
              <button
                type="button"
                onClick={onPickFiles}
                className="rk-btn-primary inline-flex items-center gap-2 rounded-lg px-4 py-2.5 text-sm font-medium cursor-pointer"
              >
                <FolderOpen className="h-4 w-4" />
                Select File(s)
              </button>
              <button
                type="button"
                onClick={() => setPasteMode((v) => !v)}
                className="rk-btn-secondary inline-flex items-center gap-2 rounded-lg px-3.5 py-2.5 text-sm font-medium cursor-pointer"
              >
                <ClipboardPaste className="h-4 w-4" />
                {pasteMode ? "Close Paste Box" : "Paste Text / Code"}
              </button>
            </div>
          </div>

          {/* Interactive Drag / Click Drop Well */}
          {!pasteMode && !detection && (
            <button
              type="button"
              onClick={onPickFiles}
              className="rk-drop-well mt-5 flex w-full items-center justify-center gap-3 rounded-xl py-6 px-4 text-xs cursor-pointer"
              style={{
                borderColor: activeDrop ? "var(--accent)" : undefined,
                color: activeDrop ? "var(--accent)" : "var(--text-secondary)",
              }}
            >
              <span
                className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg"
                style={{
                  background: "var(--accent-tint)",
                  color: "var(--accent)",
                }}
              >
                <Upload className="h-4 w-4" />
              </span>
              <span className="font-medium">
                {detecting
                  ? "Inspecting your file..."
                  : "Drop files anywhere, click to browse, or press ⌘V / Ctrl+V to paste text"}
              </span>
            </button>
          )}

          {/* Inline Paste Textarea */}
          {pasteMode && (
            <div className="mt-4 space-y-2.5">
              <textarea
                value={pasteText}
                onChange={(e) => setPasteText(e.target.value)}
                rows={5}
                placeholder="Paste JSON, CSV, YAML, XML, SQL, JWT, SVG, Base64, Markdown, or plain text..."
                className="w-full rounded-lg p-3 text-xs font-mono-code outline-none resize-y"
                style={{
                  background: "var(--bg-canvas)",
                  color: "var(--text-primary)",
                  border: "1px solid var(--border-strong)",
                }}
              />
              <div className="flex items-center justify-end gap-2">
                <button
                  type="button"
                  onClick={() => {
                    setPasteText("");
                    setPasteMode(false);
                  }}
                  className="rounded-lg px-3 py-1.5 text-xs font-medium cursor-pointer"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Cancel
                </button>
                <button
                  type="button"
                  onClick={handlePasteSubmit}
                  disabled={!pasteText.trim() || detecting}
                  className="inline-flex items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-xs font-medium text-white disabled:opacity-50 cursor-pointer"
                  style={{ background: "var(--accent)" }}
                >
                  <FileSearch className="h-3.5 w-3.5" />
                  Detect &amp; Suggest Tools
                </button>
              </div>
            </div>
          )}

          {detectError && (
            <div
              className="mt-4 rounded-lg px-3.5 py-2.5 text-xs"
              style={{
                background: "rgba(239, 68, 68, 0.12)",
                color: "var(--danger)",
                border: "1px solid rgba(239, 68, 68, 0.3)",
              }}
            >
              {detectError}
            </div>
          )}
        </div>
      </section>

      {/* Clean Staged File Action Bar (iLovePDF-style — zero SHA/hex jargon) */}
      {detection && (
        <section
          className="space-y-5 p-5 md:p-6"
          style={{
            background: "var(--bg-surface)",
            border: "1px solid var(--border-strong)",
            borderRadius: "var(--radius-lg)",
          }}
        >
          <div className="flex flex-wrap items-center justify-between gap-4 pb-4" style={{ borderBottom: "1px solid var(--border-subtle)" }}>
            <div className="flex items-center gap-3 min-w-0">
              <div
                className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl"
                style={{
                  background: "var(--accent-tint)",
                  color: "var(--accent)",
                }}
              >
                <FileText className="h-5 w-5" />
              </div>
              <div className="min-w-0">
                <h2
                  className="truncate text-base font-semibold"
                  style={{ color: "var(--text-primary)" }}
                >
                  {detection.source_name}
                </h2>
                <div
                  className="mt-0.5 flex flex-wrap items-center gap-2 text-xs"
                  style={{ color: "var(--text-secondary)" }}
                >
                  <span className="font-medium" style={{ color: "var(--accent)" }}>
                    {detection.format_label}
                  </span>
                  <span>·</span>
                  <span className="tabular-nums">{formatBytes(detection.byte_size)}</span>
                  {staged?.paths && staged.paths.length > 1 && (
                    <>
                      <span>·</span>
                      <span className="tabular-nums">{staged.paths.length} files selected</span>
                    </>
                  )}
                </div>
              </div>
            </div>

            <button
              type="button"
              onClick={onClearStaged}
              className="rk-btn-secondary inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium cursor-pointer"
              title="Remove file"
            >
              <X className="h-3.5 w-3.5" />
              Remove
            </button>
          </div>

          {/* Clean Action Grid */}
          {detection.suggested_tools.length > 0 && (
            <div className="space-y-3">
              <div className="text-xs font-semibold uppercase tracking-wider" style={{ color: "var(--text-muted)" }}>
                Choose what you want to do
              </div>
              <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
                {detection.suggested_tools.slice(0, 8).map((st) => {
                  const fullTool = toolBySlug.get(st.slug);
                  return (
                    <button
                      key={st.slug}
                      type="button"
                      onClick={() => {
                        if (fullTool) {
                          onSelectTool(fullTool, true);
                        }
                      }}
                      disabled={!fullTool}
                      className="rk-card flex flex-col justify-between rounded-xl p-3.5 text-left cursor-pointer disabled:opacity-50"
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span
                          className="text-sm font-semibold"
                          style={{ color: "var(--text-primary)" }}
                        >
                          {st.title}
                        </span>
                        <ArrowRight className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--accent)" }} />
                      </div>
                      <p
                        className="mt-1 text-xs line-clamp-2 leading-relaxed"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        {fullTool?.description ?? st.action_group}
                      </p>
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {/* Optional Workflows */}
          {detection.suggested_pipelines.length > 0 && (
            <div className="space-y-2.5 pt-3" style={{ borderTop: "1px solid var(--border-subtle)" }}>
              <div className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider" style={{ color: "var(--text-muted)" }}>
                <Waypoints className="h-3.5 w-3.5" style={{ color: "var(--accent)" }} />
                Multi-step Workflows
              </div>
              <div className="grid gap-2.5 md:grid-cols-2">
                {detection.suggested_pipelines.map((pipe) => (
                  <button
                    key={pipe.id}
                    type="button"
                    onClick={() =>
                      onLaunchPipeline(
                        pipe,
                        staged?.paths ?? (detection.path ? [detection.path] : [])
                      )
                    }
                    className="rk-card flex items-center justify-between gap-3 rounded-xl p-3.5 text-left cursor-pointer"
                  >
                    <div className="min-w-0 space-y-1">
                      <div
                        className="text-sm font-medium"
                        style={{ color: "var(--text-primary)" }}
                      >
                        {pipe.title}
                      </div>
                      <div
                        className="text-xs"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        {pipe.description}
                      </div>
                    </div>
                    <ArrowRight
                      className="h-4 w-4 shrink-0"
                      style={{ color: "var(--accent)" }}
                    />
                  </button>
                ))}
              </div>
            </div>
          )}
        </section>
      )}

      {/* Quick-Access Popular Tools */}
      <section className="space-y-3">
        <div className="flex items-center justify-between">
          <h2
            className="text-xs font-semibold uppercase tracking-wider"
            style={{ color: "var(--text-muted)" }}
          >
            Quick-Access Tools
          </h2>
          <span className="text-xs" style={{ color: "var(--text-muted)" }}>
            Press <kbd className="font-mono-code">⌘K</kbd> to search all {tools.length}
          </span>
        </div>
        <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
          {popularTools.map((tool) => {
            const cat = CATEGORY_META[tool.primary_category];
            return (
              <button
                key={tool.slug}
                type="button"
                onClick={() => onSelectTool(tool, false)}
                className="rk-card flex flex-col justify-between rounded-xl p-3.5 text-left cursor-pointer"
              >
                <div>
                  <div className="flex items-center justify-between gap-2">
                    <span
                      className="text-[11px] font-medium"
                      style={{ color: cat?.accent ?? "var(--accent)" }}
                    >
                      {cat?.label ?? tool.primary_category}
                    </span>
                    <span
                      className="text-[10px] font-mono-code"
                      style={{ color: "var(--text-muted)" }}
                    >
                      {tool.engine}
                    </span>
                  </div>
                  <div
                    className="mt-1 text-sm font-medium"
                    style={{ color: "var(--text-primary)" }}
                  >
                    {tool.title}
                  </div>
                  <p
                    className="mt-1 text-xs line-clamp-2"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {tool.description}
                  </p>
                </div>
              </button>
            );
          })}
        </div>
      </section>

      {/* 12 Category Grid */}
      <section className="space-y-3">
        <div className="flex items-center gap-2">
          <Layers className="h-3.5 w-3.5" style={{ color: "var(--text-muted)" }} />
          <h2
            className="text-xs font-semibold uppercase tracking-wider"
            style={{ color: "var(--text-muted)" }}
          >
            All Categories
          </h2>
        </div>
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {ALL_CATEGORIES.map((catId) => {
            const meta = CATEGORY_META[catId];
            const Icon = CATEGORY_ICONS[catId];
            const count = categoryCounts[catId] ?? 0;
            return (
              <button
                key={catId}
                type="button"
                onClick={() => onSelectCategory(catId)}
                className="rk-card flex items-start justify-between gap-3 rounded-xl p-4 text-left cursor-pointer"
              >
                <div className="flex items-start gap-3 min-w-0">
                  <div
                    className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg"
                    style={{
                      background: `${meta.accent}1f`,
                      color: meta.accent,
                      border: `1px solid ${meta.accent}38`,
                    }}
                  >
                    <Icon className="h-4 w-4" />
                  </div>
                  <div className="min-w-0">
                    <div
                      className="text-sm font-semibold"
                      style={{ color: "var(--text-primary)" }}
                    >
                      {meta.label}
                    </div>
                    <p
                      className="mt-0.5 text-xs line-clamp-2 leading-relaxed"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      {meta.shortDesc}
                    </p>
                  </div>
                </div>
                <span
                  className="shrink-0 rounded-md px-2 py-0.5 text-xs font-semibold tabular-nums"
                  style={{
                    background: "var(--bg-well)",
                    color: "var(--text-secondary)",
                    border: "1px solid var(--border-subtle)",
                  }}
                >
                  {count}
                </span>
              </button>
            );
          })}
        </div>
      </section>
    </div>
  );
}
