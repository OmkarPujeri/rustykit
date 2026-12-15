import { useEffect, useMemo, useRef, useState } from "react";
import {
  CornerDownLeft,
  Clock,
  Layers,
  Search,
  Sparkles,
  Waypoints,
  X,
} from "lucide-react";
import { CATEGORY_META, ENGINE_LABELS } from "../lib/categories";
import type { ToolDefinition } from "../types/rustykit";

interface CommandPaletteProps {
  open: boolean;
  tools: ToolDefinition[];
  recentSlugs: string[];
  onClose: () => void;
  onSelectTool: (tool: ToolDefinition) => void;
  onNavigateHome: () => void;
  onNavigatePipeline: () => void;
}

type PaletteEntry =
  | { kind: "action"; id: string; title: string; subtitle: string; run: () => void }
  | { kind: "tool"; tool: ToolDefinition; score: number };

function scoreTool(tool: ToolDefinition, rawQuery: string): number {
  const q = rawQuery.trim().toLowerCase();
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

  const tokens = q.split(/\s+/).filter(Boolean);
  let score = 0;
  for (const token of tokens) {
    let matched = false;
    if (title.includes(token)) {
      score += 140;
      matched = true;
    }
    if (slug.includes(token)) {
      score += 110;
      matched = true;
    }
    if (tags.includes(token)) {
      score += 90;
      matched = true;
    }
    if (cat.includes(token) || engine.includes(token)) {
      score += 65;
      matched = true;
    }
    if (desc.includes(token)) {
      score += 45;
      matched = true;
    }
    if (!matched) {
      // Lightweight subsequence match on title+slug
      const hay = `${title} ${slug}`;
      let hi = 0;
      for (let i = 0; i < token.length; i++) {
        const idx = hay.indexOf(token[i], hi);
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
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  const toolMap = useMemo(() => {
    const map = new Map<string, ToolDefinition>();
    for (const t of tools) map.set(t.slug, t);
    return map;
  }, [tools]);

  const entries = useMemo<PaletteEntry[]>(() => {
    const trimmed = query.trim();
    if (!trimmed) {
      const quickActions: PaletteEntry[] = [
        {
          kind: "action",
          id: "nav-dropzone",
          title: "Universal Drop Zone",
          subtitle: "Drop files or paste text for instant 3-stage detection",
          run: () => {
            onNavigateHome();
            onClose();
          },
        },
        {
          kind: "action",
          id: "nav-pipeline",
          title: "Pipeline Builder",
          subtitle: "Chain multiple offline tools into a batch workflow",
          run: () => {
            onNavigatePipeline();
            onClose();
          },
        },
      ];

      const recents: PaletteEntry[] = recentSlugs
        .map((slug) => toolMap.get(slug))
        .filter((t): t is ToolDefinition => Boolean(t))
        .slice(0, 8)
        .map((tool) => ({ kind: "tool", tool, score: 100 }));

      if (recents.length > 0) {
        return [...quickActions, ...recents];
      }

      const defaults: PaletteEntry[] = tools
        .slice(0, 10)
        .map((tool) => ({ kind: "tool", tool, score: 50 }));
      return [...quickActions, ...defaults];
    }

    const scored: PaletteEntry[] = [];
    for (const tool of tools) {
      const score = scoreTool(tool, trimmed);
      if (score > 0) {
        scored.push({ kind: "tool", tool, score });
      }
    }
    scored.sort((a, b) => {
      const sa = a.kind === "tool" ? a.score : 0;
      const sb = b.kind === "tool" ? b.score : 0;
      return sb - sa;
    });
    return scored.slice(0, 40);
  }, [query, tools, recentSlugs, toolMap, onNavigateHome, onNavigatePipeline, onClose]);

  useEffect(() => {
    if (open) {
      setQuery("");
      setActiveIndex(0);
      requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [open]);

  useEffect(() => {
    setActiveIndex(0);
  }, [query]);

  useEffect(() => {
    if (!open) return;
    const item = listRef.current?.querySelector<HTMLElement>(
      `[data-palette-index="${activeIndex}"]`
    );
    item?.scrollIntoView({ block: "nearest" });
  }, [activeIndex, open]);

  if (!open) return null;

  const activate = (entry: PaletteEntry | undefined) => {
    if (!entry) return;
    if (entry.kind === "action") {
      entry.run();
    } else {
      onSelectTool(entry.tool);
      onClose();
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center pt-[11vh] px-4"
      style={{ background: "rgba(0, 0, 0, 0.58)", backdropFilter: "blur(6px)" }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="w-full max-w-2xl overflow-hidden shadow-2xl"
        style={{
          background: "var(--bg-surface)",
          border: "1px solid var(--border-strong)",
          borderRadius: "var(--radius-lg)",
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            onClose();
          } else if (e.key === "ArrowDown") {
            e.preventDefault();
            setActiveIndex((prev) =>
              entries.length === 0 ? 0 : (prev + 1) % entries.length
            );
          } else if (e.key === "ArrowUp") {
            e.preventDefault();
            setActiveIndex((prev) =>
              entries.length === 0
                ? 0
                : (prev - 1 + entries.length) % entries.length
            );
          } else if (e.key === "Enter") {
            e.preventDefault();
            activate(entries[activeIndex]);
          }
        }}
      >
        {/* Search Input Bar */}
        <div
          className="flex items-center gap-3 px-4 py-3.5"
          style={{ borderBottom: "1px solid var(--border-subtle)" }}
        >
          <Search className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={`Search ${tools.length} offline tools by name, format, tag, or engine...`}
            className="w-full bg-transparent text-sm outline-none"
            style={{ color: "var(--text-primary)" }}
          />
          {query && (
            <button
              type="button"
              onClick={() => setQuery("")}
              className="rounded p-1 transition hover:opacity-80"
              style={{ color: "var(--text-muted)" }}
              aria-label="Clear search"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
          <kbd
            className="hidden sm:inline-flex items-center rounded px-1.5 py-0.5 text-[11px] font-mono-code"
            style={{
              background: "var(--bg-elevated)",
              color: "var(--text-muted)",
              border: "1px solid var(--border-subtle)",
            }}
          >
            ESC
          </kbd>
        </div>

        {/* Results */}
        <div
          ref={listRef}
          className="max-h-[58vh] overflow-y-auto p-2"
        >
          {!query.trim() && (
            <div
              className="flex items-center justify-between px-2.5 pb-1.5 pt-1 text-[11px] font-medium uppercase tracking-wider"
              style={{ color: "var(--text-muted)" }}
            >
              <span className="flex items-center gap-1.5">
                {recentSlugs.length > 0 ? (
                  <>
                    <Clock className="h-3 w-3" /> Quick Actions & Recent Tools
                  </>
                ) : (
                  <>
                    <Sparkles className="h-3 w-3" /> Quick Actions & Featured Tools
                  </>
                )}
              </span>
              <span className="tabular-nums">{tools.length} indexed</span>
            </div>
          )}

          {entries.length === 0 ? (
            <div
              className="py-12 text-center text-sm"
              style={{ color: "var(--text-muted)" }}
            >
              No matching tools for &ldquo;{query}&rdquo;
            </div>
          ) : (
            <div className="space-y-0.5">
              {entries.map((entry, idx) => {
                const isActive = idx === activeIndex;
                if (entry.kind === "action") {
                  return (
                    <button
                      key={entry.id}
                      type="button"
                      data-palette-index={idx}
                      onMouseEnter={() => setActiveIndex(idx)}
                      onClick={() => activate(entry)}
                      className="flex w-full items-center justify-between gap-3 rounded-lg px-3 py-2.5 text-left transition"
                      style={{
                        background: isActive ? "var(--accent-tint)" : "transparent",
                        border: isActive
                          ? "1px solid var(--accent-border)"
                          : "1px solid transparent",
                      }}
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        <div
                          className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md"
                          style={{
                            background: "var(--bg-elevated)",
                            color: "var(--accent)",
                          }}
                        >
                          {entry.id === "nav-pipeline" ? (
                            <Waypoints className="h-3.5 w-3.5" />
                          ) : (
                            <Layers className="h-3.5 w-3.5" />
                          )}
                        </div>
                        <div className="min-w-0">
                          <div
                            className="truncate text-sm font-medium"
                            style={{ color: "var(--text-primary)" }}
                          >
                            {entry.title}
                          </div>
                          <div
                            className="truncate text-xs"
                            style={{ color: "var(--text-secondary)" }}
                          >
                            {entry.subtitle}
                          </div>
                        </div>
                      </div>
                      <span
                        className="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium uppercase"
                        style={{
                          background: "var(--bg-elevated)",
                          color: "var(--text-muted)",
                        }}
                      >
                        View
                      </span>
                    </button>
                  );
                }

                const { tool } = entry;
                const catMeta = CATEGORY_META[tool.primary_category];
                return (
                  <button
                    key={tool.slug}
                    type="button"
                    data-palette-index={idx}
                    onMouseEnter={() => setActiveIndex(idx)}
                    onClick={() => activate(entry)}
                    className="flex w-full items-center justify-between gap-3 rounded-lg px-3 py-2 text-left transition"
                    style={{
                      background: isActive ? "var(--accent-tint)" : "transparent",
                      border: isActive
                        ? "1px solid var(--accent-border)"
                        : "1px solid transparent",
                    }}
                  >
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <span
                          className="truncate text-sm font-medium"
                          style={{ color: "var(--text-primary)" }}
                        >
                          {tool.title}
                        </span>
                        <span
                          className="hidden sm:inline truncate text-[11px] font-mono-code"
                          style={{ color: "var(--text-muted)" }}
                        >
                          {tool.slug}
                        </span>
                      </div>
                      <div
                        className="truncate text-xs mt-0.5"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        {tool.description}
                      </div>
                    </div>

                    <div className="flex shrink-0 items-center gap-1.5">
                      <span
                        className="rounded-md px-2 py-0.5 text-[11px] font-medium"
                        style={{
                          background: "var(--bg-elevated)",
                          color: catMeta?.accent ?? "var(--text-secondary)",
                          border: "1px solid var(--border-subtle)",
                        }}
                      >
                        {catMeta?.label ?? tool.primary_category}
                      </span>
                      <span
                        className="hidden md:inline rounded-md px-1.5 py-0.5 text-[10px] font-mono-code"
                        style={{
                          background: "var(--bg-subtle)",
                          color: "var(--text-muted)",
                          border: "1px solid var(--border-subtle)",
                        }}
                      >
                        {ENGINE_LABELS[tool.engine]?.replace(" Engine", "") ?? tool.engine}
                      </span>
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Footer hints */}
        <div
          className="flex items-center justify-between px-4 py-2 text-[11px]"
          style={{
            background: "var(--bg-subtle)",
            borderTop: "1px solid var(--border-subtle)",
            color: "var(--text-muted)",
          }}
        >
          <div className="flex items-center gap-3">
            <span className="inline-flex items-center gap-1">
              <kbd className="font-mono-code">↑↓</kbd> Navigate
            </span>
            <span className="inline-flex items-center gap-1">
              <CornerDownLeft className="h-3 w-3" /> Open tool
            </span>
          </div>
          <span className="tabular-nums">
            {entries.length} {entries.length === 1 ? "result" : "results"}
          </span>
        </div>
      </div>
    </div>
  );
}
