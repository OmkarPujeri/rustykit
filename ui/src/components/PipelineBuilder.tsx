import { useEffect, useMemo, useState } from "react";
import {
  AlertCircle,
  ArrowDown,
  ArrowUp,
  Check,
  CheckCircle2,
  Copy,
  FileText,
  FolderOpen,
  Play,
  Plus,
  Search,
  Trash2,
  Waypoints,
} from "lucide-react";
import {
  CATEGORY_META,
  fileBasename,
  isImagePath,
} from "../lib/categories";
import { assetUrl, isTauriRuntime, pickFiles, runPipeline } from "../lib/tauri";
import type {
  PipelineOutput,
  PipelineStep,
  ToolDefinition,
} from "../types/rustykit";

export interface PipelineSeed {
  title?: string;
  inputPaths?: string[];
  stepSlugs?: string[];
}

interface PipelineBuilderProps {
  tools: ToolDefinition[];
  seed: PipelineSeed | null;
  onClearSeed: () => void;
}

interface EditableStep {
  id: string;
  tool_slug: string;
  paramsJson: string;
}

let stepCounter = 1;
function nextStepId(): string {
  return `step-${stepCounter++}`;
}

export function PipelineBuilder({
  tools,
  seed,
  onClearSeed,
}: PipelineBuilderProps) {
  const [inputPaths, setInputPaths] = useState<string[]>([]);
  const [outputDir, setOutputDir] = useState("");
  const [steps, setSteps] = useState<EditableStep[]>([]);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [pickerQuery, setPickerQuery] = useState("");
  const [running, setRunning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [output, setOutput] = useState<PipelineOutput | null>(null);
  const [copiedPath, setCopiedPath] = useState<string | null>(null);

  const toolBySlug = useMemo(() => {
    const map = new Map<string, ToolDefinition>();
    for (const t of tools) map.set(t.slug, t);
    return map;
  }, [tools]);

  useEffect(() => {
    if (!seed) return;
    if (seed.inputPaths?.length) {
      setInputPaths(seed.inputPaths);
    }
    if (seed.stepSlugs?.length) {
      setSteps(
        seed.stepSlugs.map((slug) => ({
          id: nextStepId(),
          tool_slug: slug,
          paramsJson: "{}",
        }))
      );
    }
    setOutput(null);
    setError(null);
    onClearSeed();
  }, [seed, onClearSeed]);

  const filteredTools = useMemo(() => {
    const q = pickerQuery.trim().toLowerCase();
    const list = tools.filter((t) => {
      if (!q) return true;
      return (
        t.title.toLowerCase().includes(q) ||
        t.slug.toLowerCase().includes(q) ||
        t.primary_category.toLowerCase().includes(q) ||
        t.tags.some((tag) => tag.toLowerCase().includes(q))
      );
    });
    // Prefer pipeline-capable tools first
    return list
      .sort((a, b) => Number(b.supports_pipeline) - Number(a.supports_pipeline))
      .slice(0, 40);
  }, [tools, pickerQuery]);

  const addStep = (slug: string) => {
    setSteps((prev) => [
      ...prev,
      { id: nextStepId(), tool_slug: slug, paramsJson: "{}" },
    ]);
    setPickerOpen(false);
    setPickerQuery("");
  };

  const moveStep = (index: number, delta: -1 | 1) => {
    setSteps((prev) => {
      const target = index + delta;
      if (target < 0 || target >= prev.length) return prev;
      const copy = [...prev];
      const [item] = copy.splice(index, 1);
      copy.splice(target, 0, item);
      return copy;
    });
  };

  const removeStep = (id: string) => {
    setSteps((prev) => prev.filter((s) => s.id !== id));
  };

  const updateStepParams = (id: string, paramsJson: string) => {
    setSteps((prev) =>
      prev.map((s) => (s.id === id ? { ...s, paramsJson } : s))
    );
  };

  const handlePickInputs = async () => {
    const picked = await pickFiles({
      multiple: true,
      title: "Select pipeline input files",
    });
    if (picked.length > 0) {
      setInputPaths((prev) => Array.from(new Set([...prev, ...picked])));
    }
  };

  const handlePickOutputDir = async () => {
    const picked = await pickFiles({
      directory: true,
      title: "Select pipeline output folder",
    });
    if (picked[0]) setOutputDir(picked[0]);
  };

  const handleRunPipeline = async () => {
    if (steps.length === 0) {
      setError("Add at least one step to run the pipeline.");
      return;
    }
    setError(null);
    setOutput(null);
    setRunning(true);

    try {
      const parsedSteps: PipelineStep[] = steps.map((s, idx) => {
        let params: Record<string, unknown> = {};
        if (s.paramsJson.trim()) {
          const parsed = JSON.parse(s.paramsJson);
          if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
            throw new Error(`Step ${idx + 1} (${s.tool_slug}) params must be a JSON object.`);
          }
          params = parsed as Record<string, unknown>;
        }
        return { tool_slug: s.tool_slug, params };
      });

      if (!isTauriRuntime()) {
        setOutput({
          summary: `Browser preview: validated ${parsedSteps.length} pipeline step(s). Run inside Tauri desktop to execute on disk.`,
          output_paths: inputPaths,
          step_logs: parsedSteps.map(
            (st, idx) => `Step ${idx + 1} (${st.tool_slug}) queued (preview mode)`
          ),
        });
        return;
      }

      const res = await runPipeline(
        inputPaths,
        parsedSteps,
        outputDir.trim() || undefined
      );
      setOutput(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setRunning(false);
    }
  };

  return (
    <div className="mx-auto max-w-6xl space-y-5 pb-12">
      {/* Header */}
      <header
        className="flex flex-col gap-4 rounded-xl p-5 md:flex-row md:items-center md:justify-between"
        style={{
          background: "var(--bg-surface)",
          border: "1px solid var(--border-subtle)",
        }}
      >
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <Waypoints className="h-4 w-4" style={{ color: "var(--accent)" }} />
            <span
              className="text-xs font-semibold uppercase tracking-wider"
              style={{ color: "var(--accent)" }}
            >
              Chained Offline Workflows
            </span>
          </div>
          <h1
            className="text-xl font-semibold tracking-tight"
            style={{ color: "var(--text-primary)" }}
          >
            Pipeline Builder
          </h1>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Chain multiple tools together. Each step automatically forwards its
            output files and text payload to the next step.
          </p>
        </div>

        <button
          type="button"
          onClick={handleRunPipeline}
          disabled={running || steps.length === 0}
          className="inline-flex items-center gap-2 rounded-lg px-4 py-2.5 text-sm font-medium text-white transition disabled:opacity-50 cursor-pointer shrink-0"
          style={{ background: "var(--accent)" }}
        >
          <Play className="h-4 w-4 fill-current" />
          {running ? "Running Pipeline..." : `Run Pipeline (${steps.length})`}
        </button>
      </header>

      <div className="grid gap-5 lg:grid-cols-12">
        {/* Left: Input files & Output Dir */}
        <section
          className="lg:col-span-4 rounded-xl p-4 space-y-4 h-fit"
          style={{
            background: "var(--bg-surface)",
            border: "1px solid var(--border-subtle)",
          }}
        >
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span
                className="text-xs font-semibold uppercase tracking-wider"
                style={{ color: "var(--text-muted)" }}
              >
                Input Files ({inputPaths.length})
              </span>
              <button
                type="button"
                onClick={handlePickInputs}
                className="inline-flex items-center gap-1 rounded-md px-2.5 py-1 text-xs font-medium cursor-pointer"
                style={{
                  background: "var(--bg-elevated)",
                  color: "var(--text-primary)",
                  border: "1px solid var(--border-subtle)",
                }}
              >
                <FolderOpen className="h-3.5 w-3.5" />
                Add Files
              </button>
            </div>

            {inputPaths.length === 0 ? (
              <div
                className="rounded-lg border border-dashed p-5 text-center text-xs"
                style={{
                  borderColor: "var(--border-strong)",
                  color: "var(--text-muted)",
                  background: "var(--bg-subtle)",
                }}
              >
                No input files selected yet.
              </div>
            ) : (
              <div className="space-y-1.5 max-h-56 overflow-y-auto">
                {inputPaths.map((p) => (
                  <div
                    key={p}
                    className="flex items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-xs"
                    style={{
                      background: "var(--bg-elevated)",
                      border: "1px solid var(--border-subtle)",
                    }}
                  >
                    <div className="flex items-center gap-2 min-w-0">
                      <FileText
                        className="h-3.5 w-3.5 shrink-0"
                        style={{ color: "var(--accent)" }}
                      />
                      <span
                        className="truncate"
                        title={p}
                        style={{ color: "var(--text-primary)" }}
                      >
                        {fileBasename(p)}
                      </span>
                    </div>
                    <button
                      type="button"
                      onClick={() =>
                        setInputPaths((prev) => prev.filter((item) => item !== p))
                      }
                      className="shrink-0 p-0.5 hover:opacity-80 cursor-pointer"
                      style={{ color: "var(--text-muted)" }}
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div
            className="space-y-1.5 pt-3"
            style={{ borderTop: "1px solid var(--border-subtle)" }}
          >
            <span
              className="block text-xs font-semibold uppercase tracking-wider"
              style={{ color: "var(--text-muted)" }}
            >
              Output Directory
            </span>
            <div className="flex gap-1.5">
              <input
                type="text"
                value={outputDir}
                onChange={(e) => setOutputDir(e.target.value)}
                placeholder="Temp pipeline folder if empty"
                className="w-full rounded-lg px-2.5 py-1.5 text-xs font-mono-code outline-none"
                style={{
                  background: "var(--bg-canvas)",
                  color: "var(--text-primary)",
                  border: "1px solid var(--border-strong)",
                }}
              />
              <button
                type="button"
                onClick={handlePickOutputDir}
                className="shrink-0 rounded-lg px-2.5 py-1.5 text-xs cursor-pointer"
                style={{
                  background: "var(--bg-elevated)",
                  color: "var(--text-primary)",
                  border: "1px solid var(--border-subtle)",
                }}
              >
                <FolderOpen className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
        </section>

        {/* Right: Steps Chain + Output */}
        <section className="lg:col-span-8 space-y-4">
          <div
            className="rounded-xl p-4 space-y-3"
            style={{
              background: "var(--bg-surface)",
              border: "1px solid var(--border-subtle)",
            }}
          >
            <div className="flex items-center justify-between">
              <span
                className="text-xs font-semibold uppercase tracking-wider"
                style={{ color: "var(--text-muted)" }}
              >
                Pipeline Steps ({steps.length})
              </span>
              <button
                type="button"
                onClick={() => setPickerOpen((v) => !v)}
                className="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium text-white cursor-pointer"
                style={{ background: "var(--accent)" }}
              >
                <Plus className="h-3.5 w-3.5" />
                Add Step
              </button>
            </div>

            {/* Inline Tool Picker */}
            {pickerOpen && (
              <div
                className="rounded-lg p-3 space-y-2.5"
                style={{
                  background: "var(--bg-subtle)",
                  border: "1px solid var(--border-strong)",
                }}
              >
                <div className="flex items-center gap-2 rounded-md px-2.5 py-1.5" style={{ background: "var(--bg-canvas)", border: "1px solid var(--border-subtle)" }}>
                  <Search className="h-3.5 w-3.5" style={{ color: "var(--text-muted)" }} />
                  <input
                    type="text"
                    value={pickerQuery}
                    onChange={(e) => setPickerQuery(e.target.value)}
                    placeholder={`Search ${tools.length} tools to add as a step...`}
                    className="w-full bg-transparent text-xs outline-none"
                    style={{ color: "var(--text-primary)" }}
                    autoFocus
                  />
                </div>
                <div className="max-h-52 overflow-y-auto space-y-1">
                  {filteredTools.map((t) => {
                    const cat = CATEGORY_META[t.primary_category];
                    return (
                      <button
                        key={t.slug}
                        type="button"
                        onClick={() => addStep(t.slug)}
                        className="flex w-full items-center justify-between gap-2 rounded-md px-2.5 py-2 text-left text-xs transition hover:brightness-125 cursor-pointer"
                        style={{ background: "var(--bg-surface)" }}
                      >
                        <div className="min-w-0">
                          <div className="font-medium truncate" style={{ color: "var(--text-primary)" }}>
                            {t.title}
                          </div>
                          <div className="text-[11px] truncate" style={{ color: "var(--text-muted)" }}>
                            {t.slug} • {t.description}
                          </div>
                        </div>
                        <span
                          className="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium"
                          style={{
                            background: "var(--bg-elevated)",
                            color: cat?.accent ?? "var(--text-secondary)",
                          }}
                        >
                          {cat?.label ?? t.primary_category}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            {/* Step Cards */}
            {steps.length === 0 ? (
              <div
                className="rounded-lg border border-dashed py-10 text-center text-xs"
                style={{
                  borderColor: "var(--border-strong)",
                  color: "var(--text-muted)",
                  background: "var(--bg-subtle)",
                }}
              >
                Click &ldquo;Add Step&rdquo; to chain tools together (e.g. Image Resize → Image Convert → ZIP Archive).
              </div>
            ) : (
              <div className="space-y-2.5">
                {steps.map((step, idx) => {
                  const meta = toolBySlug.get(step.tool_slug);
                  return (
                    <div
                      key={step.id}
                      className="rounded-lg p-3 space-y-2"
                      style={{
                        background: "var(--bg-elevated)",
                        border: "1px solid var(--border-subtle)",
                      }}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-2.5 min-w-0">
                          <span
                            className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-xs font-semibold tabular-nums"
                            style={{
                              background: "var(--accent-tint)",
                              color: "var(--accent)",
                            }}
                          >
                            {idx + 1}
                          </span>
                          <div className="min-w-0">
                            <div
                              className="truncate text-sm font-medium"
                              style={{ color: "var(--text-primary)" }}
                            >
                              {meta?.title ?? step.tool_slug}
                            </div>
                            <div
                              className="truncate text-[11px] font-mono-code"
                              style={{ color: "var(--text-muted)" }}
                            >
                              {step.tool_slug}
                              {meta ? ` • ${meta.engine}` : ""}
                            </div>
                          </div>
                        </div>

                        <div className="flex items-center gap-1 shrink-0">
                          <button
                            type="button"
                            onClick={() => moveStep(idx, -1)}
                            disabled={idx === 0}
                            className="rounded p-1 disabled:opacity-30 cursor-pointer"
                            style={{ color: "var(--text-secondary)" }}
                            title="Move up"
                          >
                            <ArrowUp className="h-3.5 w-3.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => moveStep(idx, 1)}
                            disabled={idx === steps.length - 1}
                            className="rounded p-1 disabled:opacity-30 cursor-pointer"
                            style={{ color: "var(--text-secondary)" }}
                            title="Move down"
                          >
                            <ArrowDown className="h-3.5 w-3.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => removeStep(step.id)}
                            className="rounded p-1 cursor-pointer"
                            style={{ color: "var(--danger)" }}
                            title="Remove step"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        </div>
                      </div>

                      <div>
                        <label className="block text-[10px] font-medium uppercase tracking-wider mb-1" style={{ color: "var(--text-muted)" }}>
                          Step Parameters (JSON)
                        </label>
                        <input
                          type="text"
                          value={step.paramsJson}
                          onChange={(e) => updateStepParams(step.id, e.target.value)}
                          spellCheck={false}
                          placeholder='{"width": 1200, "quality": 85}'
                          className="w-full rounded-md px-2.5 py-1.5 text-xs font-mono-code outline-none"
                          style={{
                            background: "var(--bg-canvas)",
                            color: "var(--text-primary)",
                            border: "1px solid var(--border-subtle)",
                          }}
                        />
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          {/* Error */}
          {error && (
            <div
              className="flex items-start gap-2 rounded-xl p-3.5 text-xs"
              style={{
                background: "rgba(239, 68, 68, 0.12)",
                color: "var(--danger)",
                border: "1px solid rgba(239, 68, 68, 0.3)",
              }}
            >
              <AlertCircle className="h-4 w-4 shrink-0 mt-0.5" />
              <div className="font-mono-code break-words">{error}</div>
            </div>
          )}

          {/* Pipeline Output */}
          {output && (
            <div
              className="rounded-xl p-4 space-y-4"
              style={{
                background: "var(--bg-surface)",
                border: "1px solid var(--border-strong)",
              }}
            >
              <div className="flex items-center gap-2">
                <CheckCircle2 className="h-4 w-4" style={{ color: "var(--success)" }} />
                <span
                  className="text-sm font-medium"
                  style={{ color: "var(--text-primary)" }}
                >
                  {output.summary}
                </span>
              </div>

              {output.step_logs.length > 0 && (
                <div className="space-y-1">
                  <div
                    className="text-[11px] font-semibold uppercase tracking-wider"
                    style={{ color: "var(--text-muted)" }}
                  >
                    Step Execution Log
                  </div>
                  <div
                    className="rounded-lg p-3 space-y-1 text-xs font-mono-code"
                    style={{
                      background: "var(--bg-canvas)",
                      border: "1px solid var(--border-subtle)",
                      color: "var(--text-secondary)",
                    }}
                  >
                    {output.step_logs.map((log, i) => (
                      <div key={i}>{log}</div>
                    ))}
                  </div>
                </div>
              )}

              {output.output_paths.length > 0 && (
                <div className="space-y-2">
                  <div
                    className="text-[11px] font-semibold uppercase tracking-wider"
                    style={{ color: "var(--text-muted)" }}
                  >
                    Output Files ({output.output_paths.length})
                  </div>
                  <div className="space-y-1.5">
                    {output.output_paths.map((p) => (
                      <div
                        key={p}
                        className="rounded-lg p-2.5 space-y-2"
                        style={{
                          background: "var(--bg-elevated)",
                          border: "1px solid var(--border-subtle)",
                        }}
                      >
                        <div className="flex items-center justify-between gap-2 text-xs">
                          <span
                            className="truncate font-mono-code"
                            style={{ color: "var(--text-primary)" }}
                          >
                            {p}
                          </span>
                          <button
                            type="button"
                            onClick={() => {
                              navigator.clipboard.writeText(p);
                              setCopiedPath(p);
                              setTimeout(() => setCopiedPath(null), 1500);
                            }}
                            className="inline-flex items-center gap-1 shrink-0 rounded px-2 py-0.5 text-[11px] cursor-pointer"
                            style={{
                              background: "var(--bg-surface)",
                              color: "var(--text-secondary)",
                            }}
                          >
                            {copiedPath === p ? (
                              <Check className="h-3 w-3" style={{ color: "var(--success)" }} />
                            ) : (
                              <Copy className="h-3 w-3" />
                            )}
                            {copiedPath === p ? "Copied" : "Copy"}
                          </button>
                        </div>
                        {isImagePath(p) && isTauriRuntime() && (
                          <img
                            src={assetUrl(p)}
                            alt={fileBasename(p)}
                            className="max-h-40 rounded object-contain"
                          />
                        )}
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
