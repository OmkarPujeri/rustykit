import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowRight,
  Briefcase,
  ChevronDown,
  ChevronRight,
  Code2,
  Database,
  FileArchive,
  FileText,
  Film,
  Image as ImageIcon,
  Layers,
  Palette,
  Play,
  Share2,
  Shield,
  SlidersHorizontal,
  Terminal,
  Type,
  Waypoints,
  Wrench,
} from "lucide-react";
import { Badge, Banner, Button, Panel, SectionLabel, Textarea } from "./ui";
import { ToolFields } from "./ToolFields";
import { ToolInput } from "./ToolInput";
import { ToolResult } from "./ToolResult";
import { COLOR_STUDIO_MODES, ColorStudio } from "./studios/ColorStudio";
import { CSS_STUDIO_MODES, CssDesignStudio } from "./studios/CssDesignStudio";
import { DIFF_STUDIO_MODES, DiffStudio } from "./studios/DiffStudio";
import { JWT_STUDIO_MODES, JwtStudio } from "./studios/JwtStudio";
import { MARKDOWN_STUDIO_MODES, MarkdownStudio } from "./studios/MarkdownStudio";
import { REGEX_STUDIO_MODES, RegexStudio } from "./studios/RegexStudio";
import {
  BrowserInfoStudio,
  CAPTURE_STUDIO_MODES,
  KeyboardTesterStudio,
  MediaCaptureStudio,
} from "./studios/SystemStudios";
import { CATEGORY_META, categoryCssVars } from "../lib/categories";
import { buildFieldParams, initialFieldValues } from "../lib/buildParams";
import { executeTool, isTauriRuntime } from "../lib/tauri";
import { resolveContract, type FieldValues, type ToolContract } from "../lib/toolContract";
import type { Category, StagedInput, ToolDefinition } from "../types/rustykit";

