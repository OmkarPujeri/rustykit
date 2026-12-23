import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  Briefcase,
  ChevronRight,
  Code2,
  Cpu,
  Database,
  FileArchive,
  FileText,
  Film,
  Home as HomeIcon,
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
import { CategoryView } from "./components/CategoryView";
import { Home } from "./components/Home";
import type { PipelineSeed } from "./components/PipelineBuilder";
import { Button, EmptyState, Kbd } from "./components/ui";
import {
  ALL_CATEGORIES,
  CATEGORY_META,
  categoryCssVars,
  fileBasename,
} from "./lib/categories";
import { navigate, parseRoute, type Route } from "./lib/routing";
import {
  detectPath,
  detectText,
  getRuntimeStatus,
  isTauriRuntime,
  listTools,
  pickFiles,
  type RuntimeStatus,
} from "./lib/tauri";
import { auditContracts } from "./lib/toolContract";
import type {
  Category,
  StagedInput,
  SuggestedPipeline,
  ToolDefinition,
} from "./types/rustykit";

// Heavy workbench surfaces stay out of the Home startup bundle.
const ToolWorkspace = lazy(() =>
  import("./components/ToolWorkspace").then((m) => ({ default: m.ToolWorkspace }))
);
const PipelineBuilder = lazy(() =>
  import("./components/PipelineBuilder").then((m) => ({ default: m.PipelineBuilder }))
);
const RuntimeDepsModal = lazy(() =>
  import("./components/RuntimeDepsModal").then((m) => ({ default: m.RuntimeDepsModal }))
);
const CommandPalette = lazy(() =>
  import("./components/CommandPalette").then((m) => ({ default: m.CommandPalette }))
);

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

const RECENT_KEY = "rustykit.recentTools";
const THEME_KEY = "rustykit.theme";

