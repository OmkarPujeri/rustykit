import { useMemo, useState } from "react";
import { ArrowDown, ArrowUp, Download, Search } from "lucide-react";
import { Button, TextInput } from "./ui";
import type { TableView } from "../lib/resultView";

export function ResultTable({
  table,
  onSaveCsv,
}: {
  table: TableView;
  onSaveCsv: (csv: string) => void;
}) {
  const [query, setQuery] = useState("");
  const [sortCol, setSortCol] = useState<string | null>(null);
  const [sortDir, setSortDir] = useState<"asc" | "desc">("asc");
  const [copiedCell, setCopiedCell] = useState<string | null>(null);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    const rows = q
      ? table.rows.filter((r) => table.columns.some((c) => (r[c] ?? "").toLowerCase().includes(q)))
      : table.rows;
    if (!sortCol) return rows;
    return [...rows].sort((a, b) => {
      const av = a[sortCol] ?? "";
      const bv = b[sortCol] ?? "";
      const an = Number(av);
      const bn = Number(bv);
      const cmp =
        av !== "" && bv !== "" && Number.isFinite(an) && Number.isFinite(bn)
          ? an - bn
          : av.localeCompare(bv);
      return sortDir === "asc" ? cmp : -cmp;
    });
  }, [table, query, sortCol, sortDir]);

  const toggleSort = (col: string) => {
    if (sortCol === col) {
      setSortDir((d) => (d === "asc" ? "desc" : "asc"));
    } else {
      setSortCol(col);
      setSortDir("asc");
    }
  };

  const totalLabel =
    table.totalRows && table.totalRows > table.rows.length
      ? `Showing ${table.rows.length} of ${table.totalRows.toLocaleString()} rows`
      : `${filtered.length} row${filtered.length === 1 ? "" : "s"}`;

  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="relative min-w-[160px] flex-1 max-w-xs">
          <Search
            className="pointer-events-none absolute left-2.5 top-1/2 h-3 w-3 -translate-y-1/2"
            style={{ color: "var(--text-muted)" }}
          />
          <TextInput
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filter rows…"
            aria-label="Filter table rows"
            className="!py-1.5 !pl-7 !text-[11.5px]"
          />
        </div>
        <div className="flex items-center gap-2">
          <span className="text-[11px] tabular-nums" style={{ color: "var(--text-muted)" }}>
            {totalLabel}
          </span>
          <Button
            size="sm"
            variant="ghost"
            onClick={() =>
              onSaveCsv(
                [
                  table.columns.join(","),
                  ...filtered.map((r) =>
                    table.columns.map((c) => JSON.stringify(r[c] ?? "")).join(",")
                  ),
                ].join("\n")
              )
            }
          >
            <Download className="h-3.5 w-3.5" />
            Save CSV
          </Button>
        </div>
      </div>

      <div
        className="max-h-[420px] overflow-auto rounded-lg"
        style={{ border: "1px solid var(--border-subtle)" }}
      >
        <table className="rk-table">
          <thead>
            <tr>
              {table.columns.map((c) => (
                <th key={c}>
                  <button
                    type="button"
                    onClick={() => toggleSort(c)}
                    className="inline-flex items-center gap-1 cursor-pointer hover:text-[var(--text-primary)]"
                  >
                    <span>{c}</span>
                    {sortCol === c ? (
                      sortDir === "asc" ? (
                        <ArrowUp className="h-3 w-3" style={{ color: "var(--accent)" }} />
                      ) : (
                        <ArrowDown className="h-3 w-3" style={{ color: "var(--accent)" }} />
                      )
                    ) : null}
                  </button>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {filtered.map((row, idx) => (
              <tr key={idx}>
                {table.columns.map((c) => {
                  const cellKey = `${idx}:${c}`;
                  const val = row[c] ?? "";
                  return (
                    <td
                      key={c}
                      title="Click to copy cell"
                      className="cursor-pointer tabular-nums"
                      style={copiedCell === cellKey ? { color: "var(--success)" } : undefined}
                      onClick={() => {
                        navigator.clipboard.writeText(val).then(() => {
                          setCopiedCell(cellKey);
                          window.setTimeout(
                            () => setCopiedCell((prev) => (prev === cellKey ? null : prev)),
                            900
                          );
                        });
                      }}
                    >
                      {val}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
