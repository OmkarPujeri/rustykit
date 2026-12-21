import { useState } from "react";
import {
  CheckCircle2,
  Copy,
  Check,
  FolderOpen,
  Import,
  Package,
  RefreshCw,
  AlertTriangle,
  X,
} from "lucide-react";
import {
  importRuntimeBinary,
  isTauriRuntime,
  openManagedBinDir,
  pickFiles,
  type RuntimeDepStatus,
  type RuntimeStatus,
} from "../lib/tauri";
import { Button } from "./ui";

interface RuntimeDepsModalProps {
  open: boolean;
  status: RuntimeStatus | null;
  loading: boolean;
  onRefresh: () => void;
  onStatusChange: (next: RuntimeStatus) => void;
  onClose: () => void;
}

function statusPillStyle(dep: RuntimeDepStatus): React.CSSProperties {
  if (dep.available) {
    return { background: "rgba(16,185,129,0.14)", color: "var(--success)" };
  }
  if (dep.partial_fallback) {
    return { background: "var(--warning-tint)", color: "var(--warning)" };
  }
  return { background: "var(--bg-input)", color: "var(--text-muted)" };
}

function StatusPill({ dep }: { dep: RuntimeDepStatus }) {
  return (
    <span
      className="inline-flex items-center rounded-full px-2 py-0.5 text-[10.5px] font-medium"
      style={statusPillStyle(dep)}
    >
      {sourceText(dep)}
    </span>
  );
}

function NativePill({ children }: { children: string }) {
  return (
    <span
      className="inline-flex items-center rounded-full px-2 py-0.5 text-[10.5px] font-medium"
      style={{ background: "rgba(16,185,129,0.14)", color: "var(--success)" }}
    >
      {children}
    </span>
  );
}

function sourceText(dep: RuntimeDepStatus): string {
  if (dep.available) {
    if (dep.source === "bundled") return "Bundled";
    if (dep.source === "managed") return "Managed";
    if (dep.source === "override") return "Override";
    return "Installed";
  }
  if (dep.partial_fallback) return "Fallback active";
  return "Missing";
}

