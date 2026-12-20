import { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowRight,
  Briefcase,
  Clock,
  Code2,
  CornerDownLeft,
  Database,
  FileArchive,
  FileText,
  Film,
  Home as HomeIcon,
  Image as ImageIcon,
  Layers,
  Palette,
  Search,
  Share2,
  Shield,
  Sparkles,
  Type,
  Waypoints,
  Wrench,
  X,
} from "lucide-react";
import { CATEGORY_META, categoryCssVars } from "../lib/categories";
import type { Category, ToolDefinition } from "../types/rustykit";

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

interface CommandPaletteProps {
  open: boolean;
  tools: ToolDefinition[];
  recentSlugs: string[];
  onClose: () => void;
  onSelectTool: (tool: ToolDefinition) => void;
  onNavigateHome: () => void;
  onNavigatePipeline: () => void;
  onNavigateCategory: (category: Category) => void;
}

type Entry =
  | { kind: "action"; id: string; title: string; subtitle: string; icon: "home" | "pipeline"; run: () => void }
  | { kind: "category"; category: Category; title: string; subtitle: string; count: number }
  | { kind: "tool"; tool: ToolDefinition; score: number };

function scoreTool(tool: ToolDefinition, raw: string): number {
  const q = raw.trim().toLowerCase();
  if (!q) return 0;
  const title = tool.title.toLowerCase();
  const slug = tool.slug.toLowerCase();
  const desc = tool.description.toLowerCase();
  const cat = tool.primary_category.toLowerCase();
  const engine = tool.engine.toLowerCase();
  const tags = tool.tags.join(" ").toLowerCase();

  if (slug === q || title === q) return 1000;
  if (title.startsWith(q)) return 600;
  if (slug.startsWith(q)) return 520;
  if (title.includes(q)) return 400;
  if (slug.includes(q)) return 360;

  let score = 0;
  for (const token of q.split(/\s+/).filter(Boolean)) {
    let matched = false;
    if (title.includes(token)) { score += 140; matched = true; }
    if (slug.includes(token)) { score += 110; matched = true; }
    if (tags.includes(token)) { score += 90; matched = true; }
    if (cat.includes(token) || engine.includes(token)) { score += 65; matched = true; }
    if (desc.includes(token)) { score += 45; matched = true; }
    if (!matched) {
      const hay = `${title} ${slug}`;
      let hi = 0;
      for (const ch of token) {
        const idx = hay.indexOf(ch, hi);
        if (idx === -1) return 0;
        hi = idx + 1;
      }
      score += 20;
    }
  }
  return score;
}