export function App() {
  const [tools, setTools] = useState<ToolDefinition[]>([]);
  const [loadingTools, setLoadingTools] = useState(true);
  const [catalogNotice, setCatalogNotice] = useState<string | null>(null);

  const [route, setRoute] = useState<Route>(() => parseRoute(window.location.hash));
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [depsOpen, setDepsOpen] = useState(false);
  const [runtimeStatus, setRuntimeStatus] = useState<RuntimeStatus | null>(null);
  const [loadingRuntime, setLoadingRuntime] = useState(false);
  const [theme, setTheme] = useState<"dark" | "light">(() => {
    try {
      return localStorage.getItem(THEME_KEY) === "light" ? "light" : "dark";
    } catch {
      return "dark";
    }
  });

  const [recentSlugs, setRecentSlugs] = useState<string[]>(() => {
    try {
      const parsed = JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");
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

  const routeRef = useRef(route);
  routeRef.current = route;
  const mainRef = useRef<HTMLElement>(null);

  useEffect(() => {
    mainRef.current?.scrollTo({ top: 0 });
  }, [route]);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
    try {
      localStorage.setItem(THEME_KEY, theme);
    } catch {
      /* ignore */
    }
  }, [theme]);

  useEffect(() => {
    const onHash = () => setRoute(parseRoute(window.location.hash));
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  }, []);

  // Native builds load the catalog once over IPC. The bundled catalog.json is
  // only parsed in browser preview (dynamic import keeps it out of the Tauri boot path).
  useEffect(() => {
    let mounted = true;
    if (!isTauriRuntime()) {
      setCatalogNotice("Browser preview");
      import("./lib/catalog")
        .then(({ CATALOG }) => {
          if (!mounted) return;
          setTools(CATALOG);
          setLoadingTools(false);
        })
        .catch((err) => {
          if (!mounted) return;
          setCatalogNotice(`Preview catalog failed (${err instanceof Error ? err.message : String(err)})`);
          setLoadingTools(false);
        });
      return () => {
        mounted = false;
      };
    }
    listTools()
      .then((list) => {
        if (!mounted) return;
        if (list.length > 0) setTools(list);
        setCatalogNotice(null);
      })
      .catch((err) => {
        if (!mounted) return;
        setCatalogNotice(`Catalog error (${err instanceof Error ? err.message : String(err)})`);
      })
      .finally(() => {
        if (mounted) setLoadingTools(false);
      });
    return () => {
      mounted = false;
    };
  }, []);

  const refreshRuntimeStatus = useCallback(() => {
    if (!isTauriRuntime()) return;
    setLoadingRuntime(true);
    getRuntimeStatus()
      .then((res) => {
        if (res) setRuntimeStatus(res);
      })
      .catch(() => {
        /* ignore runtime check failure */
      })
      .finally(() => setLoadingRuntime(false));
  }, []);

  useEffect(() => {
    refreshRuntimeStatus();
  }, [refreshRuntimeStatus]);

  useEffect(() => {
    if (!import.meta.env.DEV) return;
    let cancelled = false;
    // Contracts are lazy-loaded with the workspace; import before auditing in dev.
    import("./lib/contracts")
      .then(() => {
        if (cancelled) return;
        const audit = auditContracts(tools);
        const debugWindow = window as unknown as {
          __rustykitContractAudit?: unknown;
          __rustykitTools?: string[];
        };
        debugWindow.__rustykitContractAudit = audit;
        debugWindow.__rustykitTools = tools.map((t) => t.slug);
        if (audit.missing.length > 0) {
          console.warn("rustyKit contract audit", audit);
        }
      })
      .catch(() => {
        /* ignore contract audit failure */
      });
    return () => {
      cancelled = true;
    };
  }, [tools]);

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

  const stagePaths = useCallback(async (paths: string[]) => {
    if (paths.length === 0) return;
    setDetectError(null);
    setDetecting(true);
    try {
      const detection = isTauriRuntime()
        ? await detectPath(paths[0])
        : (await import("./lib/catalog")).mockDetect(fileBasename(paths[0]));
      setStaged({ kind: paths.length > 1 ? "files" : "file", paths, detection });
      if (routeRef.current.kind !== "tool") navigate({ kind: "home" });
    } catch (err) {
      setDetectError(err instanceof Error ? err.message : String(err));
    } finally {
      setDetecting(false);
    }
  }, []);

  const stageText = useCallback(async (name: string, text: string) => {
    if (!text.trim()) return;
    setDetectError(null);
    setDetecting(true);
    try {
      const detection = isTauriRuntime()
        ? await detectText(name, text)
        : (await import("./lib/catalog")).mockDetect(name, text);
      setStaged({ kind: "text", text, detection });
      if (routeRef.current.kind !== "tool") navigate({ kind: "home" });
    } catch (err) {
      setDetectError(err instanceof Error ? err.message : String(err));
    } finally {
      setDetecting(false);
    }
  }, []);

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
          if (payload.paths?.length) void stagePaths(payload.paths);
        }
      })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {
        /* drag events are unavailable */
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [stagePaths]);

  const handlePickFiles = useCallback(async () => {
    if (!isTauriRuntime()) {
      setDetectError("Native file picker needs the desktop app. Paste text here instead.");
      return;
    }
    const picked = await pickFiles({ multiple: true, title: "Select files to inspect" });
    if (picked.length > 0) await stagePaths(picked);
  }, [stagePaths]);

  const openTool = useCallback((tool: ToolDefinition) => {
    navigate({ kind: "tool", slug: tool.slug });
    setRecentSlugs((prev) => {
      const next = [tool.slug, ...prev.filter((s) => s !== tool.slug)].slice(0, 12);
      try {
        localStorage.setItem(RECENT_KEY, JSON.stringify(next));
      } catch {
        /* ignore */
      }
      return next;
    });
  }, []);

  const openCategory = useCallback((category: Category) => {
    navigate({ kind: "category", category });
    window.scrollTo({ top: 0 });
  }, []);

  const launchPipeline = useCallback((pipeline: SuggestedPipeline, paths: string[]) => {
    setPipelineSeed({ title: pipeline.title, inputPaths: paths, stepSlugs: pipeline.steps });
    navigate({ kind: "pipeline" });
  }, []);

  const sendToolToPipeline = useCallback((tool: ToolDefinition, paths: string[]) => {
    setPipelineSeed({ title: tool.title, inputPaths: paths, stepSlugs: [tool.slug] });
    navigate({ kind: "pipeline" });
  }, []);

  const activeTool = useMemo(() => {
    if (route.kind !== "tool") return null;
    return tools.find((t) => t.slug === route.slug) ?? null;
  }, [route, tools]);

  const categoryCounts = useMemo(() => {
    const counts: Record<string, number> = {};
    for (const cat of ALL_CATEGORIES) counts[cat] = 0;
    for (const tool of tools) counts[tool.primary_category] = (counts[tool.primary_category] ?? 0) + 1;
    return counts;
  }, [tools]);

  const breadcrumb = useMemo(() => {
    if (route.kind === "tool" && activeTool) {
      return {
        back: { label: CATEGORY_META[activeTool.primary_category].label, onClick: () => openCategory(activeTool.primary_category) },
        current: activeTool.title,
      };
    }
    if (route.kind === "category") {
      return { back: { label: "Tools", onClick: () => navigate({ kind: "home" }) }, current: CATEGORY_META[route.category].label };
    }
    if (route.kind === "pipeline") {
      return { back: { label: "Tools", onClick: () => navigate({ kind: "home" }) }, current: "Pipeline Builder" };
    }
    return { back: null, current: "Home" };
  }, [route, activeTool, openCategory]);

  return (
    <div className="flex h-screen w-screen overflow-hidden" style={{ background: "var(--bg-canvas)", color: "var(--text-primary)" }}>
      <aside
        className="hidden w-[232px] shrink-0 flex-col justify-between overflow-hidden md:flex"
        style={{ background: "var(--bg-sidebar)", borderRight: "1px solid var(--border-subtle)" }}
      >
        <div className="flex min-h-0 flex-1 flex-col">
          <div className="flex items-center gap-2.5 px-4 py-3.5" style={{ borderBottom: "1px solid var(--border-subtle)" }}>
            <button type="button" onClick={() => navigate({ kind: "home" })} className="flex items-center gap-2.5 text-left cursor-pointer">
              <img src="/rustykit-logo.png" alt="rustyKit" className="rk-logo-hover h-7 w-7 shrink-0 rounded-md object-cover" style={{ border: "1px solid var(--border-strong)" }} />
              <div>
                <div className="text-[13px] font-semibold leading-none tracking-[-0.01em]">
                  rusty<span style={{ color: "var(--accent)" }}>Kit</span>
                </div>
                <div className="mt-1 text-[10.5px] tabular-nums" style={{ color: "var(--text-muted)" }}>
                  {loadingTools ? "Loading…" : `${tools.length} offline tools`}
                </div>
              </div>
            </button>
          </div>

          <div className="space-y-0.5 p-2">
            <button
              type="button"
              className="rk-navitem"
              data-active={route.kind === "home"}
              style={categoryCssVars("Images") as React.CSSProperties}
              onClick={() => navigate({ kind: "home" })}
            >
              <span
                className="rk-nav-icon flex h-6 w-6 shrink-0 items-center justify-center rounded-md"
                style={{ background: "rgba(232, 93, 42, 0.16)", color: "#f97316" }}
              >
                <HomeIcon className="h-3.5 w-3.5" />
              </span>
              Home
            </button>
            <button
              type="button"
              className="rk-navitem"
              data-active={route.kind === "pipeline"}
              style={categoryCssVars("Developer") as React.CSSProperties}
              onClick={() => navigate({ kind: "pipeline" })}
            >
              <span
                className="rk-nav-icon flex h-6 w-6 shrink-0 items-center justify-center rounded-md"
                style={{ background: "rgba(139, 92, 246, 0.16)", color: "#a78bfa" }}
              >
                <Waypoints className="h-3.5 w-3.5" />
              </span>
              Pipelines
            </button>
          </div>

          <div className="px-4 pb-1 pt-2 text-[10px] font-semibold uppercase tracking-[0.08em]" style={{ color: "var(--text-muted)" }}>
            Categories
          </div>
          <nav className="min-h-0 flex-1 space-y-0.5 overflow-y-auto p-2 pt-1">
            {ALL_CATEGORIES.map((catId) => {
              const Icon = CATEGORY_ICONS[catId];
              const meta = CATEGORY_META[catId];
              const active =
                (route.kind === "category" && route.category === catId) ||
                (route.kind === "tool" &&
                  activeTool?.primary_category === catId);
              return (
                <button
                  key={catId}
                  type="button"
                  className="rk-navitem"
                  data-active={active}
                  style={categoryCssVars(catId) as React.CSSProperties}
                  onClick={() => openCategory(catId)}
                >
                  <span
                    className="rk-nav-icon flex h-6 w-6 shrink-0 items-center justify-center rounded-md"
                    style={{
                      background: active ? "var(--cat-tint-strong)" : "var(--cat-tint)",
                      color: meta.accent,
                    }}
                  >
                    <Icon className="h-3.5 w-3.5" />
                  </span>
                  <span className="min-w-0 flex-1 truncate text-left">{meta.label}</span>
                  <span
                    className="rounded-full px-1.5 py-0.5 text-[10px] font-medium tabular-nums"
                    style={{
                      background: active ? "var(--cat-tint-strong)" : "transparent",
                      color: active ? meta.accent : "var(--text-muted)",
                    }}
                  >
                    {categoryCounts[catId] ?? 0}
                  </span>
                </button>
              );
            })}
          </nav>
        </div>

        <div className="flex items-center justify-between px-3 py-2.5" style={{ borderTop: "1px solid var(--border-subtle)" }}>
          <button
            type="button"
            onClick={() => {
              refreshRuntimeStatus();
              setDepsOpen(true);
            }}
            className="inline-flex cursor-pointer items-center gap-1.5 rounded-md px-1.5 py-1 text-[10.5px] transition hover:opacity-80"
            style={{ color: "var(--text-muted)" }}
            title="Inspect optional local packs & sidecars"
          >
            <span
              className="h-2 w-2 rounded-full"
              style={{
                background:
                  runtimeStatus &&
                  runtimeStatus.dependencies.some((d) => !d.available && !d.partial_fallback)
                    ? "var(--warning)"
                    : "var(--success)",
              }}
            />
            <Cpu className="h-3 w-3" style={{ color: "var(--success)" }} />
            <span>{isTauriRuntime() ? "Rust native" : "Preview"}</span>
          </button>
          <button
            type="button"
            onClick={() => setTheme((t) => (t === "dark" ? "light" : "dark"))}
            className="rk-iconbtn"
            aria-label={theme === "dark" ? "Switch to light theme" : "Switch to dark theme"}
            title="Toggle theme"
          >
            {theme === "dark" ? (
              <Moon className="rk-theme-spin h-3.5 w-3.5" style={{ color: "#a78bfa" }} />
            ) : (
              <Sun className="rk-theme-spin h-3.5 w-3.5" style={{ color: "#f59e0b" }} />
            )}
          </button>
        </div>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <header
          className="flex h-12 shrink-0 items-center justify-between gap-3 px-4"
          style={{ background: "var(--bg-sidebar)", borderBottom: "1px solid var(--border-subtle)" }}
        >
          <div className="flex min-w-0 items-center gap-1.5 text-[12px]">
            <button
              type="button"
              onClick={() => navigate({ kind: "home" })}
              className="rounded px-1.5 py-1 font-medium cursor-pointer md:hidden"
              style={{ color: "var(--text-secondary)" }}
            >
              rustyKit
            </button>
            {breadcrumb.back ? (
              <>
                <button
                  type="button"
                  onClick={breadcrumb.back.onClick}
                  className="hidden truncate rounded px-1.5 py-1 font-medium cursor-pointer sm:inline"
                  style={{ color: "var(--text-muted)" }}
                >
                  {breadcrumb.back.label}
                </button>
                <ChevronRight className="hidden h-3 w-3 shrink-0 sm:inline" style={{ color: "var(--text-muted)" }} />
              </>
            ) : null}
            <span className="truncate font-medium" style={{ color: "var(--text-primary)" }}>
              {breadcrumb.current}
            </span>
            {catalogNotice ? (
              <span className="hidden rounded px-1.5 py-0.5 text-[10px] lg:inline" style={{ background: "var(--warning-tint)", color: "var(--warning)" }}>
                {catalogNotice}
              </span>
            ) : null}
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            {staged?.detection ? (
              <div
                className="hidden items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px] lg:flex"
                style={{ background: "var(--accent-tint)", color: "var(--accent)" }}
              >
                <span className="max-w-[160px] truncate font-medium">{staged.detection.source_name}</span>
                <button type="button" onClick={() => setStaged(null)} aria-label="Clear staged input" className="cursor-pointer hover:opacity-75">
                  <X className="h-3 w-3" />
                </button>
              </div>
            ) : null}
            <button
              type="button"
              onClick={() => setPaletteOpen(true)}
              className="flex h-8 items-center gap-2 rounded-lg px-2.5 text-[11.5px] cursor-pointer"
              style={{ background: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}
            >
              <Search className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">Search tools</span>
              <Kbd>⌘K</Kbd>
            </button>
            <button
              type="button"
              onClick={() => setTheme((t) => (t === "dark" ? "light" : "dark"))}
              className="rk-iconbtn md:hidden"
              aria-label="Toggle theme"
            >
              {theme === "dark" ? <Moon className="h-3.5 w-3.5" /> : <Sun className="h-3.5 w-3.5" />}
            </button>
          </div>
        </header>

        <main ref={mainRef} className="min-h-0 flex-1 overflow-y-auto p-4 md:p-6">
          {route.kind === "home" ? (
            <Home
              tools={tools}
              staged={staged}
              isDragging={isDragging}
              detecting={detecting}
              detectError={detectError}
              recentSlugs={recentSlugs}
              onPickFiles={handlePickFiles}
              onDetectText={stageText}
              onClearStaged={() => setStaged(null)}
              onSelectTool={(tool) => openTool(tool)}
              onSelectCategory={openCategory}
              onLaunchPipeline={launchPipeline}
            />
          ) : null}

          {route.kind === "category" ? (
            <CategoryView category={route.category} tools={tools} onOpenTool={openTool} />
          ) : null}

          {route.kind === "tool" && activeTool ? (
            <Suspense fallback={<div className="p-6 text-[12px]" style={{ color: "var(--text-muted)" }}>Loading workspace…</div>}>
              <ToolWorkspace
                key={activeTool.slug}
                tool={activeTool}
                staged={staged}
                onSendToPipeline={sendToolToPipeline}
                runtimeStatus={runtimeStatus}
                onOpenRuntimeDeps={() => {
                  refreshRuntimeStatus();
                  setDepsOpen(true);
                }}
              />
            </Suspense>
          ) : null}

          {route.kind === "tool" && !activeTool ? (
            <EmptyState
              icon={<Search className="h-5 w-5" />}
              title={loadingTools ? "Loading tools…" : "Tool not found"}
              description={loadingTools ? "Reading the local catalog." : `No tool matches “${route.slug}”.`}
              action={<Button variant="secondary" onClick={() => navigate({ kind: "home" })}>Back to home</Button>}
            />
          ) : null}

          {route.kind === "pipeline" ? (
            <Suspense fallback={<div className="p-6 text-[12px]" style={{ color: "var(--text-muted)" }}>Loading pipeline builder…</div>}>
              <PipelineBuilder tools={tools} seed={pipelineSeed} onClearSeed={() => setPipelineSeed(null)} />
            </Suspense>
          ) : null}
        </main>
      </div>

      {isDragging ? (
        <div className="pointer-events-none fixed inset-0 z-40 flex items-center justify-center p-8" style={{ background: "rgba(9,9,11,0.7)", backdropFilter: "blur(4px)" }}>
          <div className="flex flex-col items-center gap-2.5 rounded-xl px-10 py-8" style={{ border: "2px dashed var(--accent)", background: "var(--bg-surface)" }}>
            <Upload className="h-8 w-8" style={{ color: "var(--accent)" }} />
            <div className="text-[15px] font-semibold">Drop to inspect</div>
            <div className="text-[11.5px]" style={{ color: "var(--text-secondary)" }}>
              Native detection · 100% offline
            </div>
          </div>
        </div>
      ) : null}

      {paletteOpen ? (
        <Suspense fallback={null}>
          <CommandPalette
            open={paletteOpen}
            tools={tools}
            recentSlugs={recentSlugs}
            onClose={() => setPaletteOpen(false)}
            onSelectTool={openTool}
            onNavigateHome={() => navigate({ kind: "home" })}
            onNavigatePipeline={() => navigate({ kind: "pipeline" })}
            onNavigateCategory={openCategory}
          />
        </Suspense>
      ) : null}

      {depsOpen ? (
        <Suspense fallback={null}>
          <RuntimeDepsModal
            open={depsOpen}
            status={runtimeStatus}
            loading={loadingRuntime}
            onRefresh={refreshRuntimeStatus}
            onStatusChange={setRuntimeStatus}
            onClose={() => setDepsOpen(false)}
          />
        </Suspense>
      ) : null}
    </div>
  );
}

export default App;
