import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  DetectionResult,
  PipelineOutput,
  PipelineStep,
  ToolDefinition,
} from "../types/rustykit";

export const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function listTools(): Promise<ToolDefinition[]> {
  return invoke<ToolDefinition[]>("list_tools");
}

export async function detectPath(path: string): Promise<DetectionResult> {
  return invoke<DetectionResult>("detect_path", { path });
}

export async function detectText(
  name: string,
  text: string
): Promise<DetectionResult> {
  return invoke<DetectionResult>("detect_text", { name, text });
}

export async function executeTool(
  slug: string,
  params: Record<string, unknown>
): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("execute_tool", { slug, params });
}

export async function runPipeline(
  inputPaths: string[],
  steps: PipelineStep[],
  outputDir?: string
): Promise<PipelineOutput> {
  return invoke<PipelineOutput>("run_pipeline", {
    inputPaths,
    steps,
    outputDir: outputDir ?? null,
  });
}

export async function pickFiles(options?: {
  multiple?: boolean;
  directory?: boolean;
  title?: string;
  filters?: { name: string; extensions: string[] }[];
}): Promise<string[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  const res = await open({
    multiple: options?.multiple ?? false,
    directory: options?.directory ?? false,
    title: options?.title ?? "Select file",
    filters: options?.filters,
  });
  if (!res) return [];
  return Array.isArray(res) ? res : [res];
}

export async function pickSavePath(options?: {
  defaultPath?: string;
  title?: string;
  filters?: { name: string; extensions: string[] }[];
}): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const res = await save({
    defaultPath: options?.defaultPath,
    title: options?.title ?? "Save output",
    filters: options?.filters,
  });
  return res ?? null;
}

export function assetUrl(path: string): string {
  return isTauriRuntime() ? convertFileSrc(path) : path;
}

export async function saveBase64File(
  path: string,
  base64Data: string
): Promise<number> {
  return invoke<number>("save_base64_file", { path, base64Data });
}

export async function saveBase64FilesToDir(
  dir: string,
  files: { filename: string; base64: string }[]
): Promise<string[]> {
  return invoke<string[]>("save_base64_files_to_dir", { dir, files });
}

export async function saveFileFromPath(source: string, dest: string): Promise<number> {
  return invoke<number>("save_file_from_path", { source, dest });
}

export async function saveFilesFromPathsToDir(
  dir: string,
  files: { filename: string; source: string }[]
): Promise<string[]> {
  return invoke<string[]>("save_files_from_paths_to_dir", { dir, files });
}

export async function revealInFolder(path: string): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("reveal_in_folder", { path });
}

export interface RuntimeDepStatus {
  id: string;
  label: string;
  summary: string;
  available: boolean;
  partial_fallback: boolean;
  source: "override" | "bundled" | "managed" | "system" | "missing";
  path: string | null;
  affected_tools: string[];
  install_mac: string;
  install_win: string;
}

export interface RuntimeStatus {
  platform: string;
  managed_bin_dir: string;
  native_audio_decode: boolean;
  native_office_pdf: boolean;
  dependencies: RuntimeDepStatus[];
}

export async function getRuntimeStatus(): Promise<RuntimeStatus | null> {
  if (!isTauriRuntime()) return null;
  return invoke<RuntimeStatus>("get_runtime_status");
}

export async function openManagedBinDir(): Promise<string> {
  return invoke<string>("open_managed_bin_dir");
}

export async function importRuntimeBinary(
  depId: string,
  sourcePath: string
): Promise<RuntimeStatus> {
  return invoke<RuntimeStatus>("import_runtime_binary", { depId, sourcePath });
}