const CATEGORY_ICONS: Record<Category, typeof Layers> = {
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

interface ToolWorkspaceProps {
  tool: ToolDefinition;
  staged: StagedInput | null;
  onSendToPipeline: (tool: ToolDefinition, paths: string[]) => void;
}

const INPUT_LABEL: Record<ToolContract["input"], string> = {
  file: "File",
  "multi-file": "Files",
  text: "Text",
  none: "Options",
  folder: "Folder",
};

const RESULT_LABEL: Record<ToolContract["resultKind"], string> = {
  image: "Image",
  images: "Images",
  pdf: "PDF",
  file: "File",
  files: "Files",
  text: "Text",
  code: "Code",
  json: "JSON",
  table: "Table",
  keyvalue: "Details",
  audio: "Audio",
  video: "Video",
  svg: "SVG",
  chart: "Chart",
  none: "Preview",
};

function initialValues(contract: ToolContract): FieldValues {
  return initialFieldValues(contract);
}

export function ToolWorkspace({ tool, staged, onSendToPipeline }: ToolWorkspaceProps) {
  const contract = useMemo(() => resolveContract(tool), [tool]);
  const catMeta = CATEGORY_META[tool.primary_category];

  const [inputText, setInputText] = useState("");
  const [inputPaths, setInputPaths] = useState<string[]>([]);
  const [fieldValues, setFieldValues] = useState<FieldValues>(() => initialValues(contract));

  const [showAdvanced, setShowAdvanced] = useState(false);
  const [outputPath, setOutputPath] = useState("");
  const [outputDir, setOutputDir] = useState("");
  const [jsonParamsText, setJsonParamsText] = useState("{}");

  const [running, setRunning] = useState(false);
  const [elapsedMs, setElapsedMs] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<Record<string, unknown> | null>(null);

  const isCssStudio = CSS_STUDIO_MODES.has(tool.mode);
  const isColorStudio = COLOR_STUDIO_MODES.has(tool.mode);
  const isRegexStudio = REGEX_STUDIO_MODES.has(tool.mode);
  const isDiffStudio = DIFF_STUDIO_MODES.has(tool.mode);
  const isJwtStudio = JWT_STUDIO_MODES.has(tool.mode);
  const isMarkdownStudio = MARKDOWN_STUDIO_MODES.has(tool.mode);
  const isBrowserInfo = tool.mode === "browser-info";
  const isKeyboardTester = tool.mode === "keyboard-tester";
  const isCaptureStudio = CAPTURE_STUDIO_MODES.has(tool.mode);
  const hasStandaloneStudio = isBrowserInfo || isKeyboardTester;
  const hasLiveStudio =
    isCssStudio ||
    isColorStudio ||
    isRegexStudio ||
    isDiffStudio ||
    isJwtStudio ||
    isMarkdownStudio ||
    isCaptureStudio;

  // Reset the workbench when the tool changes, and accept a drop-zone handoff.
  useEffect(() => {
    setError(null);
    setResult(null);
    setElapsedMs(null);
    setShowAdvanced(false);
    setOutputPath("");
    setOutputDir("");
    setJsonParamsText("{}");
    setFieldValues(initialValues(contract));
    setInputPaths([]);
    setInputText(tool.engine === "WebPlayground" && contract.example ? contract.example.value : "");
  }, [tool.slug, tool.engine, contract]);

  useEffect(() => {
    if (staged?.paths?.length) {
      setInputPaths(staged.paths);
    }
    if (staged?.text) {
      setInputText(staged.text);
    }
  }, [staged, tool.slug]);

  const updateField = (key: string, value: string | boolean) => {
    setFieldValues((prev) => ({ ...prev, [key]: value }));
  };

  const handleRun = useCallback(async () => {
    setError(null);
    setRunning(true);
    const started = performance.now();

    try {
      if (
        (contract.input === "file" || contract.input === "folder" || contract.input === "multi-file") &&
        !contract.inputOptional &&
        inputPaths.length === 0
      ) {
        const min = contract.minFiles ?? 1;
        throw new Error(
          contract.input === "folder"
            ? "Choose a folder first."
            : min > 1
              ? `Select at least ${min} files first.`
              : "Choose a file first."
        );
      }
      if (contract.minFiles && inputPaths.length > 0 && inputPaths.length < contract.minFiles) {
        throw new Error(`Select at least ${contract.minFiles} files.`);
      }

      const missing = contract.fields.find((field) => {
        if (!field.required) return false;
        if (field.showIf && !field.showIf(fieldValues)) return false;
        const value = fieldValues[field.key];
        return value === undefined || value === "" || value === false;
      });
      if (missing) throw new Error(`“${missing.label}” is required.`);

      let extraParams: Record<string, unknown> = {};
      if (jsonParamsText.trim() && jsonParamsText.trim() !== "{}") {
        const parsed = JSON.parse(jsonParamsText);
        if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
          throw new Error("Advanced JSON must be an object.");
        }
        extraParams = parsed as Record<string, unknown>;
      }

      const params: Record<string, unknown> = buildFieldParams(contract, fieldValues);

      if (contract.input === "text") {
        params.input = inputText;
        params.text = inputText;
        if (contract.textParamKey) params[contract.textParamKey] = inputText;
      }

      if (inputPaths.length > 0) {
        params.path = inputPaths[0];
        params.input_path = inputPaths[0];
        params.paths = inputPaths;
        params.input_paths = inputPaths;
        if (inputPaths.length > 1) {
          params.second_path = inputPaths[1];
          params.compare_path = inputPaths[1];
        }
      }

      if (outputPath.trim()) params.output_path = outputPath.trim();
      if (outputDir.trim()) params.output_dir = outputDir.trim();

      const merged = { ...params, ...extraParams };

      if (contract.interactive && contract.inputOptional && inputPaths.length === 0) {
        setResult({
          output:
            contract.note ??
            "Use the live capture panel to record, or drop an existing file to inspect it.",
        });
        setElapsedMs(Math.round(performance.now() - started));
        return;
      }

      if (!isTauriRuntime()) {
        setResult({
          output: `Browser preview: launch the rustyKit desktop app to run ${tool.title}.`,
        });
        setElapsedMs(Math.round(performance.now() - started));
        return;
      }

      const response = await executeTool(tool.slug, merged);
      setResult(response);
      setElapsedMs(Math.round(performance.now() - started));
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setRunning(false);
    }
  }, [contract, fieldValues, inputPaths, inputText, jsonParamsText, outputDir, outputPath, tool.slug, tool.title]);

  const runRef = useRef(handleRun);
  runRef.current = handleRun;

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
        e.preventDefault();
        void runRef.current();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const isTextTool = contract.input === "text";

  const renderLiveStudio = () => {
    if (isCssStudio) return <CssDesignStudio mode={tool.mode} values={fieldValues} />;
    if (isColorStudio) {
      return (
        <ColorStudio
          mode={tool.mode}
          values={fieldValues}
          onChange={(k, v) => updateField(k, v)}
        />
      );
    }
    if (isRegexStudio) {
      return (
        <RegexStudio
          text={inputText}
          values={fieldValues}
          onPatternPick={(p) => updateField("pattern", p)}
        />
      );
    }
    if (isDiffStudio) return <DiffStudio text={inputText} values={fieldValues} />;
    if (isJwtStudio) return <JwtStudio token={inputText} />;
    if (isMarkdownStudio) return <MarkdownStudio markdown={inputText} />;
    if (isCaptureStudio) return <MediaCaptureStudio mode={tool.mode} />;
    return null;
  };

  const CatIcon = CATEGORY_ICONS[tool.primary_category] ?? Layers;

  return (
    <div
      key={tool.slug}
      className="rk-page-in mx-auto max-w-[1440px] space-y-4 pb-12"
      style={categoryCssVars(tool.primary_category) as React.CSSProperties}
      data-tool-ready
      data-mode={tool.mode}
    >
      <header className="flex flex-col gap-3 md:flex-row md:items-start md:justify-between">
        <div className="flex min-w-0 items-start gap-3">
          <span
            className="rk-card-icon mt-0.5 flex h-11 w-11 shrink-0 items-center justify-center rounded-xl"
            style={{ boxShadow: "0 8px 22px -6px var(--cat-glow)" }}
          >
            <CatIcon className="h-5 w-5" />
          </span>
          <div className="min-w-0 space-y-1.5">
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="text-[20px] font-semibold tracking-[-0.015em]" style={{ color: "var(--text-primary)" }}>
                {tool.title}
              </h1>
              <span
                className="rk-cat-pill rounded-full px-2 py-0.5 text-[10.5px] font-medium"
                style={{ border: "1px solid var(--cat-border)" }}
              >
                {catMeta?.label ?? tool.primary_category}
              </span>
              {hasLiveStudio || hasStandaloneStudio ? <Badge tone="accent">Live Studio</Badge> : null}
              {tool.supports_batch ? <Badge>Batch</Badge> : null}
              {tool.supports_pipeline ? <Badge>Pipeline</Badge> : null}
            </div>
            <p className="max-w-2xl text-[12.5px] leading-relaxed" style={{ color: "var(--text-secondary)" }}>
              {tool.description}
            </p>
            <div className="flex items-center gap-1.5 text-[11px]" style={{ color: "var(--text-muted)" }}>
              {contract.input === "file" || contract.input === "multi-file" || contract.input === "folder" ? (
                <FileText className="h-3 w-3" />
              ) : contract.input === "text" ? (
                <Terminal className="h-3 w-3" />
              ) : (
                <Layers className="h-3 w-3" />
              )}
              <span>{INPUT_LABEL[contract.input]}</span>
              <ArrowRight className="h-3 w-3" />
              <span>{contract.action}</span>
              <ArrowRight className="h-3 w-3" />
              <span>{RESULT_LABEL[contract.resultKind]}</span>
            </div>
          </div>
        </div>

        {!hasStandaloneStudio ? (
          <div className="flex shrink-0 items-center gap-2">
            {tool.supports_pipeline ? (
              <Button variant="secondary" onClick={() => onSendToPipeline(tool, inputPaths)}>
                <Waypoints className="h-3.5 w-3.5" />
                Chain
              </Button>
            ) : null}
            {!(isCaptureStudio && inputPaths.length === 0) ? (
              <Button variant="primary" size="lg" loading={running} onClick={() => void handleRun()}>
                <Play className="h-3.5 w-3.5 fill-current" />
                <span>{running ? "Running…" : contract.action}</span>
                <span className="ml-1 hidden rounded bg-white/15 px-1.5 py-0.5 text-[10px] font-medium sm:inline">
                  ⌘↵
                </span>
              </Button>
            ) : null}
          </div>
        ) : null}
      </header>

      {isBrowserInfo ? (
        <BrowserInfoStudio />
      ) : isKeyboardTester ? (
        <KeyboardTesterStudio />
      ) : (
        <div className="grid items-start gap-4 lg:grid-cols-12">
          <Panel className={`space-y-4 p-4 ${isTextTool || isCssStudio || isColorStudio ? "lg:col-span-5" : "lg:col-span-6"}`}>
            <ToolInput
              contract={contract}
              inputPaths={inputPaths}
              text={inputText}
              staged={staged}
              disabled={running}
              onPathsChange={setInputPaths}
              onTextChange={setInputText}
            />

            {contract.fields.length > 0 ? (
              <div className="space-y-2.5 pt-1" style={{ borderTop: contract.input !== "none" ? "1px solid var(--border-subtle)" : undefined }}>
                <SectionLabel>Options</SectionLabel>
                <ToolFields
                  key={tool.slug}
                  fields={contract.fields}
                  values={fieldValues}
                  onChange={updateField}
                  disabled={running}
                />
              </div>
            ) : null}

            {contract.note && contract.input !== "none" ? (
              <p className="text-[11.5px] leading-relaxed" style={{ color: "var(--text-muted)" }}>
                {contract.note}
              </p>
            ) : null}

            <div className="pt-2" style={{ borderTop: "1px solid var(--border-subtle)" }}>
              <button
                type="button"
                onClick={() => setShowAdvanced((v) => !v)}
                className="inline-flex items-center gap-1.5 text-[11.5px] font-medium cursor-pointer"
                style={{ color: "var(--text-muted)" }}
              >
                {showAdvanced ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
                <SlidersHorizontal className="h-3 w-3" />
                Advanced
              </button>

              {showAdvanced ? (
                <div className="mt-3 space-y-3">
                  {contract.input !== "text" && contract.input !== "none" ? (
                    <div className="grid gap-2.5 sm:grid-cols-2">
                      <label className="block">
                        <span className="rk-label">Output file path</span>
                        <input
                          value={outputPath}
                          onChange={(e) => setOutputPath(e.target.value)}
                          placeholder="Optional"
                          className="rk-input rk-input-mono"
                        />
                      </label>
                      <label className="block">
                        <span className="rk-label">Output folder</span>
                        <input
                          value={outputDir}
                          onChange={(e) => setOutputDir(e.target.value)}
                          placeholder="Optional"
                          className="rk-input rk-input-mono"
                        />
                      </label>
                    </div>
                  ) : null}
                  <label className="block">
                    <span className="rk-label">Extra JSON parameters</span>
                    <Textarea
                      rows={3}
                      mono
                      value={jsonParamsText}
                      spellCheck={false}
                      onChange={(e) => setJsonParamsText(e.target.value)}
                    />
                  </label>
                </div>
              ) : null}
            </div>

            {contract.input === "none" && contract.fields.length === 0 ? (
              <Banner>
                No options for this tool. Press <strong>{contract.action}</strong> or use ⌘ / Ctrl + Enter.
              </Banner>
            ) : null}
          </Panel>

          <div className={`space-y-4 ${isTextTool || isCssStudio || isColorStudio ? "lg:col-span-7" : "lg:col-span-6"}`}>
            {renderLiveStudio()}
            {(!hasLiveStudio || result !== null || running || error !== null) ? (
              <ToolResult
                tool={tool}
                contract={contract}
                result={result}
                running={running}
                elapsedMs={elapsedMs}
                error={error}
                livePreview={inputText}
                inputPaths={inputPaths}
                onUseOutputAsInput={isTextTool ? (out) => setInputText(out) : undefined}
                onResetPlayground={
                  tool.engine === "WebPlayground" && contract.example
                    ? () => setInputText(contract.example!.value)
                    : undefined
                }
                onError={setError}
              />
            ) : null}
          </div>
        </div>
      )}
    </div>
  );
}
