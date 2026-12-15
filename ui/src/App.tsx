import { useCallback, useEffect, useMemo, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  Briefcase,
  Code2,
  Cpu,
  Database,
  FileArchive,
  FileText,
  Film,
  Image as ImageIcon,
  Layers,
  Moon,
  Palette,
  Search,
  Share2,
  Shield,
  Sun,
  Type,
  Upload,
  Waypoints,
  Wrench,
  X,
} from "lucide-react";
import { CommandPalette } from "./components/CommandPalette";
import { DropZoneHome } from "./components/DropZoneHome";
import { PipelineBuilder, type PipelineSeed } from "./components/PipelineBuilder";
import { ToolWorkspace } from "./components/ToolWorkspace";
import { ALL_CATEGORIES, CATEGORY_META, ENGINE_LABELS, fileBasename } from "./lib/categories";
import { FALLBACK_TOOLS, mockDetectText } from "./lib/fallbackCatalog";
import { detectPath, detectText, isTauriRuntime, listTools, pickFiles } from "./lib/tauri";
import type {
  Category,
  StagedInput,
  SuggestedPipeline,
  ToolDefinition,
} from "./types/rustykit";

type ActiveView =
  | { kind: "home" }
  | { kind: "category"; category: Category }
  | { kind: "tool"; slug: string }
  | { kind: "pipeline" };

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

const RECENT_STORAGE_KEY = "rustykit.recentTools";
const THEME_STORAGE_KEY = "rustykit.theme";

