import { useEffect, useMemo, useState } from "react";
import {
  ArrowLeftRight,
  Check,
  Copy,
  Download,
  Eye,
  FileText,
  Loader2,
  Maximize2,
  Play,
  RotateCcw,
  WrapText,
  X,
} from "lucide-react";
import { CodeView } from "./CodeView";
import { ImageCompare } from "./ImageCompare";
import { PdfPreview } from "./PdfPreview";
import { ResultTable } from "./ResultTable";
import { Badge, Banner, Button, EmptyState, IconButton, Panel, PanelHeader } from "./ui";
import { fileBasename, formatBytes, isImagePath } from "../lib/categories";
import {
  assetUrl,
  isTauriRuntime,
  pickFiles,
  pickSavePath,
  revealInFolder,
  saveBase64File,
  saveBase64FilesToDir,
  saveFileFromPath,
  saveFilesFromPathsToDir,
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

function utf8ToBase64(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

interface ToolResultProps {
  tool: ToolDefinition;
  contract: ToolContract;
  result: Record<string, unknown> | null;
  running: boolean;
  elapsedMs: number | null;
  error: string | null;
  livePreview?: string;
  inputPaths?: string[];
  onUseOutputAsInput?: (text: string) => void;
  onResetPlayground?: () => void;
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
  inputPaths = [],
  onUseOutputAsInput,
  onResetPlayground,
  onError,
}: ToolResultProps) {
  const [showRawJson, setShowRawJson] = useState(false);
  const [copied, setCopied] = useState<string | null>(null);
  const [saved, setSaved] = useState<{ label: string; path?: string } | null>(null);
  const [wrap, setWrap] = useState(true);
  const [showPdfPreview, setShowPdfPreview] = useState(true);
  const [expanded, setExpanded] = useState(false);
  const [pgManualSrc, setPgManualSrc] = useState<string>("");
  const [pgLive, setPgLive] = useState(true);

  useEffect(() => {
    setShowRawJson(false);
    setSaved(null);
    setCopied(null);
    setExpanded(false);
    setShowPdfPreview(true);
  }, [tool.slug]);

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

  const beforeImageSrc = useMemo(() => {
    if (!isTauriRuntime() || inputPaths.length !== 1) return null;
    return isImagePath(inputPaths[0]) ? assetUrl(inputPaths[0]) : null;
  }, [inputPaths]);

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
        if (artifact.sourcePath) {
          await saveFileFromPath(artifact.sourcePath, chosen);
        } else if (artifact.base64) {
          await saveBase64File(chosen, artifact.base64);
        }
        setSaved({ label: `Saved ${fileBasename(chosen)}`, path: chosen });
      } else if (artifact.base64) {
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
        const pathFiles = artifacts
          .filter((a) => a.sourcePath)
          .map((a) => ({ filename: a.filename, source: a.sourcePath! }));
        const base64Files = artifacts
          .filter((a) => !a.sourcePath && a.base64)
          .map((a) => ({ filename: a.filename, base64: a.base64! }));
        let output: string[] = [];
        if (pathFiles.length > 0) {
          output = output.concat(await saveFilesFromPathsToDir(picked[0], pathFiles));
        }
        if (base64Files.length > 0) {
          output = output.concat(await saveBase64FilesToDir(picked[0], base64Files));
        }
        setSaved({ label: `Saved ${output.length} files to ${fileBasename(picked[0])}`, path: picked[0] });
      } else {
        for (const a of artifacts) {
          if (a.base64) {
            triggerBrowserBlobDownload(base64ToBytes(a.base64), a.filename, a.mimeType);
          }
        }
        setSaved({ label: `Downloaded ${artifacts.length} files` });
      }
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  };

  const saveText = async (text: string, forcedExt?: string) => {
    const ext = forcedExt ?? contract.outputExt ?? "txt";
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
        await saveBase64File(chosen, utf8ToBase64(text));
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
        ? "Set the options and run"
        : contract.inputOptional
          ? "Add a file, or run with defaults"
          : "Choose a file to get started";

  if (contract.interactive && tool.engine === "WebPlayground") {
    const srcDoc = pgLive ? (livePreview ?? "") : pgManualSrc;
    return (
      <Panel className="flex min-h-[460px] flex-col overflow-hidden">
        <PanelHeader
          title="Live preview"
          subtitle="Sandboxed, offline"
          actions={
            <>
              <button
                type="button"
                className="rk-chip !py-1 !text-[10.5px]"
                data-active={pgLive}
                onClick={() => {
                  if (pgLive) setPgManualSrc(livePreview ?? "");
                  setPgLive((v) => !v);
                }}
              >
                {pgLive ? "Live" : "Manual"}
              </button>
              {!pgLive ? (
                <Button size="sm" variant="primary" onClick={() => setPgManualSrc(livePreview ?? "")}>
                  <Play className="h-3 w-3 fill-current" />
                  Run
                </Button>
              ) : null}
              {onResetPlayground ? (
                <Button size="sm" variant="ghost" onClick={onResetPlayground}>
                  <RotateCcw className="h-3 w-3" />
                  Reset
                </Button>
              ) : null}
              <IconButton label="Expand preview" onClick={() => setExpanded(true)}>
                <Maximize2 className="h-3.5 w-3.5" />
              </IconButton>
            </>
          }
        />
        <iframe
          title={`${tool.title} preview`}
          sandbox="allow-scripts"
          srcDoc={srcDoc}
          className="min-h-[400px] flex-1 bg-white"
        />
        {expanded ? (
          <div className="fixed inset-0 z-50 flex flex-col p-6" style={{ background: "rgba(9,9,11,0.82)", backdropFilter: "blur(6px)" }}>
            <div className="mb-3 flex items-center justify-between text-white">
              <span className="text-[14px] font-semibold">{tool.title} — Preview</span>
              <IconButton label="Close fullscreen preview" onClick={() => setExpanded(false)}>
                <X className="h-4 w-4 text-white" />
              </IconButton>
            </div>
            <iframe
              title={`${tool.title} fullscreen preview`}
              sandbox="allow-scripts"
              srcDoc={srcDoc}
              className="flex-1 rounded-xl bg-white"
            />
          </div>
        ) : null}
      </Panel>
    );
  }

  return (
    <Panel className="flex min-h-[380px] flex-col overflow-hidden">
      <PanelHeader
        title="Result"
        subtitle={tool.title}
        actions={
          <>
            {elapsedMs !== null && !running ? <Badge>{elapsedMs} ms</Badge> : null}
            {result && (primaryText !== null || showRawJson) ? (
              <IconButton
                label={expanded ? "Close expanded view" : "Expand result"}
                onClick={() => setExpanded(true)}
              >
                <Maximize2 className="h-3.5 w-3.5" />
              </IconButton>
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

        {error && !running ? <Banner tone="danger">{error}</Banner> : null}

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
              <ResultTable table={table} onSaveCsv={(csv) => void saveText(csv, "csv")} />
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
                <div className="max-h-[380px] space-y-1.5 overflow-y-auto pr-1">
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
                            className="h-10 w-10 shrink-0 rounded object-cover rk-checkerboard"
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
                  <ImageCompare
                    afterSrc={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(svgPreview)}`}
                    alt="SVG preview"
                  />
                ) : singleBinary.previewSrc ? (
                  <ImageCompare
                    beforeSrc={beforeImageSrc}
                    afterSrc={singleBinary.previewSrc}
                    alt={singleBinary.filename}
                  />
                ) : singleBinary.mimeType === "application/pdf" ? (
                  <div className="space-y-2">
                    <div className="flex items-center justify-end">
                      <button
                        type="button"
                        onClick={() => setShowPdfPreview((v) => !v)}
                        className="rk-chip !py-1 !text-[10.5px]"
                        data-active={showPdfPreview}
                      >
                        <Eye className="h-3 w-3" />
                        {showPdfPreview ? "Hide preview" : "Preview PDF"}
                      </button>
                    </div>
                    {showPdfPreview ? (
                      <PdfPreview
                        base64={singleBinary.base64}
                        src={singleBinary.sourcePath ? assetUrl(singleBinary.sourcePath) : undefined}
                        title={tool.title}
                      />
                    ) : null}
                  </div>
                ) : singleBinary.mimeType.startsWith("audio/") ? (
                  <audio
                    controls
                    src={
                      singleBinary.sourcePath
                        ? assetUrl(singleBinary.sourcePath)
                        : `data:${singleBinary.mimeType};base64,${singleBinary.base64 ?? ""}`
                    }
                    className="w-full"
                  />
                ) : singleBinary.mimeType.startsWith("video/") ? (
                  <video
                    controls
                    src={
                      singleBinary.sourcePath
                        ? assetUrl(singleBinary.sourcePath)
                        : `data:${singleBinary.mimeType};base64,${singleBinary.base64 ?? ""}`
                    }
                    className="max-h-72 w-full rounded-md bg-black"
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
                      <Button size="sm" variant="secondary" onClick={() => void saveText(svgPreview, "svg")}>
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

            {!singleBinary && multiArtifacts.length === 0 && svgPreview && primaryText === null ? (
              <ImageCompare
                afterSrc={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(svgPreview)}`}
                alt="SVG preview"
              />
            ) : null}

            {!singleBinary && multiArtifacts.length === 0 && (imagePreview || diskPaths.length > 0) ? (
              <div className="space-y-2.5 rounded-lg p-3" style={{ background: "var(--bg-well)", border: "1px solid var(--border-strong)" }}>
                {imagePreview ? (
                  <ImageCompare beforeSrc={beforeImageSrc} afterSrc={imagePreview} alt="Output preview" />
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
                {svgPreview ? (
                  <ImageCompare
                    afterSrc={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(svgPreview)}`}
                    alt="SVG preview"
                  />
                ) : null}
                <div className="flex flex-wrap items-center justify-between gap-1.5">
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      onClick={() => setWrap((w) => !w)}
                      className="rk-chip !py-1 !text-[10.5px]"
                      data-active={wrap}
                    >
                      <WrapText className="h-3 w-3" />
                      Wrap
                    </button>
                    {contract.input === "text" && onUseOutputAsInput ? (
                      <Button size="sm" variant="ghost" onClick={() => onUseOutputAsInput(primaryText)}>
                        <ArrowLeftRight className="h-3.5 w-3.5" />
                        Use as input
                      </Button>
                    ) : null}
                  </div>
                  <div className="flex items-center gap-1.5">
                    <Button size="sm" variant="secondary" onClick={() => copy(primaryText, "primary")}>
                      {copied === "primary" ? <Check className="h-3.5 w-3.5" style={{ color: "var(--success)" }} /> : <Copy className="h-3.5 w-3.5" />}
                      {copied === "primary" ? "Copied" : "Copy"}
                    </Button>
                    <Button size="sm" variant="secondary" onClick={() => void saveText(primaryText)}>
                      <Download className="h-3.5 w-3.5" />
                      Save {contract.outputExt?.toUpperCase() ?? "file"}
                    </Button>
                  </div>
                </div>
                <CodeView code={primaryText} ext={contract.outputExt} wrap={wrap} />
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
            !svgPreview &&
            !imagePreview &&
            diskPaths.length === 0 ? (
              <CodeView code={JSON.stringify(sanitizeJsonForDisplay(result), null, 2)} ext="json" wrap={wrap} />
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
          <CodeView
            code={JSON.stringify(sanitizeJsonForDisplay(result), null, 2)}
            ext="json"
            wrap={wrap}
            maxHeightClass="max-h-[520px]"
          />
        ) : null}
      </div>

      {expanded && result ? (
        <div
          className="fixed inset-0 z-50 flex flex-col p-6"
          style={{ background: "rgba(9,9,11,0.86)", backdropFilter: "blur(6px)" }}
        >
          <div className="mb-3 flex items-center justify-between text-white">
            <span className="text-[14px] font-semibold">{tool.title} — Output</span>
            <div className="flex items-center gap-2">
              {primaryText !== null ? (
                <Button size="sm" variant="secondary" onClick={() => copy(primaryText, "expanded")}>
                  {copied === "expanded" ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
                  {copied === "expanded" ? "Copied" : "Copy"}
                </Button>
              ) : null}
              <IconButton label="Close expanded view" onClick={() => setExpanded(false)}>
                <X className="h-4 w-4 text-white" />
              </IconButton>
            </div>
          </div>
          <div className="min-h-0 flex-1 overflow-auto rounded-xl">
            <CodeView
              code={
                showRawJson || primaryText === null
                  ? JSON.stringify(sanitizeJsonForDisplay(result), null, 2)
                  : primaryText
              }
              ext={showRawJson || primaryText === null ? "json" : contract.outputExt}
              wrap={wrap}
              maxHeightClass="min-h-full"
            />
          </div>
        </div>
      ) : null}
    </Panel>
  );
}
