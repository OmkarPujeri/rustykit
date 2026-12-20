import { useMemo, useState } from "react";
import { Badge, Panel, PanelHeader } from "../ui";
import type { FieldValues } from "../../lib/toolContract";

export const DIFF_STUDIO_MODES = new Set([
  "text-diff",
  "diff-checker",
  "markdown-diff",
  "json-diff",
]);

interface DiffLine {
  kind: "same" | "add" | "del";
  leftNo?: number;
  rightNo?: number;
  text: string;
}

function computeLineDiff(leftText: string, rightText: string): DiffLine[] {
  const a = leftText.split(/\r?\n/);
  const b = rightText.split(/\r?\n/);
  const m = a.length;
  const n = b.length;

  // Guard huge inputs from quadratic memory.
  if (m * n > 90_000) {
    const out: DiffLine[] = [];
    const max = Math.max(m, n);
    for (let i = 0; i < max; i++) {
      if (a[i] === b[i]) out.push({ kind: "same", leftNo: i + 1, rightNo: i + 1, text: a[i] ?? "" });
      else {
        if (i < m) out.push({ kind: "del", leftNo: i + 1, text: a[i] });
        if (i < n) out.push({ kind: "add", rightNo: i + 1, text: b[i] });
      }
    }
    return out;
  }

  const dp: number[][] = Array.from({ length: m + 1 }, () => new Array<number>(n + 1).fill(0));
  for (let i = m - 1; i >= 0; i--) {
    for (let j = n - 1; j >= 0; j--) {
      dp[i][j] = a[i] === b[j] ? 1 + dp[i + 1][j + 1] : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }

  const out: DiffLine[] = [];
  let i = 0, j = 0;
  while (i < m && j < n) {
    if (a[i] === b[j]) {
      out.push({ kind: "same", leftNo: i + 1, rightNo: j + 1, text: a[i] });
      i++;
      j++;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      out.push({ kind: "del", leftNo: i + 1, text: a[i] });
      i++;
    } else {
      out.push({ kind: "add", rightNo: j + 1, text: b[j] });
      j++;
    }
  }
  while (i < m) {
    out.push({ kind: "del", leftNo: i + 1, text: a[i] });
    i++;
  }
  while (j < n) {
    out.push({ kind: "add", rightNo: j + 1, text: b[j] });
    j++;
  }
  return out;
}

export function DiffStudio({ text, values }: { text: string; values: FieldValues }) {
  const [view, setView] = useState<"unified" | "split">("unified");
  const right = typeof values.right === "string" ? values.right : "";

  const { lines, added, removed } = useMemo(() => {
    const diff = computeLineDiff(text, right);
    let add = 0;
    let del = 0;
    for (const l of diff) {
      if (l.kind === "add") add++;
      if (l.kind === "del") del++;
    }
    return { lines: diff, added: add, removed: del };
  }, [text, right]);

  return (
    <Panel className="overflow-hidden">
      <PanelHeader
        title="Live diff"
        subtitle={added === 0 && removed === 0 ? "Inputs match" : `+${added} added · −${removed} removed`}
        actions={
          <div className="flex items-center gap-1">
            <Badge tone="default">
              <span style={{ color: "var(--success)" }}>+{added}</span>
            </Badge>
            <Badge tone="default">
              <span style={{ color: "var(--danger)" }}>−{removed}</span>
            </Badge>
            <button
              type="button"
              className="rk-chip !py-0.5 !px-2 !text-[10.5px]"
              data-active={view === "unified"}
              onClick={() => setView("unified")}
            >
              Unified
            </button>
            <button
              type="button"
              className="rk-chip !py-0.5 !px-2 !text-[10.5px]"
              data-active={view === "split"}
              onClick={() => setView("split")}
            >
              Split
            </button>
          </div>
        }
      />
      <div className="p-3">
        {!text && !right ? (
          <div className="flex h-56 items-center justify-center text-[12px]" style={{ color: "var(--text-muted)" }}>
            Paste original text on the left and comparison text in “Modified text”.
          </div>
        ) : view === "unified" ? (
          <div className="max-h-[460px] overflow-auto rounded-lg font-mono-code text-[12px]" style={{ background: "var(--bg-well)", border: "1px solid var(--border-strong)" }}>
            {lines.map((line, i) => (
              <div
                key={i}
                className="flex gap-2 px-2 py-0.5 leading-relaxed"
                style={{
                  background:
                    line.kind === "add"
                      ? "var(--diff-add-bg)"
                      : line.kind === "del"
                        ? "var(--diff-del-bg)"
                        : undefined,
                  color:
                    line.kind === "add"
                      ? "var(--diff-add-text)"
                      : line.kind === "del"
                        ? "var(--diff-del-text)"
                        : "var(--text-secondary)",
                }}
              >
                <span className="w-7 shrink-0 select-none text-right tabular-nums opacity-60">
                  {line.leftNo ?? ""}
                </span>
                <span className="w-7 shrink-0 select-none text-right tabular-nums opacity-60">
                  {line.rightNo ?? ""}
                </span>
                <span className="w-3 shrink-0 select-none font-bold">
                  {line.kind === "add" ? "+" : line.kind === "del" ? "−" : " "}
                </span>
                <span className="whitespace-pre-wrap break-all">{line.text || " "}</span>
              </div>
            ))}
          </div>
        ) : (
          <div className="grid max-h-[460px] grid-cols-2 overflow-auto rounded-lg font-mono-code text-[11.5px]" style={{ background: "var(--bg-well)", border: "1px solid var(--border-strong)" }}>
            <div style={{ borderRight: "1px solid var(--border-subtle)" }}>
              {lines.map((line, i) =>
                line.kind === "add" ? null : (
                  <div
                    key={`l-${i}`}
                    className="flex gap-2 px-2 py-0.5"
                    style={{
                      background: line.kind === "del" ? "var(--diff-del-bg)" : undefined,
                      color: line.kind === "del" ? "var(--diff-del-text)" : "var(--text-secondary)",
                    }}
                  >
                    <span className="w-6 shrink-0 select-none text-right tabular-nums opacity-60">{line.leftNo ?? ""}</span>
                    <span className="whitespace-pre-wrap break-all">{line.text || " "}</span>
                  </div>
                )
              )}
            </div>
            <div>
              {lines.map((line, i) =>
                line.kind === "del" ? null : (
                  <div
                    key={`r-${i}`}
                    className="flex gap-2 px-2 py-0.5"
                    style={{
                      background: line.kind === "add" ? "var(--diff-add-bg)" : undefined,
                      color: line.kind === "add" ? "var(--diff-add-text)" : "var(--text-secondary)",
                    }}
                  >
                    <span className="w-6 shrink-0 select-none text-right tabular-nums opacity-60">{line.rightNo ?? ""}</span>
                    <span className="whitespace-pre-wrap break-all">{line.text || " "}</span>
                  </div>
                )
              )}
            </div>
          </div>
        )}
      </div>
    </Panel>
  );
}
