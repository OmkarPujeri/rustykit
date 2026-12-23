import { useEffect, useMemo, useState } from "react";
import {
  AlertCircle,
  ArrowDown,
  ArrowUp,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  FileText,
  FolderOpen,
  Plus,
  Play,
  Search,
  Trash2,
} from "lucide-react";
import { Badge, Banner, Button, IconButton, Panel, SectionLabel, TextInput } from "./ui";
import { ToolFields } from "./ToolFields";
import "../lib/contracts";
import { buildFieldParams, initialFieldValues } from "../lib/buildParams";
import { CATEGORY_META, categoryCssVars, fileBasename, isImagePath } from "../lib/categories";
import { resolveContract, type FieldValues } from "../lib/toolContract";
import { assetUrl, isTauriRuntime, pickFiles, revealInFolder, runPipeline } from "../lib/tauri";
import type { PipelineOutput, PipelineStep, ToolDefinition } from "../types/rustykit";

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
  toolSlug: string;
  values: FieldValues;
  jsonText: string;
  advanced: boolean;
}

let stepCounter = 1;
const nextId = () => `step-${stepCounter++}`;

const RECIPES: { label: string; steps: string[] }[] = [
  { label: "Web-ready image", steps: ["image-resize", "image-compress", "image-convert"] },
  { label: "PDF cleanup", steps: ["pdf-compress", "pdf-split"] },
  { label: "Image → PDF", steps: ["image-compress", "images-to-pdf"] },
];

