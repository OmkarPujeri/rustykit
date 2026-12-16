import { useMemo, useState } from "react";
import { FileText, FolderOpen, Image as ImageIcon, Trash2, Upload } from "lucide-react";
import { Badge, Banner, Button, IconButton, SectionLabel, Textarea } from "./ui";
import { fileBasename, isImagePath } from "../lib/categories";
import { isTauriRuntime, pickFiles } from "../lib/tauri";
import type { StagedInput } from "../types/rustykit";
import type { ToolContract } from "../lib/toolContract";

interface ToolInputProps {
  contract: ToolContract;
  inputPaths: string[];
  text: string;
  staged: StagedInput | null;
  disabled?: boolean;
  onPathsChange: (paths: string[]) => void;
  onTextChange: (text: string) => void;
}

export function ToolInput({
  contract,
  inputPaths,
  text,
  staged,
  disabled,
  onPathsChange,
  onTextChange,
}: ToolInputProps) {
  const [dragging, setDragging] = useState(false);
  const multiple = contract.input === "multi-file";

  const stagedNames = useMemo(() => staged?.paths ?? [], [staged]);

  const pick = async () => {
    const picked = await pickFiles({
      multiple: multiple || contract.input === "folder",
      directory: contract.input === "folder",
      title:
        contract.input === "folder"
          ? "Select a folder"
          : multiple
            ? "Select files"
            : "Select a file",
      filters: contract.accepts,
    });
    if (picked.length > 0) {
      onPathsChange(multiple ? Array.from(new Set([...inputPaths, ...picked])) : picked);
    }
  };

  if (contract.input === "text") {
    return (
      <div className="space-y-2.5">
        <div className="flex items-center justify-between">
          <SectionLabel>{contract.textLabel ?? "Input"}</SectionLabel>
          <div className="flex items-center gap-2">
            {contract.example ? (
              <button
                type="button"
                onClick={() => onTextChange(contract.example!.value)}
                className="text-[11px] font-medium cursor-pointer hover:underline"
                style={{ color: "var(--accent)" }}
              >
                Try an example
              </button>
            ) : null}
            {text ? (
              <button
                type="button"
                onClick={() => onTextChange("")}
                className="text-[11px] cursor-pointer"
                style={{ color: "var(--text-muted)" }}
              >
                Clear
              </button>
            ) : null}
          </div>
        </div>
        <Textarea
          rows={12}
          mono
          value={text}
          aria-label={contract.textLabel ?? "Input text"}
          placeholder={contract.textPlaceholder ?? "Paste or type input here…"}
          disabled={disabled}
          spellCheck={false}
          onChange={(e) => onTextChange(e.target.value)}
        />
        <div className="flex justify-between text-[11px]" style={{ color: "var(--text-muted)" }}>
          <span>{text.split("\n").length} lines</span>
          <span className="tabular-nums">{text.length.toLocaleString()} characters</span>
        </div>
      </div>
    );
  }

  if (contract.input === "none") {
    return contract.note ? (
      <p className="text-[12px] leading-relaxed" style={{ color: "var(--text-muted)" }}>
        {contract.note}
      </p>
    ) : null;
  }

  const acceptedLabel = contract.accepts
    ? contract.accepts.flatMap((f) => f.extensions).slice(0, 8).map((e) => e.toUpperCase()).join(", ")
    : "Any file";

  return (
    <div
      className="space-y-2.5"
      onDragOver={(e) => {
        e.preventDefault();
        setDragging(true);
      }}
      onDragLeave={() => setDragging(false)}
      onDrop={(e) => {
        e.preventDefault();
        e.stopPropagation();
        setDragging(false);
        // The Tauri webview reports native paths through the global drop zone;
        // this DOM path only fires in browser preview, where no engine runs.
      }}
    >
      {!isTauriRuntime() ? (
        <Banner>
          File tools run in the desktop app. Text and form tools work here in browser preview.
        </Banner>
      ) : null}
      <div className="flex items-center justify-between">
        <SectionLabel>
          {contract.inputLabel ??
            (contract.input === "folder" ? "Folder" : multiple ? "Files" : "File")}
          {contract.inputOptional ? (
            <span className="ml-2" style={{ color: "var(--text-muted)" }}>
              optional
            </span>
          ) : null}
        </SectionLabel>
        {contract.input !== "folder" && inputPaths.length > 0 ? (
          <button
            type="button"
            onClick={() => onPathsChange([])}
            className="text-[11px] cursor-pointer"
            style={{ color: "var(--text-muted)" }}
          >
            Clear
          </button>
        ) : null}
      </div>

      {inputPaths.length === 0 ? (
        <button
          type="button"
          onClick={pick}
          disabled={disabled}
          className="rk-dropwell flex w-full flex-col items-center justify-center gap-2 px-4 py-8 text-center cursor-pointer disabled:opacity-60"
          data-dragging={dragging}
        >
          <span
            className="flex h-9 w-9 items-center justify-center rounded-lg"
            style={{ background: "var(--accent-tint)", color: "var(--accent)" }}
          >
            {contract.input === "folder" ? (
              <FolderOpen className="h-4 w-4" />
            ) : (
              <Upload className="h-4 w-4" />
            )}
          </span>
          <span className="text-[13px] font-medium" style={{ color: "var(--text-primary)" }}>
            {contract.input === "folder"
              ? "Choose a folder"
              : multiple
                ? "Choose files"
                : "Choose a file"}
          </span>
          <span className="text-[11px]" style={{ color: "var(--text-muted)" }}>
            {acceptedLabel} · or drop anywhere in this window
          </span>
        </button>
      ) : (
        <div className="space-y-1.5">
          {inputPaths.map((p) => (
            <div
              key={p}
              className="flex items-center justify-between gap-2 rounded-lg px-3 py-2"
              style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}
            >
              <div className="flex min-w-0 items-center gap-2.5">
                {isImagePath(p) ? (
                  <ImageIcon className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
                ) : (
                  <FileText className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
                )}
                <div className="min-w-0">
                  <div className="truncate text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                    {fileBasename(p)}
                  </div>
                  <div className="truncate text-[10.5px] font-mono-code" style={{ color: "var(--text-muted)" }}>
                    {p}
                  </div>
                </div>
              </div>
              <IconButton
                label={`Remove ${fileBasename(p)}`}
                tone="danger"
                disabled={disabled}
                onClick={() => onPathsChange(inputPaths.filter((item) => item !== p))}
              >
                <Trash2 className="h-3.5 w-3.5" />
              </IconButton>
            </div>
          ))}
          {contract.input !== "folder" ? (
            <Button size="sm" variant="secondary" onClick={pick} disabled={disabled}>
              <FolderOpen className="h-3.5 w-3.5" />
              {multiple ? "Add more files" : "Change file"}
            </Button>
          ) : null}
        </div>
      )}

      {stagedNames.length > 0 && inputPaths.length === 0 ? (
        <div className="flex items-center justify-between gap-2">
          <span className="text-[11px]" style={{ color: "var(--text-muted)" }}>
            {stagedNames.length} file{stagedNames.length === 1 ? "" : "s"} ready from the drop zone
          </span>
          <Button size="sm" variant="ghost" onClick={() => onPathsChange(stagedNames)}>
            Use dropped file{stagedNames.length === 1 ? "" : "s"}
          </Button>
        </div>
      ) : null}

      {contract.inputOptional && inputPaths.length === 0 ? (
        <div className="flex items-center gap-1.5">
          <Badge>Optional</Badge>
          <span className="text-[11px]" style={{ color: "var(--text-muted)" }}>
            Run without a file to use the built-in defaults.
          </span>
        </div>
      ) : null}
    </div>
  );
}
