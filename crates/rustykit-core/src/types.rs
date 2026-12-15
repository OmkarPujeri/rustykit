use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Category {
    Images,
    Pdf,
    Data,
    Developer,
    Text,
    Design,
    Files,
    Utilities,
    Business,
    Social,
    Security,
    Media,
}

impl Category {
    pub fn as_str(&self) -> &'static str {
        match self {
            Category::Images => "Images",
            Category::Pdf => "PDF",
            Category::Data => "Data",
            Category::Developer => "Developer",
            Category::Text => "Text",
            Category::Design => "Design",
            Category::Files => "Files",
            Category::Utilities => "Utilities",
            Category::Business => "Business",
            Category::Social => "Social",
            Category::Security => "Security",
            Category::Media => "Media",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EngineId {
    Detect,
    Data,
    Dev,
    Text,
    Crypto,
    Image,
    Pdf,
    Archive,
    Barcodes,
    Media,
    Calc,
    Cad,
    WebPlayground,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InputKind {
    AnyFile,
    Image,
    Svg,
    Pdf,
    Archive,
    Json,
    Csv,
    Tsv,
    Yaml,
    Xml,
    Html,
    Sql,
    Markdown,
    Dxf,
    Audio,
    Video,
    Text,
    Encrypted,
    Font,
    Spreadsheet,
    Document,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub slug: String,
    pub title: String,
    pub primary_category: Category,
    pub categories: Vec<Category>,
    pub description: String,
    pub engine: EngineId,
    pub mode: String,
    pub accepted_inputs: Vec<InputKind>,
    pub tags: Vec<String>,
    pub supports_batch: bool,
    pub supports_pipeline: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuggestedTool {
    pub slug: String,
    pub title: String,
    pub category: Category,
    pub engine: EngineId,
    pub action_group: String,
    pub confidence: f32,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuggestedPipeline {
    pub id: String,
    pub title: String,
    pub description: String,
    pub steps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectionResult {
    pub source_name: String,
    pub path: Option<String>,
    pub byte_size: u64,
    pub detected_kind: InputKind,
    pub mime_type: String,
    pub format_label: String,
    pub stage: String,
    pub confidence: f32,
    pub magic_hex: String,
    pub details: Vec<String>,
    pub suggested_tools: Vec<SuggestedTool>,
    pub suggested_pipelines: Vec<SuggestedPipeline>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineStep {
    pub tool_slug: String,
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineOutput {
    pub output_paths: Vec<String>,
    pub summary: String,
    pub step_logs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressEvent {
    pub job_id: String,
    pub current: usize,
    pub total: usize,
    pub message: String,
}
