import { useMemo, useState } from "react";
import {
  ArrowRight,
  Briefcase,
  Code2,
  Database,
  FileArchive,
  FileText,
  Film,
  Image as ImageIcon,
  Layers,
  Palette,
  Search,
  Share2,
  Shield,
  Type,
  Wrench,
} from "lucide-react";
import { Button, EmptyState, SectionLabel, TextInput } from "./ui";
import { CATEGORY_META, ENGINE_LABELS, categoryCssVars } from "../lib/categories";
import type { Category, ToolDefinition } from "../types/rustykit";

const ICONS: Record<Category, typeof Layers> = {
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

interface CategoryViewProps {
  category: Category;
  tools: ToolDefinition[];
  onOpenTool: (tool: ToolDefinition) => void;
}

export function CategoryView({ category, tools, onOpenTool }: CategoryViewProps) {
  const [query, setQuery] = useState("");
  const [tag, setTag] = useState<string | null>(null);
  const [sort, setSort] = useState<"recommended" | "az">("recommended");

  const meta = CATEGORY_META[category];
  const Icon = ICONS[category];

  const inCategory = useMemo(
    () =>
      tools.filter(
        (tool) => tool.primary_category === category || tool.categories.includes(category)
      ),
    [tools, category]
  );

  const tags = useMemo(() => {
    const counts = new Map<string, number>();
    const stop = new Set([
      "to", "from", "with", "and", "the", "image", "images", "file", "files",
      "tool", "tools", "generator", "maker", "design", "misc", "utility", "utilities",
      "png", "jpg", "jpeg", "webp", "gif",
    ]);
    for (const tool of inCategory) {
      for (const t of tool.tags) {
        const key = t.toLowerCase();
        if (key.length < 3 || stop.has(key)) continue;
        if (key === category.toLowerCase() || key === tool.engine.toLowerCase()) continue;
        counts.set(key, (counts.get(key) ?? 0) + 1);
      }
    }
    return [...counts.entries()]
      .filter(([, count]) => count > 2)
      .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
      .slice(0, 14)
      .map(([tagName, count]) => ({ tag: tagName, count }));
  }, [inCategory, category]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = inCategory.filter((tool) => {
      if (tag && !tool.tags.some((t) => t.toLowerCase() === tag)) return false;
      if (!q) return true;
      return (
        tool.title.toLowerCase().includes(q) ||
        tool.slug.toLowerCase().includes(q) ||
        tool.description.toLowerCase().includes(q) ||
        tool.tags.some((t) => t.toLowerCase().includes(q))
      );
    });
    if (sort === "az") {
      return [...list].sort((a, b) => a.title.localeCompare(b.title));
    }
    return list;
  }, [inCategory, query, tag, sort]);

  return (
    <div
      key={category}
      className="rk-page-in mx-auto max-w-[1180px] space-y-5 pb-12"
      style={categoryCssVars(category) as React.CSSProperties}
    >
      <header className="flex flex-col gap-3 md:flex-row md:items-end md:justify-between">
        <div className="flex items-start gap-3">
          <span
            className="rk-card-icon flex h-12 w-12 shrink-0 items-center justify-center rounded-xl"
            style={{ boxShadow: "0 8px 24px -6px var(--cat-glow)" }}
          >
            <Icon className="h-6 w-6" />
          </span>
          <div>
            <h1 className="text-[21px] font-semibold tracking-[-0.015em]">{meta.label}</h1>
            <p className="mt-0.5 text-[12.5px]" style={{ color: "var(--text-secondary)" }}>
              {meta.shortDesc} · <span style={{ color: "var(--cat-accent)", fontWeight: 600 }}>{inCategory.length} tools</span>
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="relative">
            <Search
              className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2"
              style={{ color: "var(--text-muted)" }}
            />
            <TextInput
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={`Filter ${meta.label}…`}
              aria-label="Filter tools"
              className="w-52 !pl-8"
            />
          </div>
          <div className="flex rounded-lg p-0.5" style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}>
            <button
              type="button"
              onClick={() => setSort("recommended")}
              className="rounded-md px-2.5 py-1.5 text-[11.5px] font-medium cursor-pointer"
              style={{
                background: sort === "recommended" ? "var(--bg-surface)" : "transparent",
                color: sort === "recommended" ? "var(--text-primary)" : "var(--text-muted)",
              }}
            >
              Recommended
            </button>
            <button
              type="button"
              onClick={() => setSort("az")}
              className="rounded-md px-2.5 py-1.5 text-[11.5px] font-medium cursor-pointer"
              style={{
                background: sort === "az" ? "var(--bg-surface)" : "transparent",
                color: sort === "az" ? "var(--text-primary)" : "var(--text-muted)",
              }}
            >
              A–Z
            </button>
          </div>
        </div>
      </header>

      {tags.length > 0 ? (
        <div className="space-y-2">
          <SectionLabel>Filter by task</SectionLabel>
          <div className="flex flex-wrap gap-1.5">
            <button
              type="button"
              className="rk-chip"
              data-active={tag === null}
              onClick={() => setTag(null)}
            >
              All
              <span className="tabular-nums" style={{ color: "var(--text-muted)" }}>
                {inCategory.length}
              </span>
            </button>
            {tags.map(({ tag: name, count }) => (
              <button
                key={name}
                type="button"
                className="rk-chip"
                data-active={tag === name}
                onClick={() => setTag(tag === name ? null : name)}
              >
                {name}
                <span className="tabular-nums" style={{ color: "var(--text-muted)" }}>
                  {count}
                </span>
              </button>
            ))}
          </div>
        </div>
      ) : null}

      {filtered.length === 0 ? (
        <EmptyState
          icon={<Search className="h-5 w-5" />}
          title="No tools match this filter"
          description="Try a different search term or clear the task filter."
          action={
            <Button
              variant="secondary"
              onClick={() => {
                setQuery("");
                setTag(null);
              }}
            >
              Clear filters
            </Button>
          }
        />
      ) : (
        <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
          {filtered.map((tool, idx) => {
            const ToolIcon = ICONS[tool.primary_category];
            return (
              <button
                key={tool.slug}
                type="button"
                onClick={() => onOpenTool(tool)}
                className="rk-card rk-pop-in flex flex-col gap-2 p-3.5 text-left cursor-pointer"
                style={{
                  ...categoryCssVars(tool.primary_category),
                  animationDelay: `${Math.min(idx, 18) * 18}ms`,
                } as React.CSSProperties}
              >
                <div className="flex items-start justify-between gap-2.5">
                  <div className="flex min-w-0 items-center gap-2.5">
                    <span className="rk-card-icon h-8 w-8 shrink-0">
                      <ToolIcon className="h-4 w-4" />
                    </span>
                    <span className="truncate text-[13px] font-semibold" style={{ color: "var(--text-primary)" }}>
                      {tool.title}
                    </span>
                  </div>
                  <ArrowRight className="rk-card-arrow mt-1.5 h-3.5 w-3.5 shrink-0" style={{ color: "var(--text-muted)" }} />
                </div>
                <p className="line-clamp-2 text-[11.5px] leading-snug" style={{ color: "var(--text-secondary)" }}>
                  {tool.description}
                </p>
                <div className="mt-0.5 flex items-center gap-1.5">
                  <span className="rk-cat-pill rounded-full px-2 py-0.5 text-[10px] font-medium">
                    {ENGINE_LABELS[tool.engine]?.replace(" Engine", "") ?? tool.engine}
                  </span>
                  {tool.supports_batch ? (
                    <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>
                      · Batch
                    </span>
                  ) : null}
                  {tool.supports_pipeline ? (
                    <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>
                      · Pipeline
                    </span>
                  ) : null}
                </div>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
