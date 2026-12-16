import { useMemo, useState } from "react";
import {
  Check,
  Copy,
  Download,
  FileText,
  Loader2,
  Play,
  RotateCcw,
} from "lucide-react";
import { Badge, Banner, Button, EmptyState, Panel, PanelHeader } from "./ui";
import { fileBasename, formatBytes } from "../lib/categories";
import {
  isTauriRuntime,
  pickFiles,
  pickSavePath,
  revealInFolder,
  saveBase64File,
  saveBase64FilesToDir,
} from "../lib/tauri";
import {
  base64ToBytes,
  extractDiskPaths,
  extractImagePreview,
  extractKeyValueRows,
  extractMetrics,
  extractMultiFileArtifacts,
  extractPrimaryText,
  extractSingleBinaryArtifact,
  extractSvg,
  extractTable,
  sanitizeJsonForDisplay,
  triggerBrowserBlobDownload,
  type BinaryArtifact,
} from "../lib/resultView";
import type { ToolContract } from "../lib/toolContract";
import type { ToolDefinition } from "../types/rustykit";

interface ToolResultProps {
  tool: ToolDefinition;
  contract: ToolContract;
  result: Record<string, unknown> | null;
  running: boolean;
  elapsedMs: number | null;
  error: string | null;
  livePreview?: string;
  onError: (message: string | null) => void;
}

