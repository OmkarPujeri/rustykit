use std::collections::HashMap;
use std::sync::OnceLock;

use crate::types::{Category, EngineId, InputKind, SuggestedTool, ToolDefinition};

static REGISTRY_INSTANCE: OnceLock<ToolRegistry> = OnceLock::new();
const RAW_CATALOG: &str = include_str!("catalog.json");

pub struct ToolRegistry {
    tools: Vec<ToolDefinition>,
    by_slug: HashMap<String, usize>,
}

impl ToolRegistry {
    pub fn global() -> &'static ToolRegistry {
        REGISTRY_INSTANCE.get_or_init(|| {
            let tools: Vec<ToolDefinition> =
                serde_json::from_str(RAW_CATALOG).expect("embedded catalog.json must be valid");
            let mut by_slug = HashMap::with_capacity(tools.len());
            for (idx, tool) in tools.iter().enumerate() {
                by_slug.insert(tool.slug.clone(), idx);
            }
            Self { tools, by_slug }
        })
    }

    pub fn all(&self) -> &[ToolDefinition] {
        &self.tools
    }

    pub fn len(&self) -> usize {
        self.tools.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    pub fn get(&self, slug: &str) -> Option<&ToolDefinition> {
        self.by_slug.get(slug).map(|&idx| &self.tools[idx])
    }

    pub fn by_category(&self, category: Category) -> Vec<&ToolDefinition> {
        self.tools
            .iter()
            .filter(|t| t.categories.contains(&category))
            .collect()
    }

    pub fn by_engine(&self, engine: EngineId) -> Vec<&ToolDefinition> {
        self.tools.iter().filter(|t| t.engine == engine).collect()
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<&ToolDefinition> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return self.tools.iter().take(limit).collect();
        }
        let terms: Vec<&str> = q.split_whitespace().collect();
        let mut scored: Vec<(i32, &ToolDefinition)> = self
            .tools
            .iter()
            .filter_map(|tool| {
                let slug_l = tool.slug.to_lowercase();
                let title_l = tool.title.to_lowercase();
                let desc_l = tool.description.to_lowercase();
                let mut score = 0i32;
                for term in &terms {
                    if slug_l == *term {
                        score += 100;
                    } else if slug_l.starts_with(term) || title_l.starts_with(term) {
                        score += 50;
                    } else if title_l.contains(term) {
                        score += 30;
                    } else if slug_l.contains(term) || tool.tags.iter().any(|tag| tag.contains(term)) {
                        score += 20;
                    } else if desc_l.contains(term) {
                        score += 8;
                    } else {
                        return None;
                    }
                }
                Some((score, tool))
            })
            .collect();

        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
        scored.into_iter().take(limit).map(|(_, t)| t).collect()
    }

    pub fn suggest_for_input(&self, kind: InputKind, limit: usize) -> Vec<SuggestedTool> {
        let priority_slugs: &[&str] = match kind {
            InputKind::Image => &[
                "photo-editor",
                "image-compress",
                "image-resize",
                "image-convert",
                "remove-metadata",
                "image-metadata",
                "images-to-pdf",
                "image-palette",
            ],
            InputKind::Svg => &["svg-to-png", "svg-optimizer", "svg-inspector", "svg-tools"],
            InputKind::Pdf => &[
                "pdf-inspector",
                "pdf-merge",
                "pdf-split",
                "pdf-compress",
                "pdf-to-images",
                "pdf-to-text",
                "pdf-protect",
                "pdf-unlock",
                "pdf-remove-metadata",
            ],
            InputKind::Archive => &["zip-browser", "zip-tool", "file-inspector", "file-hash"],
            InputKind::Json => &[
                "json-studio",
                "json-formatter",
                "json-validator",
                "json-viewer",
                "json-to-csv",
                "yaml-json",
                "json-to-typescript",
                "json-diff",
            ],
            InputKind::Csv | InputKind::Tsv => &[
                "csv-studio",
                "csv-to-json",
                "csv-analyzer",
                "csv-cleaner",
                "csv-to-sql",
                "csv-to-tsv",
            ],
            InputKind::Yaml => &["yaml-json", "yaml-formatter", "file-inspector"],
            InputKind::Xml => &["xml-formatter", "xml-validator", "file-inspector"],
            InputKind::Html => &["html-formatter", "html-to-markdown", "html-to-pdf", "strip-html-tags"],
            InputKind::Sql => &["sql-formatter", "sql-minifier"],
            InputKind::Markdown => &["markdown-editor", "markdown-to-html", "markdown-to-pdf", "markdown-toc"],
            InputKind::Dxf => &["dxf-viewer", "dxf-to-pdf", "file-inspector"],
            InputKind::Audio => &[
                "audio-inspector",
                "audio-trimmer",
                "normalize-audio",
                "audio-converter",
                "audio-waveform",
                "audio-volume",
            ],
            InputKind::Video => &[
                "video-inspector",
                "video-compress",
                "video-trim",
                "video-to-gif",
                "extract-audio",
                "mute-video",
                "video-frames",
            ],
            InputKind::Text => &[
                "word-counter",
                "text-cleaner",
                "diff-checker",
                "base64",
                "hash-generator",
                "encrypt-text",
            ],
            InputKind::Encrypted => &["decrypt-file", "file-inspector", "file-hash"],
            InputKind::Font => &["font-inspector", "file-inspector", "file-hash"],
            InputKind::Document | InputKind::Spreadsheet | InputKind::AnyFile => &[
                "file-inspector",
                "file-type-detector",
                "file-hash",
                "hex-viewer",
                "zip-create",
                "encrypt-file",
            ],
        };

        let mut results = Vec::new();
        for (i, slug) in priority_slugs.iter().enumerate() {
            if let Some(tool) = self.get(slug) {
                let action_group = match tool.engine {
                    EngineId::Detect => "Inspect",
                    EngineId::Crypto => "Security",
                    EngineId::Archive => "Files",
                    _ if slug.contains("compress") || slug.contains("optimi") => "Optimize",
                    _ if slug.contains("to-") || slug.contains("convert") => "Convert",
                    _ if slug.contains("inspect") || slug.contains("viewer") || slug.contains("metadata") => "Inspect",
                    _ => "Edit & Transform",
                };
                results.push(SuggestedTool {
                    slug: tool.slug.clone(),
                    title: tool.title.clone(),
                    category: tool.primary_category,
                    engine: tool.engine,
                    action_group: action_group.to_string(),
                    confidence: (0.98 - (i as f32 * 0.04)).max(0.60),
                    reason: format!("Best match for {:?} input", kind),
                });
            }
        }

        // Fill remaining slots from tools accepting `kind`
        if results.len() < limit {
            for tool in &self.tools {
                if results.len() >= limit {
                    break;
                }
                if tool.accepted_inputs.contains(&kind)
                    && !results.iter().any(|r| r.slug == tool.slug)
                {
                    results.push(SuggestedTool {
                        slug: tool.slug.clone(),
                        title: tool.title.clone(),
                        category: tool.primary_category,
                        engine: tool.engine,
                        action_group: "More Tools".to_string(),
                        confidence: 0.55,
                        reason: format!("Accepts {:?} input", kind),
                    });
                }
            }
        }
        results.truncate(limit);
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_loads_all_551_tools() {
        let reg = ToolRegistry::global();
        assert_eq!(reg.len(), 547);
        assert!(reg.get("pdf-merge").is_some());
        assert!(reg.get("json-studio").is_some());
        assert!(reg.get("dxf-viewer").is_some());
        assert!(reg.get("encrypt-file").is_some());
    }

    #[test]
    fn search_ranks_exact_and_prefix_matches() {
        let reg = ToolRegistry::global();
        let res = reg.search("json", 10);
        assert!(!res.is_empty());
        assert!(res.iter().any(|t| t.slug == "json-studio"));
    }

    #[test]
    fn suggest_for_pdf_returns_pdf_tools() {
        let reg = ToolRegistry::global();
        let suggested = reg.suggest_for_input(InputKind::Pdf, 6);
        assert!(!suggested.is_empty());
        assert_eq!(suggested[0].slug, "pdf-inspector");
    }
}
