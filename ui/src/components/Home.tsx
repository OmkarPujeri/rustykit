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
import { Badge, Button, Panel, SectionLabel, Textarea } from "./ui";
import { ALL_CATEGORIES, CATEGORY_META, categoryCssVars, formatBytes } from "../lib/categories";
import type {
  Category,
  DetectionResult,
  StagedInput,
  SuggestedPipeline,
  ToolDefinition,
} from "../types/rustykit";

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
  "pdf-merge",
  "image-compress",
  "json-formatter",
  "csv-to-json",
  "pdf-split",
  "image-convert",
  "hash-generator",
  "qr-generator",
];

interface HomeProps {
  tools: ToolDefinition[];
  staged: StagedInput | null;
  isDragging: boolean;
  detecting: boolean;
  detectError: string | null;
  recentSlugs: string[];
  onPickFiles: () => void;
  onDetectText: (name: string, text: string) => void;
  onClearStaged: () => void;
  onSelectTool: (tool: ToolDefinition, withStaged?: boolean) => void;
  onSelectCategory: (category: Category) => void;
  onLaunchPipeline: (pipeline: SuggestedPipeline, paths: string[]) => void;
}

export function Home({
  tools,
  staged,
  isDragging,
  detecting,
  detectError,
  recentSlugs,
  onPickFiles,
  onDetectText,
  onClearStaged,
  onSelectTool,
  onSelectCategory,
  onLaunchPipeline,
}: HomeProps) {
  const [pasteOpen, setPasteOpen] = useState(false);
  const [pasteText, setPasteText] = useState("");
  const [dragOver, setDragOver] = useState(false);

  const toolBySlug = useMemo(() => new Map(tools.map((t) => [t.slug, t])), [tools]);

  const counts = useMemo(() => {
    const map: Record<string, number> = {};
    for (const cat of ALL_CATEGORIES) map[cat] = 0;
    for (const tool of tools) map[tool.primary_category] = (map[tool.primary_category] ?? 0) + 1;
    return map;
  }, [tools]);

  const popular = useMemo(() => {
    const found = POPULAR_SLUGS.map((slug) => toolBySlug.get(slug)).filter(
      (t): t is ToolDefinition => Boolean(t)
    );
    return found.length >= 4 ? found : tools.slice(0, 8);
  }, [toolBySlug, tools]);

  const recent = useMemo(
    () =>
      recentSlugs
        .map((slug) => toolBySlug.get(slug))
        .filter((t): t is ToolDefinition => Boolean(t))
        .slice(0, 6),
    [recentSlugs, toolBySlug]
  );

  const detection: DetectionResult | undefined = staged?.detection;
  const active = isDragging || dragOver;

  return (
    <div className="rk-page-in mx-auto max-w-[1180px] space-y-6 pb-12">
      <section
        className={`relative overflow-hidden rounded-xl p-5 md:p-6 ${active ? "" : "rk-hero-mesh"}`}
        style={{
          backgroundColor: "var(--bg-surface)",
          border: `1px solid ${active ? "var(--accent)" : "var(--border-subtle)"}`,
          boxShadow: active ? "0 0 0 3px var(--accent-tint)" : undefined,
        }}
        onDragOver={(e) => {
          e.preventDefault();
          setDragOver(true);
        }}
        onDragLeave={() => setDragOver(false)}
        onPaste={(e) => {
          const target = e.target as HTMLElement;
          if (target.tagName === "TEXTAREA" || target.tagName === "INPUT") return;
          const text = e.clipboardData.getData("text/plain");
          if (text.trim()) onDetectText("pasted-snippet.txt", text);
        }}
        onDrop={(e) => {
          e.preventDefault();
          setDragOver(false);
          const text = e.dataTransfer.getData("text/plain");
          if (text && text.trim()) {
            onDetectText("pasted-snippet.txt", text);
            return;
          }
          const file = e.dataTransfer.files?.[0];
          if (file && /\.(txt|json|csv|tsv|md|markdown|xml|ya?ml|sql|html?|css|js|ts|log)$/i.test(file.name)) {
            file.text().then((content) => onDetectText(file.name, content.slice(0, 120_000)));
          }
        }}
      >
        <div className="flex flex-col gap-4 md:flex-row md:items-start md:justify-between">
          <div className="max-w-xl space-y-1.5">
            <div className="flex items-center gap-2">
              <Badge tone="accent">{tools.length || 551} offline tools</Badge>
              <span className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                No uploads. No accounts. No telemetry.
              </span>
            </div>
            <h1 className="text-[24px] font-semibold leading-tight tracking-[-0.02em]">
              Drop a file. Pick a tool. Done.
            </h1>
            <p className="text-[13px] leading-relaxed" style={{ color: "var(--text-secondary)" }}>
              Files, images, PDFs, data, code, audio, and video — every utility runs locally on
              your machine.
            </p>
          </div>
          <div className="flex shrink-0 flex-wrap items-center gap-2">
            <Button variant="primary" size="lg" onClick={onPickFiles}>
              <FolderOpen className="h-4 w-4" />
              Select files
            </Button>
            <Button variant="secondary" size="lg" onClick={() => setPasteOpen((v) => !v)}>
              <ClipboardPaste className="h-4 w-4" />
              Paste text
            </Button>
          </div>
        </div>

        {!pasteOpen ? (
          <button
            type="button"
            onClick={onPickFiles}
            data-dragging={active}
            className="rk-dropwell mt-4 flex w-full items-center justify-center gap-3 px-4 py-6 text-center cursor-pointer"
          >
            <span
              className="rk-drop-icon rk-float flex h-9 w-9 shrink-0 items-center justify-center rounded-xl"
              style={{
                background: "linear-gradient(135deg, rgba(232,93,42,0.22), rgba(139,92,246,0.20))",
                border: "1px solid var(--accent-border)",
                color: "var(--accent)",
              }}
            >
              <Upload className="h-4 w-4" />
            </span>
            <span className="text-[12.5px] font-medium" style={{ color: "var(--text-secondary)" }}>
              {detecting
                ? "Inspecting your file…"
                : "Drop files anywhere, click to browse, or press ⌘V / Ctrl+V to paste"}
            </span>
          </button>
        ) : (
          <div className="mt-4 space-y-2">
            <Textarea
              rows={5}
              mono
              autoFocus
              value={pasteText}
              aria-label="Paste text to detect tools"
              placeholder="Paste JSON, CSV, YAML, XML, SQL, JWT, SVG, Base64, Markdown, or plain text…"
              onChange={(e) => setPasteText(e.target.value)}
            />
            <div className="flex justify-end gap-1.5">
              <Button
                variant="ghost"
                size="sm"
                onClick={() => {
                  setPasteOpen(false);
                  setPasteText("");
                }}
              >
                Cancel
              </Button>
              <Button
                variant="primary"
                size="sm"
                disabled={!pasteText.trim() || detecting}
                onClick={() => {
                  onDetectText("clipboard-input.txt", pasteText);
                  setPasteOpen(false);
                  setPasteText("");
                }}
              >
                <FileSearch className="h-3.5 w-3.5" />
                Detect tools
              </Button>
            </div>
          </div>
        )}

        {detectError ? (
          <div className="mt-3">
            <p className="text-[11.5px]" style={{ color: "var(--danger)" }}>
              {detectError}
            </p>
          </div>
        ) : null}
      </section>

      {detection ? (
        <section className="space-y-3">
          <Panel>
            <div className="flex flex-wrap items-center justify-between gap-3 p-4">
              <div className="flex min-w-0 items-center gap-3">
                <div
                  className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg"
                  style={{ background: "var(--accent-tint)", color: "var(--accent)" }}
                >
                  <FileText className="h-4 w-4" />
                </div>
                <div className="min-w-0">
                  <div className="truncate text-[14px] font-semibold" style={{ color: "var(--text-primary)" }}>
                    {detection.source_name}
                  </div>
                  <div className="mt-0.5 flex flex-wrap items-center gap-2 text-[11.5px]" style={{ color: "var(--text-secondary)" }}>
                    <span className="font-medium" style={{ color: "var(--accent)" }}>
                      {detection.format_label}
                    </span>
                    {detection.byte_size > 0 ? (
                      <>
                        <span style={{ color: "var(--text-muted)" }}>·</span>
                        <span className="tabular-nums">{formatBytes(detection.byte_size)}</span>
                      </>
                    ) : null}
                    {staged?.paths && staged.paths.length > 1 ? (
                      <>
                        <span style={{ color: "var(--text-muted)" }}>·</span>
                        <span className="tabular-nums">{staged.paths.length} files</span>
                      </>
                    ) : null}
                  </div>
                </div>
              </div>
              <Button variant="secondary" size="sm" onClick={onClearStaged}>
                <X className="h-3.5 w-3.5" />
                Remove
              </Button>
            </div>

            {detection.suggested_tools.length > 0 ? (
              <div className="border-t p-4" style={{ borderColor: "var(--border-subtle)" }}>
                <SectionLabel>What do you want to do?</SectionLabel>
                <div className="mt-2.5 grid gap-1.5 sm:grid-cols-2 lg:grid-cols-4">
                  {detection.suggested_tools.slice(0, 8).map((suggestion, idx) => {
                    const full = toolBySlug.get(suggestion.slug);
                    const CatIcon = full ? CATEGORY_ICONS[full.primary_category] : Layers;
                    return (
                      <button
                        key={suggestion.slug}
                        type="button"
                        disabled={!full}
                        onClick={() => full && onSelectTool(full, true)}
                        className="rk-card rk-pop-in flex items-start justify-between gap-2.5 p-3 text-left cursor-pointer disabled:opacity-50"
                        style={{
                          ...(full ? categoryCssVars(full.primary_category) : {}),
                          animationDelay: `${idx * 35}ms`,
                        } as React.CSSProperties}
                      >
                        <div className="flex min-w-0 items-start gap-2.5">
                          <span className="rk-card-icon mt-0.5 h-8 w-8 shrink-0">
                            <CatIcon className="h-4 w-4" />
                          </span>
                          <div className="min-w-0">
                            <div className="truncate text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                              {suggestion.title}
                            </div>
                            <p className="mt-0.5 line-clamp-2 text-[11px]" style={{ color: "var(--text-muted)" }}>
                              {full?.description ?? suggestion.action_group}
                            </p>
                          </div>
                        </div>
                        <ArrowRight className="rk-card-arrow mt-1 h-3.5 w-3.5 shrink-0" style={{ color: "var(--cat-accent, var(--accent))" }} />
                      </button>
                    );
                  })}
                </div>
              </div>
            ) : null}

            {detection.suggested_pipelines.length > 0 ? (
              <div className="border-t p-4" style={{ borderColor: "var(--border-subtle)" }}>
                <div className="flex items-center gap-1.5">
                  <Waypoints className="h-3 w-3" style={{ color: "var(--accent)" }} />
                  <SectionLabel>Multi-step workflows</SectionLabel>
                </div>
                <div className="mt-2.5 grid gap-1.5 md:grid-cols-2">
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
                      className="rk-card flex items-center justify-between gap-3 p-3 text-left cursor-pointer"
                    >
                      <div className="min-w-0">
                        <div className="text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                          {pipe.title}
                        </div>
                        <div className="mt-0.5 text-[11px]" style={{ color: "var(--text-muted)" }}>
                          {pipe.description}
                        </div>
                      </div>
                      <ArrowRight className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--accent)" }} />
                    </button>
                  ))}
                </div>
              </div>
            ) : null}
          </Panel>
        </section>
      ) : null}

      {recent.length > 0 ? (
        <section className="space-y-2.5">
          <div className="flex items-center justify-between">
            <SectionLabel>Recent</SectionLabel>
            <span className="text-[11px]" style={{ color: "var(--text-muted)" }}>
              {recent.length} tool{recent.length === 1 ? "" : "s"}
            </span>
          </div>
          <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
            {recent.map((tool, idx) => {
              const Icon = CATEGORY_ICONS[tool.primary_category];
              return (
                <button
                  key={tool.slug}
                  type="button"
                  onClick={() => onSelectTool(tool)}
                  className="rk-card rk-pop-in flex items-center justify-between gap-2.5 p-3 text-left cursor-pointer"
                  style={{ ...categoryCssVars(tool.primary_category), animationDelay: `${idx * 35}ms` } as React.CSSProperties}
                >
                  <div className="flex min-w-0 items-center gap-2.5">
                    <span className="rk-card-icon h-8 w-8 shrink-0">
                      <Icon className="h-4 w-4" />
                    </span>
                    <div className="min-w-0">
                      <div className="truncate text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                        {tool.title}
                      </div>
                      <div className="truncate text-[11px]" style={{ color: "var(--text-muted)" }}>
                        {tool.description}
                      </div>
                    </div>
                  </div>
                  <ArrowRight className="rk-card-arrow h-3.5 w-3.5 shrink-0" style={{ color: "var(--text-muted)" }} />
                </button>
              );
            })}
          </div>
        </section>
      ) : null}

      <section className="space-y-2.5">
        <div className="flex items-center justify-between">
          <SectionLabel>Popular tools</SectionLabel>
          <span className="text-[11px]" style={{ color: "var(--text-muted)" }}>
            Press ⌘K to search all {tools.length || 551}
          </span>
        </div>
        <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
          {popular.map((tool, idx) => {
            const Icon = CATEGORY_ICONS[tool.primary_category];
            return (
              <button
                key={tool.slug}
                type="button"
                onClick={() => onSelectTool(tool)}
                className="rk-card rk-pop-in flex flex-col gap-2 p-3.5 text-left cursor-pointer"
                style={{ ...categoryCssVars(tool.primary_category), animationDelay: `${idx * 35}ms` } as React.CSSProperties}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="rk-card-icon h-9 w-9 shrink-0">
                    <Icon className="h-4 w-4" />
                  </span>
                  <span className="rk-cat-pill rounded-full px-2 py-0.5 text-[10px] font-medium">
                    {CATEGORY_META[tool.primary_category]?.label ?? tool.primary_category}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-1">
                  <div className="truncate text-[13px] font-semibold" style={{ color: "var(--text-primary)" }}>
                    {tool.title}
                  </div>
                  <ArrowRight className="rk-card-arrow h-3.5 w-3.5 shrink-0" style={{ color: "var(--text-muted)" }} />
                </div>
                <p className="line-clamp-2 text-[11px] leading-snug" style={{ color: "var(--text-secondary)" }}>
                  {tool.description}
                </p>
              </button>
            );
          })}
        </div>
      </section>

      <section className="space-y-2.5">
        <SectionLabel>Browse by category</SectionLabel>
        <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
          {ALL_CATEGORIES.map((catId, idx) => {
            const meta = CATEGORY_META[catId];
            const Icon = CATEGORY_ICONS[catId];
            return (
              <button
                key={catId}
                type="button"
                onClick={() => onSelectCategory(catId)}
                className="rk-card rk-pop-in flex items-center gap-3 p-3.5 text-left cursor-pointer"
                style={{ ...categoryCssVars(catId), animationDelay: `${idx * 25}ms` } as React.CSSProperties}
              >
                <span className="rk-card-icon h-10 w-10 shrink-0">
                  <Icon className="h-[18px] w-[18px]" />
                </span>
                <div className="min-w-0 flex-1">
                  <div className="text-[13px] font-semibold" style={{ color: "var(--text-primary)" }}>
                    {meta.label}
                  </div>
                  <div className="truncate text-[11px]" style={{ color: "var(--text-muted)" }}>
                    {meta.shortDesc}
                  </div>
                </div>
                <span className="rk-cat-pill rounded-full px-2 py-0.5 text-[11px] font-semibold tabular-nums">
                  {counts[catId] ?? 0}
                </span>
              </button>
            );
          })}
        </div>
      </section>
    </div>
  );
}