export function CommandPalette({
  open,
  tools,
  recentSlugs,
  onClose,
  onSelectTool,
  onNavigateHome,
  onNavigatePipeline,
  onNavigateCategory,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  const toolBySlug = useMemo(() => new Map(tools.map((t) => [t.slug, t])), [tools]);

  const categoryCounts = useMemo(() => {
    const counts = new Map<Category, number>();
    for (const tool of tools) {
      counts.set(tool.primary_category, (counts.get(tool.primary_category) ?? 0) + 1);
    }
    return counts;
  }, [tools]);

  const entries = useMemo<Entry[]>(() => {
    const trimmed = query.trim();
    if (!trimmed) {
      const actions: Entry[] = [
        {
          kind: "action",
          id: "home",
          title: "Home",
          subtitle: "Universal drop zone and recent tools",
          icon: "home",
          run: onNavigateHome,
        },
        {
          kind: "action",
          id: "pipeline",
          title: "Pipeline Builder",
          subtitle: "Chain tools into a repeatable workflow",
          icon: "pipeline",
          run: onNavigatePipeline,
        },
      ];

      const recents: Entry[] = recentSlugs
        .map((slug) => toolBySlug.get(slug))
        .filter((t): t is ToolDefinition => Boolean(t))
        .slice(0, 6)
        .map((tool) => ({ kind: "tool", tool, score: 100 }));

      const categories: Entry[] = [...categoryCounts.entries()]
        .sort((a, b) => CATEGORY_META[a[0]].label.localeCompare(CATEGORY_META[b[0]].label))
        .map(([category, count]) => ({
          kind: "category",
          category,
          title: CATEGORY_META[category].label,
          subtitle: CATEGORY_META[category].shortDesc,
          count,
        }));

      return [...actions, ...recents, ...categories];
    }

    return tools
      .map((tool) => ({ kind: "tool" as const, tool, score: scoreTool(tool, trimmed) }))
      .filter((entry) => entry.score > 0)
      .sort((a, b) => b.score - a.score)
      .slice(0, 50);
  }, [query, tools, recentSlugs, toolBySlug, categoryCounts, onNavigateHome, onNavigatePipeline]);

  useEffect(() => {
    if (open) {
      setQuery("");
      setActive(0);
      requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [open]);

  useEffect(() => {
    setActive(0);
  }, [query]);

  useEffect(() => {
    if (!open) return;
    listRef.current
      ?.querySelector<HTMLElement>(`[data-index="${active}"]`)
      ?.scrollIntoView({ block: "nearest" });
  }, [active, open]);

  if (!open) return null;

  const activate = (entry: Entry | undefined) => {
    if (!entry) return;
    if (entry.kind === "action") entry.run();
    else if (entry.kind === "category") onNavigateCategory(entry.category);
    else onSelectTool(entry.tool);
    onClose();
  };

  const headingFor = (idx: number): string | null => {
    if (query.trim()) return null;
    if (idx === 0) return "Quick actions";
    if (idx === 2 && recentSlugs.length > 0) return "Recent";
    const categoryStart = 2 + (recentSlugs.length > 0 ? Math.min(6, recentSlugs.length) : 0);
    if (idx === categoryStart) return "Categories";
    return null;
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center px-4 pt-[10vh]"
      style={{ background: "rgba(0,0,0,0.56)", backdropFilter: "blur(6px)" }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Search tools"
        className="flex max-h-[76vh] w-full max-w-2xl flex-col overflow-hidden rounded-xl shadow-2xl rk-fade-in"
        style={{ background: "var(--bg-surface)", border: "1px solid var(--border-strong)", boxShadow: "var(--shadow-pop)" }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            onClose();
          } else if (e.key === "ArrowDown") {
            e.preventDefault();
            setActive((prev) => (entries.length === 0 ? 0 : (prev + 1) % entries.length));
          } else if (e.key === "ArrowUp") {
            e.preventDefault();
            setActive((prev) => (entries.length === 0 ? 0 : (prev - 1 + entries.length) % entries.length));
          } else if (e.key === "Enter") {
            e.preventDefault();
            activate(entries[active]);
          }
        }}
      >
        <div
          className="rk-searchbar flex items-center gap-2.5 px-4 py-3"
          style={{ borderBottom: "1px solid var(--border-subtle)" }}
        >
          <Search className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
          <input
            ref={inputRef}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={`Search ${tools.length || 551} tools…`}
            aria-label="Search tools"
            className="w-full bg-transparent text-[14px] outline-none"
            style={{ color: "var(--text-primary)" }}
          />
          {query ? (
            <button type="button" onClick={() => setQuery("")} className="rk-iconbtn" aria-label="Clear search">
              <X className="h-3.5 w-3.5" />
            </button>
          ) : (
            <span className="rk-kbd">ESC</span>
          )}
        </div>

        <div ref={listRef} className="min-h-0 flex-1 overflow-y-auto p-1.5">
          {entries.length === 0 ? (
            <div className="flex flex-col items-center justify-center gap-1 py-12 text-center">
              <div className="text-[13px] font-medium">No tools match “{query}”</div>
              <div className="text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                Try a format (pdf, csv), an action (merge, hash), or a category.
              </div>
            </div>
          ) : (
            entries.map((entry, idx) => {
              const heading = headingFor(idx);
              const isActive = idx === active;
              return (
                <div key={entry.kind === "tool" ? entry.tool.slug : entry.kind === "category" ? entry.category : entry.id}>
                  {heading ? (
                    <div className="flex items-center gap-1.5 px-2.5 pb-1 pt-2.5 text-[10px] font-semibold uppercase tracking-[0.08em]" style={{ color: "var(--text-muted)" }}>
                      {heading === "Recent" ? <Clock className="h-3 w-3" /> : heading === "Quick actions" ? <Sparkles className="h-3 w-3" /> : <Layers className="h-3 w-3" />}
                      {heading}
                    </div>
                  ) : null}
                  <button
                    type="button"
                    data-index={idx}
                    onMouseEnter={() => setActive(idx)}
                    onClick={() => activate(entry)}
                    className="flex w-full items-center gap-3 rounded-lg px-2.5 py-2 text-left transition-colors"
                    style={{
                      ...(entry.kind === "category"
                        ? categoryCssVars(entry.category)
                        : entry.kind === "tool"
                          ? categoryCssVars(entry.tool.primary_category)
                          : {}),
                      background: isActive ? "var(--cat-tint, var(--accent-tint))" : "transparent",
                      border: `1px solid ${isActive ? "var(--cat-border, var(--accent-border))" : "transparent"}`,
                    }}
                  >
                    {entry.kind === "action" ? (
                      <span
                        className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md"
                        style={{
                          background: entry.icon === "pipeline" ? "rgba(139,92,246,0.16)" : "rgba(232,93,42,0.16)",
                          color: entry.icon === "pipeline" ? "#a78bfa" : "#f97316",
                        }}
                      >
                        {entry.icon === "pipeline" ? <Waypoints className="h-3.5 w-3.5" /> : <HomeIcon className="h-3.5 w-3.5" />}
                      </span>
                    ) : entry.kind === "category" ? (
                      (() => {
                        const CatIcon = CATEGORY_ICONS[entry.category];
                        return (
                          <span
                            className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md"
                            style={{ background: "var(--cat-tint)", color: "var(--cat-accent)" }}
                          >
                            <CatIcon className="h-3.5 w-3.5" />
                          </span>
                        );
                      })()
                    ) : (
                      (() => {
                        const CatIcon = CATEGORY_ICONS[entry.tool.primary_category];
                        return (
                          <span
                            className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md"
                            style={{ background: "var(--cat-tint)", color: "var(--cat-accent)" }}
                          >
                            <CatIcon className="h-3.5 w-3.5" />
                          </span>
                        );
                      })()
                    )}
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <span className="truncate text-[13px] font-medium" style={{ color: "var(--text-primary)" }}>
                          {entry.kind === "tool" ? entry.tool.title : entry.title}
                        </span>
                        {entry.kind === "tool" ? (
                          <span className="hidden shrink-0 text-[10.5px] font-mono-code sm:inline" style={{ color: "var(--text-muted)" }}>
                            {entry.tool.slug}
                          </span>
                        ) : null}
                      </div>
                      <div className="truncate text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                        {entry.kind === "tool" ? entry.tool.description : entry.subtitle}
                      </div>
                    </div>
                    {entry.kind === "category" ? (
                      <span className="rk-cat-pill shrink-0 rounded-full px-2 py-0.5 text-[10.5px] font-medium tabular-nums">
                        {entry.count}
                      </span>
                    ) : entry.kind === "tool" ? (
                      <span className="rk-cat-pill hidden shrink-0 rounded-full px-2 py-0.5 text-[10px] font-medium sm:inline">
                        {CATEGORY_META[entry.tool.primary_category]?.label ?? entry.tool.primary_category}
                      </span>
                    ) : (
                      <ArrowRight className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--text-muted)" }} />
                    )}
                  </button>
                </div>
              );
            })
          )}
        </div>

        <div className="flex items-center justify-between px-4 py-2 text-[11px]" style={{ background: "var(--bg-subtle)", borderTop: "1px solid var(--border-subtle)", color: "var(--text-muted)" }}>
          <div className="flex items-center gap-3">
            <span className="inline-flex items-center gap-1"><span className="rk-kbd">↑↓</span> Navigate</span>
            <span className="inline-flex items-center gap-1"><CornerDownLeft className="h-3 w-3" /> Open</span>
          </div>
          <span className="tabular-nums">{entries.length} results</span>
        </div>
      </div>
    </div>
  );
}