export function App() {
  const [tools, setTools] = useState<ToolDefinition[]>([]);
  const [loadingTools, setLoadingTools] = useState(true);
  const [catalogNotice, setCatalogNotice] = useState<string | null>(null);

  const [view, setView] = useState<ActiveView>({ kind: "home" });
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [theme, setTheme] = useState<"dark" | "light">(() => {
    try {
      const saved = localStorage.getItem(THEME_STORAGE_KEY);
      return saved === "light" ? "light" : "dark";
    } catch {
      return "dark";
    }
  });

  const [recentSlugs, setRecentSlugs] = useState<string[]>(() => {
    try {
      const raw = localStorage.getItem(RECENT_STORAGE_KEY);
      const parsed = raw ? JSON.parse(raw) : [];
      return Array.isArray(parsed) ? parsed.slice(0, 12) : [];
    } catch {
      return [];
    }
  });

  const [staged, setStaged] = useState<StagedInput | null>(null);
  const [isDragging, setIsDragging] = useState(false);
  const [detecting, setDetecting] = useState(false);
  const [detectError, setDetectError] = useState<string | null>(null);
  const [pipelineSeed, setPipelineSeed] = useState<PipelineSeed | null>(null);

  // Category filter state
  const [categorySearch, setCategorySearch] = useState("");
  const [categoryEngineFilter, setCategoryEngineFilter] = useState<string>("ALL");

  // Apply theme attribute
  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
    try {
      localStorage.setItem(THEME_STORAGE_KEY, theme);
    } catch {
      // ignore storage errors
    }
  }, [theme]);

  // Load 551-tool catalog from Rust (or fallback in browser preview)
  useEffect(() => {
    let mounted = true;
    async function load() {
      if (!isTauriRuntime()) {
        if (mounted) {
          setTools(FALLBACK_TOOLS);
          setCatalogNotice("Browser Preview Mode (sample catalog)");
          setLoadingTools(false);
        }
        return;
      }
      try {
        const list = await listTools();
        if (mounted) {
          setTools(list);
          setCatalogNotice(null);
        }
      } catch (err) {
        if (mounted) {
          setTools(FALLBACK_TOOLS);
          setCatalogNotice(
            `Fallback catalog loaded (${err instanceof Error ? err.message : String(err)})`
          );
        }
      } finally {
        if (mounted) setLoadingTools(false);
      }
    }
    load();
    return () => {
      mounted = false;
    };
  }, []);

  // Global Cmd+K / Ctrl+K shortcut
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPaletteOpen((open) => !open);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const stageAndDetectPaths = useCallback(async (paths: string[]) => {
    if (paths.length === 0) return;
    setDetectError(null);
    setDetecting(true);
    try {
      const detection = isTauriRuntime()
        ? await detectPath(paths[0])
        : mockDetectText(fileBasename(paths[0]), paths[0]);
      setStaged({
        kind: paths.length > 1 ? "files" : "file",
        paths,
        detection,
      });
      setView({ kind: "home" });
    } catch (err) {
      setDetectError(err instanceof Error ? err.message : String(err));
    } finally {
      setDetecting(false);
    }
  }, []);

  const stageAndDetectText = useCallback(async (name: string, text: string) => {
    if (!text.trim()) return;
    setDetectError(null);
    setDetecting(true);
    try {
      const detection = isTauriRuntime()
        ? await detectText(name, text)
        : mockDetectText(name, text);
      setStaged({
        kind: "text",
        text,
        detection,
      });
      setView({ kind: "home" });
    } catch (err) {
      setDetectError(err instanceof Error ? err.message : String(err));
    } finally {
      setDetecting(false);
    }
  }, []);

  // Listen to Tauri native drag-and-drop events
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    getCurrentWebview()
      .onDragDropEvent(({ payload }) => {
        if (payload.type === "enter" || payload.type === "over") {
          setIsDragging(true);
        } else if (payload.type === "leave") {
          setIsDragging(false);
        } else if (payload.type === "drop") {
          setIsDragging(false);
          if (payload.paths && payload.paths.length > 0) {
            void stageAndDetectPaths(payload.paths);
          }
        }
      })
      .then((fn) => {
        if (cancelled) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {
        // Ignore if webview drag-drop is unavailable
      });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [stageAndDetectPaths]);

  const handlePickFiles = useCallback(async () => {
    if (!isTauriRuntime()) {
      setDetectError(
        "Native file picker requires the Tauri desktop runtime. Use 'Paste Text / Code' in browser preview."
      );
      return;
    }
    const picked = await pickFiles({
      multiple: true,
      title: "Select file(s) to inspect",
    });
    if (picked.length > 0) {
      await stageAndDetectPaths(picked);
    }
  }, [stageAndDetectPaths]);

  const openTool = useCallback((tool: ToolDefinition, keepStaged = false) => {
    if (!keepStaged) {
      // Keep staged input if user already dropped something, or leave as is
    }
    setView({ kind: "tool", slug: tool.slug });
    setRecentSlugs((prev) => {
      const next = [tool.slug, ...prev.filter((s) => s !== tool.slug)].slice(0, 12);
      try {
        localStorage.setItem(RECENT_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // ignore
      }
      return next;
    });
  }, []);

  const openCategory = useCallback((category: Category) => {
    setCategorySearch("");
    setCategoryEngineFilter("ALL");
    setView({ kind: "category", category });
  }, []);

  const handleLaunchSuggestedPipeline = useCallback(
    (pipeline: SuggestedPipeline, paths: string[]) => {
      setPipelineSeed({
        title: pipeline.title,
        inputPaths: paths,
        stepSlugs: pipeline.steps,
      });
      setView({ kind: "pipeline" });
    },
    []
  );

  const handleSendToolToPipeline = useCallback(
    (tool: ToolDefinition, paths: string[]) => {
      setPipelineSeed({
        title: tool.title,
        inputPaths: paths,
        stepSlugs: [tool.slug],
      });
      setView({ kind: "pipeline" });
    },
    []
  );

  const categoryCounts = useMemo(() => {
    const map: Record<string, number> = {};
    for (const c of ALL_CATEGORIES) map[c] = 0;
    for (const t of tools) {
      map[t.primary_category] = (map[t.primary_category] ?? 0) + 1;
    }
    return map;
  }, [tools]);

  const activeTool = useMemo(() => {
    if (view.kind !== "tool") return null;
    return tools.find((t) => t.slug === view.slug) ?? null;
  }, [view, tools]);

  const categoryTools = useMemo(() => {
    if (view.kind !== "category") return [];
    const q = categorySearch.trim().toLowerCase();
    return tools.filter((t) => {
      const inCat =
        t.primary_category === view.category ||
        t.categories.includes(view.category);
      if (!inCat) return false;
      if (categoryEngineFilter !== "ALL" && t.engine !== categoryEngineFilter) {
        return false;
      }
      if (!q) return true;
      return (
        t.title.toLowerCase().includes(q) ||
        t.slug.toLowerCase().includes(q) ||
        t.description.toLowerCase().includes(q) ||
        t.tags.some((tag) => tag.toLowerCase().includes(q))
      );
    });
  }, [view, tools, categorySearch, categoryEngineFilter]);

  const categoryEngines = useMemo(() => {
    if (view.kind !== "category") return [];
    const set = new Set<string>();
    for (const t of tools) {
      if (
        t.primary_category === view.category ||
        t.categories.includes(view.category)
      ) {
        set.add(t.engine);
      }
    }
    return Array.from(set).sort();
  }, [view, tools]);

  const headerTitle = useMemo(() => {
    if (view.kind === "home") return "Universal Drop Zone";
    if (view.kind === "pipeline") return "Pipeline Builder";
    if (view.kind === "category") return CATEGORY_META[view.category].label;
    return activeTool?.title ?? "Tool Studio";
  }, [view, activeTool]);

  return (
    <div
      className="flex h-screen w-screen overflow-hidden"
      style={{ background: "var(--bg-canvas)", color: "var(--text-primary)" }}
    >
      {/* Left Sidebar */}
      <aside
        className="flex w-62 shrink-0 flex-col justify-between overflow-hidden"
        style={{
          background: "var(--bg-sidebar)",
          borderRight: "1px solid var(--border-subtle)",
        }}
      >
        <div className="flex flex-col min-h-0 flex-1">
          {/* Brand */}
          <div
            className="flex items-center justify-between px-4 py-3.5"
            style={{ borderBottom: "1px solid var(--border-subtle)" }}
          >
            <button
              type="button"
              onClick={() => setView({ kind: "home" })}
              className="flex items-center gap-2.5 text-left rounded-lg cursor-pointer"
            >
              <img
                src="/rustykit-logo.png"
                alt="rustyKit"
                className="h-8 w-8 shrink-0 rounded-lg object-cover"
                style={{ border: "1px solid var(--border-strong)" }}
              />
              <div>
                <div className="text-sm font-semibold tracking-tight leading-none">
                  rusty<span style={{ color: "var(--accent)" }}>Kit</span>
                </div>
                <div
                  className="mt-1 text-[11px] tabular-nums"
                  style={{ color: "var(--text-muted)" }}
                >
                  {loadingTools ? "Loading..." : `${tools.length} offline tools`}
                </div>
              </div>
            </button>
          </div>

          {/* Primary Navigation */}
          <div className="p-2.5 space-y-1">
            <button
              type="button"
              onClick={() => setView({ kind: "home" })}
              className="rk-nav-item flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-xs font-medium cursor-pointer"
              style={{
                background:
                  view.kind === "home" ? "var(--accent-tint)" : undefined,
                color:
                  view.kind === "home" ? "var(--accent)" : "var(--text-primary)",
                border:
                  view.kind === "home"
                    ? "1px solid var(--accent-border)"
                    : "1px solid transparent",
              }}
            >
              <Layers className="h-4 w-4 shrink-0" />
              Universal Drop Zone
            </button>
            <button
              type="button"
              onClick={() => setView({ kind: "pipeline" })}
              className="rk-nav-item flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-xs font-medium cursor-pointer"
              style={{
                background:
                  view.kind === "pipeline" ? "var(--accent-tint)" : undefined,
                color:
                  view.kind === "pipeline"
                    ? "var(--accent)"
                    : "var(--text-primary)",
                border:
                  view.kind === "pipeline"
                    ? "1px solid var(--accent-border)"
                    : "1px solid transparent",
              }}
            >
              <Waypoints className="h-4 w-4 shrink-0" />
              Pipeline Builder
            </button>
          </div>

          {/* Categories */}
          <div
            className="px-4 pt-2 pb-1 text-[10px] font-semibold uppercase tracking-wider"
            style={{ color: "var(--text-muted)" }}
          >
            Categories
          </div>
          <nav className="flex-1 overflow-y-auto px-2.5 pb-3 space-y-0.5">
            {ALL_CATEGORIES.map((catId) => {
              const Icon = CATEGORY_ICONS[catId];
              const meta = CATEGORY_META[catId];
              const active =
                view.kind === "category" && view.category === catId;
              return (
                  <button
                    key={catId}
                    type="button"
                    onClick={() => openCategory(catId)}
                    className="rk-nav-item flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-xs cursor-pointer"
                    style={{
                      background: active ? "var(--bg-elevated)" : undefined,
                      color: active
                        ? "var(--text-primary)"
                        : "var(--text-secondary)",
                      fontWeight: active ? 600 : 400,
                    }}
                  >
                  <span className="flex items-center gap-2.5 truncate">
                    <Icon
                      className="h-3.5 w-3.5 shrink-0"
                      style={{ color: active ? meta.accent : "var(--text-muted)" }}
                    />
                    <span className="truncate">{meta.label}</span>
                  </span>
                  <span
                    className="text-[11px] tabular-nums"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {categoryCounts[catId] ?? 0}
                  </span>
                </button>
              );
            })}
          </nav>
        </div>

        {/* Bottom Theme Toggle & Runtime Status */}
        <div
          className="flex items-center justify-between px-3 py-2.5"
          style={{ borderTop: "1px solid var(--border-subtle)" }}
        >
          <span
            className="inline-flex items-center gap-1.5 text-[11px]"
            style={{ color: "var(--text-muted)" }}
          >
            <Cpu className="h-3.5 w-3.5" style={{ color: "var(--success)" }} />
            {isTauriRuntime() ? "Rust Native" : "Preview"}
          </span>
          <button
            type="button"
            onClick={() => setTheme((t) => (t === "dark" ? "light" : "dark"))}
            className="inline-flex items-center gap-1.5 rounded-md px-2 py-1 text-[11px] font-medium transition cursor-pointer"
            style={{
              background: "var(--bg-elevated)",
              color: "var(--text-secondary)",
              border: "1px solid var(--border-subtle)",
            }}
            title="Toggle light/dark theme"
          >
            {theme === "dark" ? (
              <>
                <Sun className="h-3.5 w-3.5" /> Light
              </>
            ) : (
              <>
                <Moon className="h-3.5 w-3.5" /> Dark
              </>
            )}
          </button>
        </div>
      </aside>

      {/* Main Column */}
      <div className="flex flex-1 flex-col min-w-0 overflow-hidden">
        {/* Top Header Bar */}
        <header
          className="flex h-14 shrink-0 items-center justify-between gap-4 px-5"
          style={{
            background: "var(--bg-sidebar)",
            borderBottom: "1px solid var(--border-subtle)",
          }}
        >
          <div className="flex items-center gap-2.5 min-w-0">
            <span
              className="truncate text-sm font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              {headerTitle}
            </span>
            {catalogNotice && (
              <span
                className="hidden md:inline-flex items-center rounded-full px-2 py-0.5 text-[10px] font-medium"
                style={{
                  background: "rgba(245, 158, 11, 0.14)",
                  color: "var(--warning)",
                }}
              >
                {catalogNotice}
              </span>
            )}
          </div>

          <div className="flex items-center gap-2.5">
            {staged?.detection && (
              <div
                className="hidden lg:flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px]"
                style={{
                  background: "var(--accent-tint)",
                  color: "var(--accent)",
                }}
              >
                <span className="max-w-[160px] truncate font-medium">
                  {staged.detection.source_name}
                </span>
                <button
                  type="button"
                  onClick={() => setStaged(null)}
                  className="hover:opacity-75 cursor-pointer"
                  title="Clear staged input"
                >
                  <X className="h-3 w-3" />
                </button>
              </div>
            )}

            <button
              type="button"
              onClick={() => setPaletteOpen(true)}
              className="rk-btn-secondary flex items-center gap-2.5 rounded-lg px-3 py-1.5 text-xs cursor-pointer"
              style={{ color: "var(--text-secondary)" }}
            >
              <Search className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">Search tools...</span>
              <kbd
                className="rounded px-1.5 py-0.5 text-[10px] font-mono-code"
                style={{
                  background: "var(--bg-surface)",
                  color: "var(--text-muted)",
                  border: "1px solid var(--border-subtle)",
                }}
              >
                ⌘K
              </kbd>
            </button>
          </div>
        </header>

        {/* Main Workspace Canvas */}
        <main className="flex-1 overflow-y-auto p-5 md:p-6">
          {view.kind === "home" && (
            <DropZoneHome
              tools={tools}
              staged={staged}
              isDragging={isDragging}
              detecting={detecting}
              detectError={detectError}
              onPickFiles={handlePickFiles}
              onDetectText={stageAndDetectText}
              onClearStaged={() => setStaged(null)}
              onSelectTool={openTool}
              onSelectCategory={openCategory}
              onLaunchPipeline={handleLaunchSuggestedPipeline}
            />
          )}

          {view.kind === "category" && (
            <div className="mx-auto max-w-6xl space-y-5 pb-12">
              <div className="flex flex-col gap-3 md:flex-row md:items-end md:justify-between">
                <div>
                  <h1 className="text-xl font-semibold tracking-tight">
                    {CATEGORY_META[view.category].label}
                  </h1>
                  <p
                    className="text-sm mt-0.5"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {CATEGORY_META[view.category].shortDesc}
                  </p>
                </div>

                <div className="flex items-center gap-2">
                  <div
                    className="flex items-center gap-2 rounded-lg px-3 py-1.5"
                    style={{
                      background: "var(--bg-surface)",
                      border: "1px solid var(--border-strong)",
                    }}
                  >
                    <Search
                      className="h-3.5 w-3.5"
                      style={{ color: "var(--text-muted)" }}
                    />
                    <input
                      type="text"
                      value={categorySearch}
                      onChange={(e) => setCategorySearch(e.target.value)}
                      placeholder={`Filter ${CATEGORY_META[view.category].label}...`}
                      className="w-44 bg-transparent text-xs outline-none"
                      style={{ color: "var(--text-primary)" }}
                    />
                  </div>
                </div>
              </div>

              {/* Engine filter pills */}
              {categoryEngines.length > 1 && (
                <div className="flex flex-wrap items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => setCategoryEngineFilter("ALL")}
                    className="rounded-full px-2.5 py-1 text-[11px] font-medium cursor-pointer"
                    style={{
                      background:
                        categoryEngineFilter === "ALL"
                          ? "var(--accent-tint)"
                          : "var(--bg-surface)",
                      color:
                        categoryEngineFilter === "ALL"
                          ? "var(--accent)"
                          : "var(--text-secondary)",
                      border: "1px solid var(--border-subtle)",
                    }}
                  >
                    All Engines
                  </button>
                  {categoryEngines.map((eng) => (
                    <button
                      key={eng}
                      type="button"
                      onClick={() => setCategoryEngineFilter(eng)}
                      className="rounded-full px-2.5 py-1 text-[11px] font-medium cursor-pointer"
                      style={{
                        background:
                          categoryEngineFilter === eng
                            ? "var(--accent-tint)"
                            : "var(--bg-surface)",
                        color:
                          categoryEngineFilter === eng
                            ? "var(--accent)"
                            : "var(--text-secondary)",
                        border: "1px solid var(--border-subtle)",
                      }}
                    >
                      {ENGINE_LABELS[eng as keyof typeof ENGINE_LABELS] ?? eng}
                    </button>
                  ))}
                </div>
              )}

              {/* Dense tool grid */}
              <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
                {categoryTools.map((tool) => (
                  <button
                    key={tool.slug}
                    type="button"
                    onClick={() => openTool(tool)}
                    className="rk-card flex flex-col justify-between rounded-xl p-3.5 text-left cursor-pointer"
                  >
                    <div>
                      <div className="flex items-start justify-between gap-2">
                        <span
                          className="text-sm font-medium"
                          style={{ color: "var(--text-primary)" }}
                        >
                          {tool.title}
                        </span>
                        <span
                          className="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-mono-code"
                          style={{
                            background: "var(--bg-elevated)",
                            color: "var(--text-muted)",
                          }}
                        >
                          {tool.engine}
                        </span>
                      </div>
                      <p
                        className="mt-1 text-xs line-clamp-2"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        {tool.description}
                      </p>
                    </div>
                    <div className="mt-2.5 flex items-center gap-1.5 flex-wrap">
                      {tool.supports_batch && (
                        <span
                          className="rounded px-1.5 py-0.5 text-[10px]"
                          style={{
                            background: "var(--bg-subtle)",
                            color: "var(--text-muted)",
                          }}
                        >
                          Batch
                        </span>
                      )}
                      {tool.supports_pipeline && (
                        <span
                          className="rounded px-1.5 py-0.5 text-[10px]"
                          style={{
                            background: "var(--bg-subtle)",
                            color: "var(--text-muted)",
                          }}
                        >
                          Pipeline
                        </span>
                      )}
                    </div>
                  </button>
                ))}
              </div>

              {categoryTools.length === 0 && (
                <div
                  className="rounded-xl py-12 text-center text-sm"
                  style={{
                    background: "var(--bg-surface)",
                    border: "1px solid var(--border-subtle)",
                    color: "var(--text-muted)",
                  }}
                >
                  No tools match this filter.
                </div>
              )}
            </div>
          )}

          {view.kind === "tool" && activeTool && (
            <ToolWorkspace
              tool={activeTool}
              staged={staged}
              onSendToPipeline={handleSendToolToPipeline}
            />
          )}

          {view.kind === "pipeline" && (
            <PipelineBuilder
              tools={tools}
              seed={pipelineSeed}
              onClearSeed={() => setPipelineSeed(null)}
            />
          )}
        </main>
      </div>

      {/* Global Tauri Drag Overlay */}
      {isDragging && (
        <div
          className="pointer-events-none fixed inset-0 z-40 flex items-center justify-center p-8"
          style={{
            background: "rgba(12, 13, 16, 0.72)",
            backdropFilter: "blur(4px)",
          }}
        >
          <div
            className="flex flex-col items-center gap-3 rounded-2xl border-2 border-dashed px-12 py-10"
            style={{
              borderColor: "var(--accent)",
              background: "var(--bg-surface)",
            }}
          >
            <Upload className="h-9 w-9" style={{ color: "var(--accent)" }} />
            <div className="text-lg font-semibold">
              Drop files to inspect with rustyKit
            </div>
            <div className="text-xs" style={{ color: "var(--text-secondary)" }}>
              3-stage native Rust format detection • 100% offline
            </div>
          </div>
        </div>
      )}

      {/* Command Palette (Cmd+K / Ctrl+K) */}
      <CommandPalette
        open={paletteOpen}
        tools={tools}
        recentSlugs={recentSlugs}
        onClose={() => setPaletteOpen(false)}
        onSelectTool={(t) => openTool(t)}
        onNavigateHome={() => setView({ kind: "home" })}
        onNavigatePipeline={() => setView({ kind: "pipeline" })}
      />
    </div>
  );
}

export default App;
