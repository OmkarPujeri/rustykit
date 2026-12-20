import { useMemo, type ReactNode } from "react";
import { Badge, Banner, Panel, PanelHeader } from "../ui";
import type { FieldValues } from "../../lib/toolContract";

export const REGEX_STUDIO_MODES = new Set([
  "regex-tester",
  "regex-match-extractor",
  "regex-splitter",
]);

const QUICK_PATTERNS = [
  { label: "Email", pattern: "[\\w.-]+@[\\w.-]+\\.\\w{2,}" },
  { label: "URL", pattern: "https?://[^\\s]+" },
  { label: "IPv4", pattern: "\\b(?:\\d{1,3}\\.){3}\\d{1,3}\\b" },
  { label: "Hex", pattern: "#[0-9a-fA-F]{3,8}\\b" },
  { label: "Numbers", pattern: "\\d+(?:\\.\\d+)?" },
];

export function RegexStudio({
  text,
  values,
  onPatternPick,
}: {
  text: string;
  values: FieldValues;
  onPatternPick: (pattern: string) => void;
}) {
  const pattern = typeof values.pattern === "string" ? values.pattern : "";
  const flagsRaw = typeof values.flags === "string" ? values.flags : "g";
  const replacement = typeof values.replacement === "string" ? values.replacement : "";

  const analysis = useMemo(() => {
    if (!pattern) return { error: null, matches: [] as { match: string; index: number; groups: string[] }[], parts: [] as ReactNode[], replaced: "" };
    try {
      const safeFlags = Array.from(new Set((flagsRaw.includes("g") ? flagsRaw : `${flagsRaw}g`).replace(/[^gimsuy]/g, ""))).join("");
      const re = new RegExp(pattern, safeFlags);
      const matches: { match: string; index: number; groups: string[] }[] = [];
      const parts: ReactNode[] = [];
      let lastIndex = 0;
      let m: RegExpExecArray | null;
      let guard = 0;

      while ((m = re.exec(text)) !== null && guard < 300) {
        guard++;
        if (m.index > lastIndex) parts.push(text.slice(lastIndex, m.index));
        parts.push(
          <mark
            key={`m-${guard}`}
            className="rounded px-0.5 font-semibold"
            style={{
              background: "var(--accent-tint)",
              color: "var(--accent)",
              border: "1px solid var(--accent-border)",
            }}
          >
            {m[0] || "∅"}
          </mark>
        );
        matches.push({
          match: m[0],
          index: m.index,
          groups: m.slice(1).map((g) => g ?? ""),
        });
        lastIndex = m.index + m[0].length;
        if (m[0].length === 0) re.lastIndex++;
      }
      if (lastIndex < text.length) parts.push(text.slice(lastIndex));
      const replaced = replacement ? text.replace(re, replacement) : "";
      return { error: null, matches, parts, replaced };
    } catch (err) {
      return {
        error: err instanceof Error ? err.message : String(err),
        matches: [],
        parts: [],
        replaced: "",
      };
    }
  }, [pattern, flagsRaw, replacement, text]);

  return (
    <Panel className="overflow-hidden">
      <PanelHeader
        title="Live match view"
        subtitle={pattern ? `/${pattern}/${flagsRaw}` : "Enter a regex pattern"}
        actions={
          <Badge tone={analysis.matches.length > 0 ? "accent" : "default"}>
            {analysis.matches.length} match{analysis.matches.length === 1 ? "" : "es"}
          </Badge>
        }
      />
      <div className="space-y-3 p-4">
        <div className="flex flex-wrap items-center gap-1.5">
          {QUICK_PATTERNS.map((qp) => (
            <button
              key={qp.label}
              type="button"
              className="rk-chip !py-1 !text-[10.5px]"
              data-active={pattern === qp.pattern}
              onClick={() => onPatternPick(qp.pattern)}
            >
              {qp.label}
            </button>
          ))}
        </div>

        {analysis.error ? <Banner tone="danger">{analysis.error}</Banner> : null}

        <div
          className="max-h-[260px] overflow-auto whitespace-pre-wrap break-words rounded-lg p-3 font-mono-code text-[12px] leading-relaxed"
          style={{ background: "var(--bg-well)", border: "1px solid var(--border-strong)" }}
        >
          {text ? (
            pattern && !analysis.error ? (
              analysis.parts
            ) : (
              text
            )
          ) : (
            <span style={{ color: "var(--text-muted)" }}>Paste sample text on the left to highlight matches live…</span>
          )}
        </div>

        {analysis.matches.length > 0 ? (
          <div className="max-h-[240px] overflow-auto rounded-lg" style={{ border: "1px solid var(--border-subtle)" }}>
            <table className="rk-table">
              <thead>
                <tr>
                  <th>#</th>
                  <th>Index</th>
                  <th>Match</th>
                  <th>Groups</th>
                </tr>
              </thead>
              <tbody>
                {analysis.matches.slice(0, 100).map((m, i) => (
                  <tr key={i}>
                    <td className="tabular-nums">{i + 1}</td>
                    <td className="tabular-nums">{m.index}</td>
                    <td className="font-mono-code" style={{ color: "var(--accent)" }}>
                      {m.match}
                    </td>
                    <td className="font-mono-code">{m.groups.length > 0 ? m.groups.join(" | ") : "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : null}

        {analysis.replaced ? (
          <div className="space-y-1">
            <div className="text-[11px] font-medium" style={{ color: "var(--text-muted)" }}>
              Replaced preview
            </div>
            <pre
              className="max-h-[160px] overflow-auto whitespace-pre-wrap rounded-lg p-3 font-mono-code text-[12px]"
              style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}
            >
              {analysis.replaced}
            </pre>
          </div>
        ) : null}
      </div>
    </Panel>
  );
}