export function ToolResult({
  tool,
  contract,
  result,
  running,
  elapsedMs,
  error,
  livePreview,
  onError,
}: ToolResultProps) {
  const [showRawJson, setShowRawJson] = useState(false);
  const [copied, setCopied] = useState<string | null>(null);
  const [saved, setSaved] = useState<{ label: string; path?: string } | null>(null);

  const multiArtifacts = useMemo(
    () => (result ? extractMultiFileArtifacts(result, tool.slug) : []),
    [result, tool.slug]
  );
  const singleBinary = useMemo(
    () =>
      result && multiArtifacts.length === 0
        ? extractSingleBinaryArtifact(result, tool.slug)
        : null,
    [result, multiArtifacts.length, tool.slug]
  );
  const svgPreview = useMemo(() => (result ? extractSvg(result) : null), [result]);
  const imagePreview = useMemo(() => (result ? extractImagePreview(result) : null), [result]);
  const diskPaths = useMemo(() => (result ? extractDiskPaths(result) : []), [result]);
  const primaryText = useMemo(
    () => (result ? extractPrimaryText(result, contract.outputExt) : null),
    [result, contract.outputExt]
  );
  const metrics = useMemo(() => (result ? extractMetrics(result) : []), [result]);
  const table = useMemo(() => (result ? extractTable(result) : null), [result]);
  const kvRows = useMemo(() => (result ? extractKeyValueRows(result) : []), [result]);

  const copy = (value: string, key: string) => {
    navigator.clipboard.writeText(value).then(() => {
      setCopied(key);
      window.setTimeout(() => setCopied((prev) => (prev === key ? null : prev)), 1500);
    });
  };

  const saveBinary = async (artifact: BinaryArtifact) => {
    try {
      onError(null);
      if (isTauriRuntime()) {
        const chosen = await pickSavePath({
          defaultPath: artifact.filename,
          title: `Save ${artifact.filename}`,
          filters: [{ name: artifact.ext.toUpperCase(), extensions: [artifact.ext] }],
        });
        if (!chosen) return;
        await saveBase64File(chosen, artifact.base64);
        setSaved({ label: `Saved ${fileBasename(chosen)}`, path: chosen });
      } else {
        triggerBrowserBlobDownload(base64ToBytes(artifact.base64), artifact.filename, artifact.mimeType);
        setSaved({ label: `Downloaded ${artifact.filename}` });
      }
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  };

  const saveAll = async (artifacts: BinaryArtifact[]) => {
    try {
      onError(null);
      if (isTauriRuntime()) {
        const picked = await pickFiles({
          directory: true,
          title: `Choose a folder for ${artifacts.length} file(s)`,
        });
        if (!picked[0]) return;
        const output = await saveBase64FilesToDir(
          picked[0],
          artifacts.map((a) => ({ filename: a.filename, base64: a.base64 }))
        );
        setSaved({ label: `Saved ${output.length} files to ${fileBasename(picked[0])}`, path: picked[0] });
      } else {
        for (const a of artifacts) {
          triggerBrowserBlobDownload(base64ToBytes(a.base64), a.filename, a.mimeType);
        }
        setSaved({ label: `Downloaded ${artifacts.length} files` });
      }
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  };

  const saveText = async (text: string) => {
    const ext = contract.outputExt ?? "txt";
    const name = `${tool.slug}.${ext}`;
    try {
      onError(null);
      if (isTauriRuntime()) {
        const chosen = await pickSavePath({
          defaultPath: name,
          title: `Save ${name}`,
          filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
        });
        if (!chosen) return;
        const b64 = btoa(unescape(encodeURIComponent(text)));
        await saveBase64File(chosen, b64);
        setSaved({ label: `Saved ${fileBasename(chosen)}`, path: chosen });
      } else {
        triggerBrowserBlobDownload(new TextEncoder().encode(text), name, "text/plain;charset=utf-8");
        setSaved({ label: `Downloaded ${name}` });
      }
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  };

  const emptyTitle =
    contract.input === "text"
      ? "Paste input to get started"
      : contract.input === "none"
        ? `Set the options and run`
        : contract.inputOptional
          ? "Add a file, or run with defaults"
          : "Choose a file to get started";

  if (contract.interactive && tool.engine === "WebPlayground") {
    return (
      <Panel className="flex min-h-[360px] flex-col overflow-hidden">
        <PanelHeader
          title="Live preview"
          subtitle="Sandboxed, offline"
          actions={<Badge>HTML</Badge>}
        />
        <iframe
          title={`${tool.title} preview`}
          sandbox="allow-scripts"
          srcDoc={livePreview ?? ""}
          className="min-h-[320px] flex-1 bg-white"
        />
      </Panel>
    );
  }

  return (
    <Panel className="flex min-h-[360px] flex-col overflow-hidden">
      <PanelHeader
        title="Result"
        subtitle={tool.title}
        actions={
          <>
            {elapsedMs !== null && !running ? (
              <Badge>{elapsedMs} ms</Badge>
            ) : null}
            {result ? (
              <button
                type="button"
                onClick={() => setShowRawJson((v) => !v)}
                className="rounded px-2 py-1 text-[11px] font-medium cursor-pointer"
                style={{
                  background: showRawJson ? "var(--accent-tint)" : "var(--bg-elevated)",
                  color: showRawJson ? "var(--accent)" : "var(--text-muted)",
                }}
              >
                {showRawJson ? "Clean view" : "Raw JSON"}
              </button>
            ) : null}
          </>
        }
      />

      <div className="flex-1 space-y-3 overflow-y-auto p-4">
        {running ? (
          <div className="flex min-h-[240px] flex-col items-center justify-center gap-3">
            <Loader2 className="h-5 w-5 rk-spin" style={{ color: "var(--accent)" }} />
            <div className="text-[12px]" style={{ color: "var(--text-muted)" }}>
              Running {tool.title}…
            </div>
          </div>
        ) : null}

        {error && !running ? (
          <Banner tone="danger">{error}</Banner>
        ) : null}

        {saved && !running ? (
          <Banner
            tone="success"
            action={
              saved.path && isTauriRuntime() ? (
                <Button size="sm" variant="secondary" onClick={() => void revealInFolder(saved.path!)}>
                  Show in folder
                </Button>
              ) : null
            }
          >
            {saved.label}
          </Banner>
        ) : null}

        {!result && !running && !error ? (
          <EmptyState
            icon={<Play className="h-5 w-5" />}
            title={emptyTitle}
            description={
              contract.note ??
              (contract.input === "none"
                ? "Everything runs on this device."
                : "Your output will appear here, ready to copy, preview, or save.")
            }
            action={
              contract.input === "none" ? null : (
                <Badge>
                  <RotateCcw className="h-3 w-3" /> ⌘ / Ctrl + Enter to run
                </Badge>
              )
            }
          />
        ) : null}

        {result && !running && !showRawJson ? (
          <>
            {metrics.length > 0 ? (
              <div className="flex flex-wrap gap-1.5">
                {metrics.map((m) => (
                  <span
                    key={`${m.label}-${m.value}`}
                    className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-[11px]"
                    style={{
                      background:
                        m.tone === "success"
                          ? "var(--success-tint)"
                          : m.tone === "accent"
                            ? "var(--accent-tint)"
                            : "var(--bg-well)",
                      border: "1px solid var(--border-subtle)",
                    }}
                  >
                    <span style={{ color: "var(--text-muted)" }}>{m.label}</span>
                    <span
                      className="font-medium tabular-nums"
                      style={{
                        color:
                          m.tone === "success"
                            ? "var(--success)"
                            : m.tone === "accent"
                              ? "var(--accent)"
                              : "var(--text-primary)",
                      }}
                    >
                      {m.value}
                    </span>
                  </span>
                ))}
              </div>
            ) : null}

            {table ? (
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <span className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                    {table.rows.length} row{table.rows.length === 1 ? "" : "s"}
                  </span>
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() =>
                      void saveText(
                        [
                          table.columns.join(","),
                          ...table.rows.map((r) =>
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
                <div className="max-h-[360px] overflow-auto rounded-lg" style={{ border: "1px solid var(--border-subtle)" }}>
                  <table className="rk-table">
                    <thead>
                      <tr>
                        {table.columns.map((c) => (
                          <th key={c}>{c}</th>
                        ))}
                      </tr>
                    </thead>
                    <tbody>
                      {table.rows.map((row, idx) => (
                        <tr key={idx}>
                          {table.columns.map((c) => (
                            <td key={c}>{row[c]}</td>
                          ))}
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            ) : null}

            {multiArtifacts.length > 0 ? (
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <span className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                    {multiArtifacts.length} file{multiArtifacts.length === 1 ? "" : "s"} generated
                  </span>
                  <Button size="sm" variant="primary" onClick={() => void saveAll(multiArtifacts)}>
                    <Download className="h-3.5 w-3.5" />
                    Save all
                  </Button>
                </div>
                <div className="max-h-[360px] space-y-1.5 overflow-y-auto pr-1">
                  {multiArtifacts.map((item) => (
                    <div
                      key={item.filename}
                      className="flex items-center justify-between gap-2 rounded-lg px-2.5 py-2"
                      style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}
                    >
                      <div className="flex min-w-0 items-center gap-2.5">
                        {item.previewSrc ? (
                          <img
                            src={item.previewSrc}
                            alt={item.filename}
                            className="h-9 w-9 shrink-0 rounded object-cover"
                            style={{ border: "1px solid var(--border-subtle)" }}
                          />
                        ) : (
                          <FileText className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
                        )}
                        <div className="min-w-0">
                          <div className="truncate text-[12px] font-medium" style={{ color: "var(--text-primary)" }}>
                            {item.filename}
                          </div>
                          {item.subtitle ? (
                            <div className="text-[10.5px] tabular-nums" style={{ color: "var(--text-muted)" }}>
                              {item.subtitle}
                            </div>
                          ) : null}
                        </div>
                      </div>
                      <Button size="sm" variant="secondary" onClick={() => void saveBinary(item)}>
                        <Download className="h-3.5 w-3.5" />
                        Save
                      </Button>
                    </div>
                  ))}
                </div>
              </div>
            ) : null}

            {singleBinary ? (
              <div className="space-y-2.5 rounded-lg p-3" style={{ background: "var(--bg-well)", border: "1px solid var(--border-strong)" }}>
                {svgPreview ? (
                  <div className="flex items-center justify-center rounded-md bg-white p-3">
                    <img
                      src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(svgPreview)}`}
                      alt="SVG preview"
                      className="max-h-52 max-w-full object-contain"
                    />
                  </div>
                ) : singleBinary.previewSrc ? (
                  <div className="flex items-center justify-center rounded-md p-1.5" style={{ background: "var(--bg-canvas)" }}>
                    <img
                      src={singleBinary.previewSrc}
                      alt="Output preview"
                      className="max-h-60 max-w-full rounded object-contain"
                    />
                  </div>
                ) : singleBinary.mimeType.startsWith("audio/") ? (
                  <audio controls src={`data:${singleBinary.mimeType};base64,${singleBinary.base64}`} className="w-full" />
                ) : singleBinary.mimeType.startsWith("video/") ? (
                  <video
                    controls
                    src={`data:${singleBinary.mimeType};base64,${singleBinary.base64}`}
                    className="max-h-60 w-full rounded-md bg-black"
                  />
                ) : null}

                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex min-w-0 items-center gap-2">
                    <FileText className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
                    <div className="min-w-0">
                      <div className="truncate text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                        {singleBinary.filename}
                      </div>
                      <div className="text-[10.5px] tabular-nums" style={{ color: "var(--text-muted)" }}>
                        {singleBinary.ext.toUpperCase()}
                        {singleBinary.byteSize ? ` · ${formatBytes(singleBinary.byteSize)}` : ""}
                      </div>
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5">
                    {svgPreview ? (
                      <Button size="sm" variant="secondary" onClick={() => void saveText(svgPreview)}>
                        <Download className="h-3.5 w-3.5" />
                        Save SVG
                      </Button>
                    ) : null}
                    <Button size="sm" variant="primary" onClick={() => void saveBinary(singleBinary)}>
                      <Download className="h-3.5 w-3.5" />
                      Save {singleBinary.ext.toUpperCase()}
                    </Button>
                  </div>
                </div>
              </div>
            ) : null}

            {!singleBinary && multiArtifacts.length === 0 && (imagePreview || diskPaths.length > 0) ? (
              <div className="space-y-2.5 rounded-lg p-3" style={{ background: "var(--bg-well)", border: "1px solid var(--border-strong)" }}>
                {imagePreview ? (
                  <div className="flex items-center justify-center rounded-md p-1.5" style={{ background: "var(--bg-canvas)" }}>
                    <img src={imagePreview} alt="Output preview" className="max-h-60 max-w-full rounded object-contain" />
                  </div>
                ) : null}
                {diskPaths.map((p) => (
                  <div
                    key={p}
                    className="flex items-center justify-between gap-2 rounded-md px-2.5 py-2"
                    style={{ background: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}
                  >
                    <div className="min-w-0">
                      <div className="truncate text-[12px] font-medium" style={{ color: "var(--text-primary)" }}>
                        {fileBasename(p)}
                      </div>
                      <div className="truncate text-[10px] font-mono-code" style={{ color: "var(--text-muted)" }}>
                        {p}
                      </div>
                    </div>
                    <div className="flex shrink-0 items-center gap-1.5">
                      {isTauriRuntime() ? (
                        <Button size="sm" variant="secondary" onClick={() => void revealInFolder(p)}>
                          Show in folder
                        </Button>
                      ) : null}
                      <Button size="sm" variant="ghost" onClick={() => copy(p, p)}>
                        {copied === p ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
                        {copied === p ? "Copied" : "Copy path"}
                      </Button>
                    </div>
                  </div>
                ))}
              </div>
            ) : null}

            {primaryText !== null ? (
              <div className="space-y-2">
                <div className="flex items-center justify-end gap-1.5">
                  <Button size="sm" variant="secondary" onClick={() => copy(primaryText, "primary")}>
                    {copied === "primary" ? <Check className="h-3.5 w-3.5" style={{ color: "var(--success)" }} /> : <Copy className="h-3.5 w-3.5" />}
                    {copied === "primary" ? "Copied" : "Copy"}
                  </Button>
                  <Button size="sm" variant="secondary" onClick={() => void saveText(primaryText)}>
                    <Download className="h-3.5 w-3.5" />
                    Save {contract.outputExt?.toUpperCase() ?? "file"}
                  </Button>
                </div>
                <pre
                  className="max-h-[420px] overflow-auto whitespace-pre-wrap break-words rounded-lg p-3 font-mono-code text-[12px] leading-relaxed"
                  style={{ background: "var(--bg-well)", color: "var(--text-primary)", border: "1px solid var(--border-strong)" }}
                >
                  {primaryText}
                </pre>
              </div>
            ) : null}

            {!table && primaryText === null && kvRows.length > 0 ? (
              <div className="overflow-hidden rounded-lg" style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}>
                {kvRows.map((row) => (
                  <div
                    key={row.key}
                    className="flex items-center justify-between gap-3 px-3 py-2 text-[12px]"
                    style={{ borderBottom: "1px solid var(--border-subtle)" }}
                  >
                    <span className="shrink-0" style={{ color: "var(--text-secondary)" }}>
                      {row.label}
                    </span>
                    <div className="flex min-w-0 items-center gap-1.5">
                      <span className="truncate font-mono-code font-medium" style={{ color: "var(--text-primary)" }}>
                        {row.value}
                      </span>
                      <button
                        type="button"
                        onClick={() => copy(row.value, row.key)}
                        className="shrink-0 rounded p-1 cursor-pointer hover:opacity-80"
                        style={{ color: copied === row.key ? "var(--success)" : "var(--text-muted)" }}
                        aria-label={`Copy ${row.label}`}
                      >
                        {copied === row.key ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            ) : null}

            {!singleBinary &&
            multiArtifacts.length === 0 &&
            !table &&
            primaryText === null &&
            kvRows.length === 0 &&
            !imagePreview &&
            diskPaths.length === 0 ? (
              <pre
                className="max-h-[420px] overflow-auto rounded-lg p-3 font-mono-code text-[12px] leading-relaxed"
                style={{ background: "var(--bg-well)", color: "var(--text-primary)", border: "1px solid var(--border-strong)" }}
              >
                {JSON.stringify(sanitizeJsonForDisplay(result), null, 2)}
              </pre>
            ) : null}

            {primaryText === null && kvRows.length > 0 ? (
              <div className="flex justify-end">
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() =>
                    copy(JSON.stringify(sanitizeJsonForDisplay(result), null, 2), "raw")
                  }
                >
                  {copied === "raw" ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
                  Copy JSON
                </Button>
              </div>
            ) : null}
          </>
        ) : null}

        {result && !running && showRawJson ? (
          <pre
            className="max-h-[520px] overflow-auto rounded-lg p-3 font-mono-code text-[12px] leading-relaxed"
            style={{ background: "var(--bg-well)", color: "var(--text-primary)", border: "1px solid var(--border-strong)" }}
          >
            {JSON.stringify(sanitizeJsonForDisplay(result), null, 2)}
          </pre>
        ) : null}
      </div>
    </Panel>
  );
}