export function RuntimeDepsModal({
  open,
  status,
  loading,
  onRefresh,
  onStatusChange,
  onClose,
}: RuntimeDepsModalProps) {
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  if (!open) return null;

  const isWin = status?.platform === "windows";

  const handleCopy = async (id: string, cmd: string) => {
    try {
      await navigator.clipboard.writeText(cmd);
      setCopiedId(id);
      setTimeout(() => setCopiedId((prev) => (prev === id ? null : prev)), 1600);
    } catch {
      /* ignore clipboard error */
    }
  };

  const handleImport = async (dep: RuntimeDepStatus) => {
    setErr(null);
    setMsg(null);
    try {
      const picked = await pickFiles({
        multiple: false,
        title: `Select portable ${dep.id} binary`,
      });
      if (picked.length === 0) return;
      setBusyId(dep.id);
      const updated = await importRuntimeBinary(dep.id, picked[0]);
      onStatusChange(updated);
      setMsg(`Imported ${dep.label} into rustyKit's managed bin folder.`);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyId(null);
    }
  };

  const handleOpenDir = async () => {
    setErr(null);
    try {
      const dir = await openManagedBinDir();
      setMsg(`Opened ${dir}`);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4"
      style={{ background: "rgba(9,9,11,0.68)", backdropFilter: "blur(6px)" }}
      onClick={onClose}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Optional Local Packs and Sidecars"
        className="flex max-h-[85vh] w-full max-w-2xl flex-col overflow-hidden rounded-2xl shadow-2xl"
        style={{ background: "var(--bg-surface)", border: "1px solid var(--border-strong)" }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center justify-between gap-3 px-5 py-4"
          style={{ borderBottom: "1px solid var(--border-subtle)" }}
        >
          <div className="flex items-center gap-2.5">
            <div
              className="flex h-9 w-9 items-center justify-center rounded-xl"
              style={{ background: "var(--accent-tint)", color: "var(--accent)" }}
            >
              <Package className="h-4 w-4" />
            </div>
            <div>
              <h2 className="text-[14.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
                Optional Local Packs &amp; Sidecars
              </h2>
              <p className="text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                521+ tools run 100% natively in Rust. Add sidecars below to unlock every remaining tool.
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rk-iconbtn"
            aria-label="Close optional packs modal"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-3 overflow-y-auto px-5 py-4">
          {/* Built-in native upgrades */}
          <div
            className="rounded-xl p-3"
            style={{ background: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}
          >
            <div className="mb-1.5 flex items-center gap-2 text-[12px] font-medium" style={{ color: "var(--text-primary)" }}>
              <CheckCircle2 className="h-3.5 w-3.5" style={{ color: "var(--success)" }} />
              Built-in Native Engines Active
            </div>
            <div className="flex flex-wrap gap-1.5 text-[11px]" style={{ color: "var(--text-secondary)" }}>
              <NativePill>Symphonia Audio Decode (MP3 / M4A / FLAC / OGG / WAV)</NativePill>
              <NativePill>Native DOCX / PPTX → PDF (Tables &amp; Images)</NativePill>
              <NativePill>PDF Engine (60+ tools via lopdf)</NativePill>
            </div>
          </div>

          {!isTauriRuntime() ? (
            <div
              className="rounded-xl p-3 text-[12px]"
              style={{ background: "var(--warning-tint)", color: "var(--warning)" }}
            >
              Launch the rustyKit desktop app to inspect installed sidecars and import portable binaries.
            </div>
          ) : null}

          {msg ? (
            <div
              className="rounded-xl px-3 py-2 text-[11.5px]"
              style={{ background: "rgba(16,185,129,0.12)", color: "var(--success)" }}
            >
              {msg}
            </div>
          ) : null}

          {err ? (
            <div
              className="rounded-xl px-3 py-2 text-[11.5px]"
              style={{ background: "rgba(239,68,68,0.12)", color: "var(--danger)" }}
            >
              {err}
            </div>
          ) : null}

          {status?.dependencies.map((dep) => {
            const cmd = isWin ? dep.install_win : dep.install_mac;
            const copied = copiedId === dep.id;
            return (
              <div
                key={dep.id}
                className="space-y-2 rounded-xl p-3.5"
                style={{ background: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}
              >
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div className="min-w-0 flex-1 space-y-0.5">
                    <div className="flex flex-wrap items-center gap-2">
                      {dep.available ? (
                        <CheckCircle2 className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--success)" }} />
                      ) : (
                        <AlertTriangle
                          className="h-3.5 w-3.5 shrink-0"
                          style={{ color: dep.partial_fallback ? "var(--warning)" : "var(--text-muted)" }}
                        />
                      )}
                      <span className="text-[13px] font-semibold" style={{ color: "var(--text-primary)" }}>
                        {dep.label}
                      </span>
                      <StatusPill dep={dep} />
                    </div>
                    <p className="text-[11.5px] leading-relaxed" style={{ color: "var(--text-secondary)" }}>
                      {dep.summary}
                    </p>
                  </div>
                  {isTauriRuntime() ? (
                    <Button
                      variant="secondary"
                      size="sm"
                      loading={busyId === dep.id}
                      onClick={() => void handleImport(dep)}
                    >
                      <Import className="h-3 w-3" />
                      Import binary
                    </Button>
                  ) : null}
                </div>

                {dep.path ? (
                  <div
                    className="truncate rounded-lg px-2.5 py-1.5 font-mono text-[10.5px]"
                    style={{ background: "var(--bg-input)", color: "var(--text-muted)" }}
                    title={dep.path}
                  >
                    {dep.path}
                  </div>
                ) : null}

                {!dep.available ? (
                  <div
                    className="flex items-center justify-between gap-2 rounded-lg px-2.5 py-1.5"
                    style={{ background: "var(--bg-input)", border: "1px solid var(--border-subtle)" }}
                  >
                    <code className="truncate text-[11px]" style={{ color: "var(--text-primary)" }}>
                      {cmd}
                    </code>
                    <button
                      type="button"
                      onClick={() => void handleCopy(dep.id, cmd)}
                      className="inline-flex shrink-0 cursor-pointer items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] font-medium"
                      style={{ color: "var(--accent)" }}
                    >
                      {copied ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
                      {copied ? "Copied" : "Copy"}
                    </button>
                  </div>
                ) : null}
              </div>
            );
          })}
        </div>

        <div
          className="flex flex-wrap items-center justify-between gap-2 px-5 py-3"
          style={{ borderTop: "1px solid var(--border-subtle)" }}
        >
          <div className="flex items-center gap-2">
            {isTauriRuntime() ? (
              <Button variant="secondary" size="sm" onClick={() => void handleOpenDir()}>
                <FolderOpen className="h-3.5 w-3.5" />
                Open bin folder
              </Button>
            ) : null}
            <Button variant="secondary" size="sm" loading={loading} onClick={onRefresh}>
              <RefreshCw className="h-3.5 w-3.5" />
              Re-check
            </Button>
          </div>
          <Button variant="primary" size="sm" onClick={onClose}>
            Done
          </Button>
        </div>
      </div>
    </div>
  );
}