export function PipelineBuilder({ tools, seed, onClearSeed }: PipelineBuilderProps) {
  const [inputPaths, setInputPaths] = useState<string[]>([]);
  const [outputDir, setOutputDir] = useState("");
  const [steps, setSteps] = useState<EditableStep[]>([]);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [pickerQuery, setPickerQuery] = useState("");
  const [running, setRunning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [output, setOutput] = useState<PipelineOutput | null>(null);

  const toolBySlug = useMemo(() => new Map(tools.map((t) => [t.slug, t])), [tools]);

  const createStep = (slug: string): EditableStep => {
    const tool = toolBySlug.get(slug);
    const values = tool ? initialFieldValues(resolveContract(tool)) : {};
    return { id: nextId(), toolSlug: slug, values, jsonText: "{}", advanced: false };
  };

  useEffect(() => {
    if (!seed) return;
    if (seed.inputPaths?.length) setInputPaths(seed.inputPaths);
    if (seed.stepSlugs?.length) {
      setSteps(seed.stepSlugs.map((slug) => createStep(slug)));
    }
    setOutput(null);
    setError(null);
    onClearSeed();
    // createStep depends on the current catalog; intentional one-shot seed.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [seed, onClearSeed]);

  const filteredTools = useMemo(() => {
    const q = pickerQuery.trim().toLowerCase();
    return tools
      .filter((tool) => {
        if (!q) return true;
        return (
          tool.title.toLowerCase().includes(q) ||
          tool.slug.toLowerCase().includes(q) ||
          tool.primary_category.toLowerCase().includes(q) ||
          tool.tags.some((tag) => tag.toLowerCase().includes(q))
        );
      })
      .sort((a, b) => Number(b.supports_pipeline) - Number(a.supports_pipeline))
      .slice(0, 40);
  }, [tools, pickerQuery]);

  const addStep = (slug: string) => {
    setSteps((prev) => [...prev, createStep(slug)]);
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

  const updateStep = (id: string, patch: Partial<EditableStep>) => {
    setSteps((prev) => prev.map((step) => (step.id === id ? { ...step, ...patch } : step)));
  };

  const pickInputs = async () => {
    const picked = await pickFiles({ multiple: true, title: "Select pipeline input files" });
    if (picked.length > 0) setInputPaths((prev) => Array.from(new Set([...prev, ...picked])));
  };

  const pickOutputDir = async () => {
    const picked = await pickFiles({ directory: true, title: "Choose pipeline output folder" });
    if (picked[0]) setOutputDir(picked[0]);
  };

  const runPipelineNow = async () => {
    if (steps.length === 0) {
      setError("Add at least one step to run the pipeline.");
      return;
    }
    setError(null);
    setOutput(null);
    setRunning(true);

    try {
      const parsedSteps: PipelineStep[] = steps.map((step, idx) => {
        const tool = toolBySlug.get(step.toolSlug);
        if (!tool) throw new Error(`Step ${idx + 1}: unknown tool “${step.toolSlug}”.`);
        const contract = resolveContract(tool);
        let params = buildFieldParams(contract, step.values);
        if (step.jsonText.trim() && step.jsonText.trim() !== "{}") {
          const parsed = JSON.parse(step.jsonText);
          if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
            throw new Error(`Step ${idx + 1} advanced JSON must be an object.`);
          }
          params = { ...params, ...(parsed as Record<string, unknown>) };
        }
        return { tool_slug: step.toolSlug, params };
      });

      if (!isTauriRuntime()) {
        setOutput({
          summary: `Browser preview: validated ${parsedSteps.length} step(s). Run in the desktop app to write files.`,
          output_paths: inputPaths,
          step_logs: parsedSteps.map((s, i) => `Step ${i + 1} (${s.tool_slug}) queued`),
        });
        return;
      }

      const res = await runPipeline(inputPaths, parsedSteps, outputDir.trim() || undefined);
      setOutput(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setRunning(false);
    }
  };

  return (
    <div className="rk-page-in mx-auto max-w-[1320px] space-y-4 pb-12">
      <header className="flex flex-col gap-3 md:flex-row md:items-start md:justify-between">
        <div className="min-w-0">
          <div className="flex items-center gap-2">
            <h1 className="text-[19px] font-semibold tracking-[-0.01em]">Pipeline Builder</h1>
            <Badge>Sequential</Badge>
          </div>
          <p className="mt-0.5 max-w-xl text-[12.5px]" style={{ color: "var(--text-secondary)" }}>
            Chain tools together. Each step forwards its output files and text to the next.
          </p>
        </div>
        <Button variant="primary" size="lg" loading={running} disabled={steps.length === 0} onClick={() => void runPipelineNow()}>
          <Play className="h-3.5 w-3.5 fill-current" />
          {running ? "Running…" : `Run pipeline (${steps.length})`}
        </Button>
      </header>

      <div className="grid gap-4 lg:grid-cols-12">
        <div className="space-y-3 lg:col-span-4">
          <Panel className="p-3.5">
            <div className="flex items-center justify-between">
              <SectionLabel>Input files</SectionLabel>
              <Button size="sm" variant="ghost" onClick={() => void pickInputs()}>
                <FolderOpen className="h-3.5 w-3.5" />
                Add
              </Button>
            </div>
            {inputPaths.length === 0 ? (
              <div
                className="mt-2 rounded-lg px-3 py-5 text-center text-[11.5px]"
                style={{ border: "1px dashed var(--border-strong)", color: "var(--text-muted)" }}
              >
                No input files selected.
              </div>
            ) : (
              <div className="mt-2 max-h-56 space-y-1 overflow-y-auto">
                {inputPaths.map((p) => (
                  <div
                    key={p}
                    className="flex items-center justify-between gap-2 rounded-md px-2 py-1.5"
                    style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}
                  >
                    <div className="flex min-w-0 items-center gap-2">
                      {isImagePath(p) && isTauriRuntime() ? (
                        <img
                          src={assetUrl(p)}
                          alt={fileBasename(p)}
                          className="h-7 w-7 shrink-0 rounded object-cover rk-checkerboard"
                          style={{ border: "1px solid var(--border-subtle)" }}
                        />
                      ) : (
                        <FileText className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--accent)" }} />
                      )}
                      <span className="truncate text-[11.5px]" title={p} style={{ color: "var(--text-primary)" }}>
                        {fileBasename(p)}
                      </span>
                    </div>
                    <IconButton label={`Remove ${fileBasename(p)}`} tone="danger" onClick={() => setInputPaths((prev) => prev.filter((x) => x !== p))}>
                      <Trash2 className="h-3.5 w-3.5" />
                    </IconButton>
                  </div>
                ))}
              </div>
            )}
          </Panel>

          <Panel className="space-y-2 p-3.5">
            <SectionLabel>Output folder</SectionLabel>
            <div className="flex gap-1.5">
              <TextInput
                value={outputDir}
                onChange={(e) => setOutputDir(e.target.value)}
                placeholder="Temporary folder if empty"
                className="rk-input-mono"
              />
              <Button size="sm" variant="secondary" onClick={() => void pickOutputDir()}>
                <FolderOpen className="h-3.5 w-3.5" />
              </Button>
            </div>
          </Panel>

          <Panel className="space-y-2 p-3.5">
            <SectionLabel>Quick starts</SectionLabel>
            <div className="flex flex-wrap gap-1.5">
              {RECIPES.map((recipe) => (
                <button
                  key={recipe.label}
                  type="button"
                  className="rk-chip"
                  onClick={() => setSteps(recipe.steps.filter((s) => toolBySlug.has(s)).map((s) => createStep(s)))}
                >
                  {recipe.label}
                </button>
              ))}
            </div>
          </Panel>
        </div>

        <div className="space-y-3 lg:col-span-8">
          <Panel>
            <div className="flex items-center justify-between p-3.5 pb-2">
              <SectionLabel>Steps ({steps.length})</SectionLabel>
              <Button size="sm" variant="primary" onClick={() => setPickerOpen((v) => !v)}>
                <Plus className="h-3.5 w-3.5" />
                Add step
              </Button>
            </div>

            {pickerOpen ? (
              <div className="mx-3.5 mb-3 space-y-2 rounded-lg p-2.5" style={{ background: "var(--bg-subtle)", border: "1px solid var(--border-subtle)" }}>
                <div className="flex items-center gap-2 rounded-md px-2 py-1.5" style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}>
                  <Search className="h-3.5 w-3.5" style={{ color: "var(--text-muted)" }} />
                  <input
                    autoFocus
                    value={pickerQuery}
                    onChange={(e) => setPickerQuery(e.target.value)}
                    placeholder={`Search ${tools.length} tools…`}
                    className="w-full bg-transparent text-[12px] outline-none"
                    style={{ color: "var(--text-primary)" }}
                  />
                </div>
                <div className="max-h-56 space-y-0.5 overflow-y-auto">
                  {filteredTools.map((tool) => (
                    <button
                      key={tool.slug}
                      type="button"
                      onClick={() => addStep(tool.slug)}
                      className="flex w-full items-center justify-between gap-2 rounded-md px-2 py-1.5 text-left cursor-pointer"
                      style={{ background: "var(--bg-surface)" }}
                    >
                      <div className="min-w-0">
                        <div className="truncate text-[12px] font-medium" style={{ color: "var(--text-primary)" }}>
                          {tool.title}
                        </div>
                        <div className="truncate text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                          {tool.slug} · {tool.description}
                        </div>
                      </div>
                      <span className="shrink-0 text-[10px]" style={{ color: "var(--text-muted)" }}>
                        {CATEGORY_META[tool.primary_category]?.label}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            ) : null}

            {steps.length === 0 ? (
              <div className="mx-3.5 mb-3.5 rounded-lg px-4 py-8 text-center text-[11.5px]" style={{ border: "1px dashed var(--border-strong)", color: "var(--text-muted)" }}>
                Add a step, or start from a quick recipe.
              </div>
            ) : (
              <div className="space-y-2 p-3.5 pt-1">
                {steps.map((step, idx) => {
                  const tool = toolBySlug.get(step.toolSlug);
                  const contract = tool ? resolveContract(tool) : null;
                  const preview = contract ? buildFieldParams(contract, step.values) : {};
                  const previewText = Object.keys(preview).length ? JSON.stringify(preview) : "{}";
                  return (
                    <div
                      key={step.id}
                      className="rk-pop-in rounded-lg"
                      style={{
                        ...(tool ? categoryCssVars(tool.primary_category) : {}),
                        background: "var(--bg-well)",
                        border: "1px solid var(--cat-border, var(--border-subtle))",
                        animationDelay: `${idx * 30}ms`,
                      } as React.CSSProperties}
                    >
                      <div className="flex items-center justify-between gap-2 p-2.5">
                        <div className="flex min-w-0 items-center gap-2.5">
                          <span
                            className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-[11px] font-semibold tabular-nums"
                            style={{ background: "var(--cat-tint-strong, var(--accent-tint))", color: "var(--cat-accent, var(--accent))" }}
                          >
                            {idx + 1}
                          </span>
                          <div className="min-w-0">
                            <div className="truncate text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                              {tool?.title ?? step.toolSlug}
                            </div>
                            <div className="truncate text-[10.5px] font-mono-code" style={{ color: "var(--text-muted)" }}>
                              {step.toolSlug}
                            </div>
                          </div>
                        </div>
                        <div className="flex shrink-0 items-center gap-0.5">
                          <IconButton label="Move up" disabled={idx === 0} onClick={() => moveStep(idx, -1)}>
                            <ArrowUp className="h-3.5 w-3.5" />
                          </IconButton>
                          <IconButton label="Move down" disabled={idx === steps.length - 1} onClick={() => moveStep(idx, 1)}>
                            <ArrowDown className="h-3.5 w-3.5" />
                          </IconButton>
                          <IconButton label="Remove step" tone="danger" onClick={() => setSteps((prev) => prev.filter((s) => s.id !== step.id))}>
                            <Trash2 className="h-3.5 w-3.5" />
                          </IconButton>
                        </div>
                      </div>

                      {contract && contract.fields.length > 0 ? (
                        <div className="px-2.5 pb-2.5">
                          <ToolFields
                            key={step.id}
                            fields={contract.fields}
                            values={step.values}
                            onChange={(key, value) =>
                              updateStep(step.id, { values: { ...step.values, [key]: value } })
                            }
                          />
                        </div>
                      ) : null}

                      <div className="px-2.5 pb-2.5">
                        <button
                          type="button"
                          onClick={() => updateStep(step.id, { advanced: !step.advanced })}
                          className="inline-flex items-center gap-1 text-[10.5px] font-medium cursor-pointer"
                          style={{ color: "var(--text-muted)" }}
                        >
                          {step.advanced ? <ChevronDown className="h-3 w-3" /> : <ChevronRight className="h-3 w-3" />}
                          Advanced JSON
                        </button>
                        {step.advanced ? (
                          <textarea
                            rows={2}
                            value={step.jsonText}
                            spellCheck={false}
                            onChange={(e) => updateStep(step.id, { jsonText: e.target.value })}
                            className="rk-input rk-input-mono mt-1.5"
                            placeholder='{"quality": 90}'
                          />
                        ) : null}
                        <div className="mt-1 truncate font-mono-code text-[10px]" style={{ color: "var(--text-muted)" }} title={previewText}>
                          {previewText}
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </Panel>

          {error ? <Banner tone="danger">{error}</Banner> : null}

          {output ? (
            <Panel className="space-y-3 p-3.5">
              <div className="flex items-center gap-2">
                <CheckCircle2 className="h-4 w-4" style={{ color: "var(--success)" }} />
                <span className="text-[12.5px] font-medium">{output.summary}</span>
              </div>
              {output.step_logs.length > 0 ? (
                <pre className="rounded-lg p-2.5 font-mono-code text-[11px]" style={{ background: "var(--bg-well)", color: "var(--text-secondary)" }}>
                  {output.step_logs.join("\n")}
                </pre>
              ) : null}
              {output.output_paths.length > 0 ? (
                <div className="space-y-1.5">
                  <SectionLabel>Output files</SectionLabel>
                  {output.output_paths.map((p) => (
                    <div key={p} className="flex items-center justify-between gap-2 rounded-md px-2.5 py-2" style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}>
                      <span className="truncate font-mono-code text-[11px]" style={{ color: "var(--text-primary)" }}>
                        {p}
                      </span>
                      {isTauriRuntime() ? (
                        <Button size="sm" variant="secondary" onClick={() => void revealInFolder(p)}>
                          Show
                        </Button>
                      ) : null}
                    </div>
                  ))}
                  {output.output_paths.filter(isImagePath).map((p) => (
                    <img key={p} src={assetUrl(p)} alt={fileBasename(p)} className="max-h-40 rounded object-contain" />
                  ))}
                </div>
              ) : null}
            </Panel>
          ) : null}

          {error && error.includes("ffmpeg") ? (
            <div className="flex items-center gap-2 text-[11px]" style={{ color: "var(--text-muted)" }}>
              <AlertCircle className="h-3.5 w-3.5" />
              Install ffmpeg and re-run.
            </div>
          ) : null}
        </div>
      </div>
    </div>
  );
}
