export type Category =
  | "Images"
  | "Pdf"
  | "Data"
  | "Developer"
  | "Text"
  | "Design"
  | "Files"
  | "Utilities"
  | "Business"
  | "Social"
  | "Security"
  | "Media";

export type EngineId =
  | "Detect"
  | "Data"
  | "Dev"
  | "Text"
  | "Crypto"
  | "Image"
  | "Pdf"
  | "Archive"
  | "Barcodes"
  | "Media"
  | "Calc"
  | "Cad"
  | "WebPlayground";

export type InputKind =
  | "AnyFile"
  | "Image"
  | "Svg"
  | "Pdf"
  | "Archive"
  | "Json"
  | "Csv"
  | "Tsv"
  | "Yaml"
  | "Xml"
  | "Html"
  | "Sql"
  | "Markdown"
  | "Dxf"
  | "Audio"
  | "Video"
  | "Text"
  | "Encrypted"
  | "Font"
  | "Spreadsheet"
  | "Document";

export interface ToolDefinition {
  slug: string;
  title: string;
  primary_category: Category;
  categories: Category[];
  description: string;
  engine: EngineId;
  mode: string;
  accepted_inputs: InputKind[];
  tags: string[];
  supports_batch: boolean;
  supports_pipeline: boolean;
}

export interface SuggestedTool {
  slug: string;
  title: string;
  category: Category;
  engine: EngineId;
  action_group: string;
  confidence: number;
  reason: string;
}

export interface SuggestedPipeline {
  id: string;
  title: string;
  description: string;
  steps: string[];
}

export interface DetectionResult {
  source_name: string;
  path: string | null;
  byte_size: number;
  detected_kind: InputKind;
  mime_type: string;
  format_label: string;
  stage: string;
  confidence: number;
  magic_hex: string;
  details: string[];
  suggested_tools: SuggestedTool[];
  suggested_pipelines: SuggestedPipeline[];
}

export interface PipelineStep {
  tool_slug: string;
  params: Record<string, unknown>;
}

export interface PipelineOutput {
  output_paths: string[];
  summary: string;
  step_logs: string[];
}

export interface StagedInput {
  kind: "file" | "files" | "text";
  paths?: string[];
  text?: string;
  detection?: DetectionResult;
}
